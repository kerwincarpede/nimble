//! Moving and resizing a window from anywhere inside it while the move key
//! is held. The system's pointer source (`macos_pointer`, `win32_pointer`,
//! `x11_pointer`) catches the presses and hands them to a [`ModifierDrag`].

mod follow;
mod hover;

pub(crate) use follow::STUCK;
pub use follow::{Focus, Follow, FollowsFocus, Seen};
pub(crate) use hover::DESKTOP_DECIDES;
pub use hover::{DEFAULT_DELAY_MS, Holds, Hover, MAX_DELAY_MS, with_focus_follows};

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::runtime::action::Platform;

use super::{
    WindowHandle,
    drag::{self, Host, Reading, Session},
    gestures::{Gestures, Lookup, PanelWay, Run, SwipeSteps, Trigger, WheelSteps, wheel_event},
    tree::Rect,
    zones::Modifiers,
};

const SMALLEST: i32 = 64;

static DRAGGING: AtomicBool = AtomicBool::new(false);
static REFUSED: AtomicBool = AtomicBool::new(false);

/// Whether a move-key drag holds a window, so the title-bar drag watch
/// leaves the moves it causes alone.
pub(crate) fn dragging() -> bool {
    DRAGGING.load(Ordering::Acquire)
}

pub(crate) fn set_dragging(dragging: bool) {
    DRAGGING.store(dragging, Ordering::Release);
}

/// Whether the desktop refused the move key's grab, so it moves windows
/// its own way. Shown on **Mouse and trackpad**.
pub(crate) fn refused() -> bool {
    REFUSED.load(Ordering::Acquire)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn set_refused(refused: bool) {
    REFUSED.store(refused, Ordering::Release);
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum MoveDragModifier {
    #[default]
    ControlOption,
    CommandOption,
    Option,
    Off,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum DesktopMoveDragModifier {
    #[default]
    Off,
    Alt,
    Super,
    AltShift,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PointerConfig {
    pub move_drag_modifier: MoveDragModifier,
    pub desktop_move_drag_modifier: DesktopMoveDragModifier,
    /// Three- and four-finger swipes run their `[tiling.gestures]` bindings.
    pub swipes: bool,
    pub follows_focus: FollowsFocus,
    /// Focus follows the pointer into the window it rests in.
    pub focus_follows: bool,
    /// Milliseconds the pointer rests in a window before it takes focus.
    #[schemars(range(min = 0, max = 1000))]
    pub delay: u32,
}

impl Default for PointerConfig {
    fn default() -> Self {
        Self {
            move_drag_modifier: MoveDragModifier::default(),
            desktop_move_drag_modifier: DesktopMoveDragModifier::default(),
            swipes: false,
            follows_focus: FollowsFocus::Off,
            focus_follows: false,
            delay: DEFAULT_DELAY_MS,
        }
    }
}

const fn keys(shift: bool, control: bool, alt: bool, command: bool) -> Modifiers {
    Modifiers {
        shift,
        control,
        alt,
        command,
    }
}

impl MoveDragModifier {
    fn keys(self) -> Option<Modifiers> {
        match self {
            Self::ControlOption => Some(keys(false, true, true, false)),
            Self::CommandOption => Some(keys(false, false, true, true)),
            Self::Option => Some(keys(false, false, true, false)),
            Self::Off => None,
        }
    }
}

impl DesktopMoveDragModifier {
    fn keys(self) -> Option<Modifiers> {
        match self {
            Self::Off => None,
            Self::Alt => Some(keys(false, false, true, false)),
            Self::Super => Some(keys(false, false, false, true)),
            Self::AltShift => Some(keys(true, false, true, false)),
        }
    }
}

fn contains(held: Modifiers, wanted: Modifiers) -> bool {
    (held.shift || !wanted.shift)
        && (held.control || !wanted.control)
        && (held.alt || !wanted.alt)
        && (held.command || !wanted.command)
}

fn without(held: Modifiers, taken: Modifiers) -> Modifiers {
    keys(
        held.shift && !taken.shift,
        held.control && !taken.control,
        held.alt && !taken.alt,
        held.command && !taken.command,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub left: bool,
    pub top: bool,
}

impl Corner {
    pub(crate) fn nearest(frame: Rect, (x, y): (i32, i32)) -> Self {
        Self {
            left: 2 * (x - frame.x) < frame.width,
            top: 2 * (y - frame.y) < frame.height,
        }
    }

    pub fn resize(
        self,
        start: Rect,
        (dx, dy): (i32, i32),
        smallest: (i32, i32),
        largest: (i32, i32),
    ) -> Rect {
        let across = (smallest.0, largest.0);
        let down = (smallest.1, largest.1);
        let (x, width) = stretch(start.x, start.width, dx, self.left, across);
        let (y, height) = stretch(start.y, start.height, dy, self.top, down);
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    pub fn hold(self, asked: Rect, (width, height): (i32, i32)) -> Rect {
        let origin = |origin: i32, asked: i32, took: i32, leading: bool| {
            if leading {
                origin + asked - took
            } else {
                origin
            }
        };
        Rect {
            x: origin(asked.x, asked.width, width, self.left),
            y: origin(asked.y, asked.height, height, self.top),
            width,
            height,
        }
    }
}

fn stretch(
    origin: i32,
    length: i32,
    by: i32,
    leading: bool,
    (smallest, largest): (i32, i32),
) -> (i32, i32) {
    let smallest = smallest.max(SMALLEST).min(length);
    let largest = largest.max(length);
    if leading {
        let stretched = (length - by).clamp(smallest, largest);
        (origin + length - stretched, stretched)
    } else {
        (origin, (length + by).clamp(smallest, largest))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gesture {
    Move,
    Resize,
}

impl PointerConfig {
    /// How long the pointer rests in a window before focus follows it.
    pub fn wait(&self) -> Duration {
        Duration::from_millis(u64::from(self.delay.min(MAX_DELAY_MS)))
    }

    pub(crate) fn move_key(&self, platform: Platform) -> Option<Modifiers> {
        match platform {
            Platform::Macos => self.move_drag_modifier.keys(),
            Platform::Windows | Platform::Linux => self.desktop_move_drag_modifier.keys(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn watches(&self, platform: Platform, held: Modifiers) -> bool {
        self.move_key(platform)
            .is_some_and(|wanted| contains(held, wanted))
    }

    pub(crate) fn gesture(
        &self,
        platform: Platform,
        button: Button,
        held: Modifiers,
    ) -> Option<Gesture> {
        let wanted = self.move_key(platform)?;
        if !contains(held, wanted) {
            return None;
        }
        let extra = without(held, wanted);
        match button {
            Button::Secondary => Some(Gesture::Resize),
            Button::Primary if extra.shift => Some(Gesture::Resize),
            Button::Primary => Some(Gesture::Move),
        }
    }
}

impl super::TilingConfig {
    pub(crate) fn modifier_drag_keys(&self, platform: Platform, held: Modifiers) -> Modifiers {
        let Some(wanted) = self
            .pointer
            .move_key(platform)
            .filter(|wanted| contains(held, *wanted))
        else {
            return held;
        };
        match self.zone_key(platform) {
            Some(zone) if contains(wanted, zone) => zone,
            _ => without(held, wanted),
        }
    }
}

/// An event from a pointer source; motions may be skipped for a later one.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) trait Coalesced {
    fn motion(&self) -> bool;
}

/// A pointer source's events, read by the thread that moves the window.
/// A drag moves the window far more often than the window can follow, so
/// only the latest of several waiting motions is kept. X11 reads its own
/// event queue instead.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) struct Events<E> {
    receiver: mpsc::Receiver<E>,
    pending: Option<E>,
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
impl<E: Coalesced> Events<E> {
    pub(crate) fn new(receiver: mpsc::Receiver<E>) -> Self {
        Self {
            receiver,
            pending: None,
        }
    }

    pub(crate) fn next(&mut self, wait: Option<Duration>) -> Result<E, mpsc::RecvTimeoutError> {
        let mut event = match (self.pending.take(), wait) {
            (Some(event), _) => event,
            (None, Some(wait)) => self.receiver.recv_timeout(wait)?,
            (None, None) => self
                .receiver
                .recv()
                .map_err(|_| mpsc::RecvTimeoutError::Disconnected)?,
        };
        while event.motion() {
            let Ok(later) = self.receiver.try_recv() else {
                break;
            };
            if later.motion() {
                event = later;
            } else {
                self.pending = Some(later);
                break;
            }
        }
        Ok(event)
    }
}

/// A button grab for the move key, on a desktop that hands drags to the
/// client that grabs them first.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
pub(crate) trait Grab {
    /// Whether the desktop gave Nimble the move key's drags. The move key
    /// with the zone key held too is taken where the desktop allows it.
    fn take(&self, keys: Modifiers, zone: Option<Modifiers>) -> bool;
    fn release(&self);
}

/// The move key, and the zone key held with it, that Nimble holds a grab
/// for, or tried to.
#[derive(Default)]
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
pub(crate) struct Grabbed(Option<(Modifiers, Option<Modifiers>)>);

#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
impl Grabbed {
    /// Follows a changed move key. Returns whether the desktop refused the
    /// new one, which is then left to it, or `None` when nothing changed.
    pub(crate) fn follow(
        &mut self,
        grab: &impl Grab,
        wanted: Option<Modifiers>,
        zone: Option<Modifiers>,
    ) -> Option<bool> {
        let wanted = wanted.map(|keys| (keys, zone));
        if wanted == self.0 {
            return None;
        }
        if self.0.is_some() {
            grab.release();
        }
        self.0 = wanted;
        let refused = wanted.is_some_and(|(keys, zone)| !grab.take(keys, zone));
        if refused {
            grab.release();
        }
        Some(refused)
    }
}

pub(crate) trait Surface {
    fn frame(&self, window: &WindowHandle) -> Option<Rect>;
    fn set_frame(&self, window: &WindowHandle, frame: Rect);
    fn settled(&self);
    fn smallest(&self, _: &WindowHandle) -> Option<(i32, i32)> {
        None
    }
    fn largest(&self, _: &WindowHandle) -> Option<(i32, i32)> {
        None
    }
    fn resize(&self, window: &WindowHandle, frame: Rect, _: Corner) {
        self.set_frame(window, frame);
    }
    fn loosen(&self, _: &WindowHandle, _: Gesture, _: (i32, i32)) -> Option<Rect> {
        None
    }
    fn tighten(&self, window: &WindowHandle, held: Rect) {
        self.set_frame(window, held);
    }
}

struct Held {
    window: WindowHandle,
    gesture: Gesture,
    corner: Corner,
    start: Rect,
    smallest: (i32, i32),
    largest: (i32, i32),
    loosened: Option<Rect>,
    grabbed: (i32, i32),
    moved: bool,
    cancelled: bool,
}

impl Held {
    fn frame(&self, pointer: (i32, i32)) -> Rect {
        let by = (pointer.0 - self.grabbed.0, pointer.1 - self.grabbed.1);
        match self.gesture {
            Gesture::Move => Rect {
                x: self.start.x + by.0,
                y: self.start.y + by.1,
                ..self.start
            },
            Gesture::Resize => self
                .corner
                .resize(self.start, by, self.smallest, self.largest),
        }
    }

    fn put_back(&self, surface: &impl Surface) {
        match self.loosened {
            Some(held) => surface.tighten(&self.window, held),
            None => surface.set_frame(&self.window, self.start),
        }
    }

    fn reading(&self, down: bool) -> Reading {
        Reading {
            down,
            moved: self.moved,
            window: Some(self.window.clone()),
            cancelled: self.cancelled,
        }
    }
}

#[derive(Default)]
pub(crate) struct ModifierDrag {
    held: Option<Held>,
    session: Session,
}

impl ModifierDrag {
    pub(crate) fn active(&self) -> bool {
        self.held.is_some()
    }

    #[cfg(any(test, target_os = "windows"))]
    pub(crate) fn moving(&self) -> bool {
        self.held.as_ref().is_some_and(|held| !held.cancelled)
    }

    pub(crate) fn press(
        &mut self,
        surface: &impl Surface,
        gesture: Gesture,
        window: WindowHandle,
        pointer: (i32, i32),
    ) -> bool {
        let Some(start) = surface.frame(&window) else {
            return false;
        };
        self.held = Some(Held {
            corner: Corner::nearest(start, pointer),
            window,
            gesture,
            start,
            smallest: (SMALLEST, SMALLEST),
            largest: (i32::MAX, i32::MAX),
            loosened: None,
            grabbed: pointer,
            moved: false,
            cancelled: false,
        });
        true
    }

    pub(crate) fn motion(
        &mut self,
        host: &impl Host,
        surface: &impl Surface,
        pointer: (i32, i32),
        held: impl Fn() -> Modifiers,
    ) {
        let Some(state) = &mut self.held else {
            return;
        };
        if !state.cancelled {
            let mut frame = state.frame(pointer);
            if !state.moved && frame != state.start {
                state.moved = true;
                if let Some(start) = surface.loosen(&state.window, state.gesture, state.grabbed) {
                    state.loosened = Some(state.start);
                    state.start = start;
                }
                if state.gesture == Gesture::Resize {
                    state.smallest = surface.smallest(&state.window).unwrap_or(state.smallest);
                    state.largest = surface.largest(&state.window).unwrap_or(state.largest);
                }
                frame = state.frame(pointer);
            }
            if state.moved {
                match state.gesture {
                    Gesture::Move => surface.set_frame(&state.window, frame),
                    Gesture::Resize => surface.resize(&state.window, frame, state.corner),
                }
            }
        }
        if state.gesture == Gesture::Move {
            self.session.step(host, &state.reading(true), held);
        }
    }

    pub(crate) fn key_check(&self) -> Option<Duration> {
        self.held
            .as_ref()
            .is_some_and(|held| held.gesture == Gesture::Move && held.moved && !held.cancelled)
            .then_some(drag::POLL)
    }

    pub(crate) fn check_keys(&mut self, host: &impl Host, held: impl Fn() -> Modifiers) {
        if self.key_check().is_some()
            && let Some(state) = &self.held
        {
            self.session.step(host, &state.reading(true), held);
        }
    }

    pub(crate) fn escape(
        &mut self,
        host: &impl Host,
        surface: &impl Surface,
        held: impl Fn() -> Modifiers,
    ) {
        let Some(state) = &mut self.held else {
            return;
        };
        if state.cancelled {
            return;
        }
        state.cancelled = true;
        if state.moved {
            state.put_back(surface);
        }
        if state.gesture == Gesture::Move {
            self.session.step(host, &state.reading(true), held);
        }
    }

    pub(crate) fn release(
        &mut self,
        host: &impl Host,
        surface: &impl Surface,
        held: impl Fn() -> Modifiers,
    ) -> bool {
        let Some(state) = self.held.take() else {
            return false;
        };
        if state.gesture == Gesture::Move {
            self.session.step(host, &state.reading(false), held);
        }
        if state.moved {
            surface.settled();
        }
        true
    }

    pub(crate) fn cancel(&mut self, host: &impl Host, surface: &impl Surface) {
        if let Some(state) = self.held.take() {
            if state.moved && !state.cancelled {
                state.put_back(surface);
            }
            self.session.cancel(host);
        }
    }
}

/// Where wheel and button bindings come from and go to.
pub(crate) trait Runner {
    fn gestures(&self) -> Lookup;
    /// Runs a binding; whether Nimble knows its command.
    fn run(&self, run: &Run) -> bool;
    #[cfg_attr(
        not(any(test, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    fn kept(&self, trigger: Trigger) -> bool {
        let _ = trigger;
        false
    }
    /// Runs a swipe's binding. A `bar-panel` command comes with the one
    /// way it may go, so it only opens or only closes its panel.
    #[cfg_attr(
        not(any(test, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    fn swipe(&self, run: &Run, panel: Option<PanelWay>) -> bool {
        let _ = panel;
        self.run(run)
    }
}

/// The running app's bindings.
#[cfg_attr(
    not(any(target_os = "macos", windows, target_os = "linux")),
    allow(dead_code)
)]
pub(crate) struct Live(pub Platform);

impl Runner for Live {
    fn gestures(&self) -> Lookup {
        crate::manager::tiling_gestures(self.0)
    }
    fn run(&self, run: &Run) -> bool {
        crate::manager::run_gesture(run, None)
    }
    fn kept(&self, trigger: Trigger) -> bool {
        super::swipe_clashes::keeps(trigger)
    }
    fn swipe(&self, run: &Run, panel: Option<PanelWay>) -> bool {
        crate::manager::run_gesture(run, panel)
    }
}

/// Swipes for one touch source, read only while `[tiling.pointer] swipes`
/// is on. A frame asks for the bindings only when a swipe takes a step.
#[cfg_attr(
    not(any(test, target_os = "macos", target_os = "linux")),
    allow(dead_code)
)]
#[derive(Default)]
pub(crate) struct Swipes {
    steps: SwipeSteps,
    /// The last bindings read, kept while the manager is busy.
    last: Option<Gestures>,
    /// Whether this swipe already ran a `bar-panel` command, which toggles
    /// its panel, so a long swipe doesn't open and close it again.
    ran_panel: bool,
}

impl Swipes {
    /// One touch frame: how many fingers touch, where their middle is in
    /// steps with y growing downward, and whether a button is down.
    #[cfg_attr(
        not(any(test, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    pub(crate) fn frame(
        &mut self,
        runner: &impl Runner,
        fingers: usize,
        at: (f64, f64),
        button: bool,
    ) {
        if let Some((trigger, count)) = self.steps.frame(fingers, at, button) {
            self.step(runner, trigger, count);
        }
        if !self.steps.touching() {
            self.ran_panel = false;
        }
    }

    #[cfg_attr(
        not(any(test, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    fn step(&mut self, runner: &impl Runner, trigger: Trigger, count: u32) {
        if runner.kept(trigger) {
            return;
        }
        let Some(gestures) = refresh(&mut self.last, runner) else {
            return;
        };
        let Some(run) = gestures.swipe(trigger) else {
            return;
        };
        if run.toggles_panel() {
            if !std::mem::replace(&mut self.ran_panel, true) {
                runner.swipe(run, Some(trigger.panel_way()));
            }
            return;
        }
        for _ in 0..count {
            runner.swipe(run, None);
        }
    }

    #[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
    pub(crate) fn bound(&mut self, runner: &impl Runner) -> bool {
        self.steps.axis().is_some_and(|(fingers, vertical)| {
            refresh(&mut self.last, runner)
                .is_some_and(|gestures| gestures.swipes_along(fingers, vertical))
        })
    }

    /// Cancels the swipe under way, as a button went down.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(crate) fn cancel(&mut self) {
        self.steps.cancel();
    }
}

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SwipeScroll {
    Idle,
    Swiping,
    Lifting,
    Lifted,
}

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollPhase {
    Wheel,
    Began,
    Moved,
    Ended,
    Momentum,
}

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
impl SwipeScroll {
    pub(crate) fn touched(self, fingers: usize, bound: impl FnOnce() -> bool) -> Self {
        match (self, fingers) {
            (Self::Swiping, 3..) => Self::Swiping,
            (_, 3..) if bound() => Self::Swiping,
            (Self::Swiping | Self::Lifting, 0) => Self::Lifted,
            (Self::Swiping, _) => Self::Lifting,
            _ => self,
        }
    }

    pub(crate) const fn scrolled(self, phase: ScrollPhase) -> (Self, bool) {
        match (self, phase) {
            (Self::Idle, _) | (_, ScrollPhase::Wheel | ScrollPhase::Ended) => (self, false),
            (Self::Lifted, ScrollPhase::Began) => (Self::Idle, false),
            _ => (self, true),
        }
    }
}

/// Why Windows shows no swipes yet: its Raw Input touchpad reader is still
/// to come.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const NO_WINDOWS_SWIPES: &str = "Nimble can't read swipes on Windows yet.";

/// Where a touch source reads whether swipes are on and reports what stops
/// it, shown on **Mouse and trackpad**.
static SWIPES_UNAVAILABLE: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// Why this system can't read swipes, once its touch source has tried.
pub(crate) fn swipes_unavailable() -> Option<&'static str> {
    *SWIPES_UNAVAILABLE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg_attr(
    not(any(target_os = "macos", windows, target_os = "linux")),
    allow(dead_code)
)]
pub(crate) fn set_swipes_unavailable(reason: Option<&'static str>) {
    *SWIPES_UNAVAILABLE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = reason;
}

/// Whether swipes are on, while Nimble arranges windows.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn swipes_on() -> bool {
    crate::manager::swipes_on()
}

/// Wheel and button bindings for one pointer source. It looks at an event
/// only while a modifier is held, and swallows only the ones bound to a
/// command, with the release of a swallowed press.
#[derive(Default)]
pub(crate) struct Bindings {
    vertical: WheelSteps,
    horizontal: WheelSteps,
    pressed: Vec<Trigger>,
    took_scroll: bool,
    /// The last bindings read. While the manager is busy running the last
    /// step's command, the next notch still runs with these.
    last: Option<Gestures>,
}

fn refresh<'a>(last: &'a mut Option<Gestures>, runner: &impl Runner) -> Option<&'a Gestures> {
    match runner.gestures() {
        Lookup::Bound(gestures) => *last = Some(gestures),
        Lookup::Off => *last = None,
        Lookup::Busy => {}
    }
    last.as_ref()
}

impl Bindings {
    #[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
    pub(crate) fn scroll(
        &mut self,
        runner: &impl Runner,
        held: Modifiers,
        (down, right): (f64, f64),
        phase: ScrollPhase,
        smooth: bool,
        now: Instant,
    ) -> bool {
        match phase {
            ScrollPhase::Momentum => return self.took_scroll,
            ScrollPhase::Began => self.took_scroll = false,
            _ => {}
        }
        let up_down = self.wheel(runner, held, true, down, smooth, now);
        let sideways = self.wheel(runner, held, false, right, smooth, now);
        let swallowed = up_down || sideways;
        if phase != ScrollPhase::Wheel && (down != 0.0 || right != 0.0) {
            self.took_scroll = swallowed;
        }
        swallowed
    }

    /// A wheel event: `by` is in notches, positive down or right. Returns
    /// whether to swallow it. Smooth scrolling under the step distance is
    /// swallowed too, so the app under the pointer doesn't scroll by half.
    pub(crate) fn wheel(
        &mut self,
        runner: &impl Runner,
        held: Modifiers,
        vertical: bool,
        by: f64,
        smooth: bool,
        now: Instant,
    ) -> bool {
        if held == Modifiers::default() || by == 0.0 {
            return false;
        }
        let Some(gestures) = refresh(&mut self.last, runner) else {
            return false;
        };
        let steps = if vertical {
            &mut self.vertical
        } else {
            &mut self.horizontal
        };
        let Some((run, count)) = wheel_event(gestures, steps, held, (vertical, by), smooth, now)
        else {
            return false;
        };
        let mut swallowed = true;
        for _ in 0..count {
            swallowed &= runner.run(run);
        }
        swallowed
    }

    /// A button press or release. Returns whether to swallow it.
    pub(crate) fn button(
        &mut self,
        runner: &impl Runner,
        held: Modifiers,
        trigger: Trigger,
        pressed: bool,
    ) -> bool {
        if !pressed {
            let before = self.pressed.len();
            self.pressed.retain(|down| *down != trigger);
            return self.pressed.len() != before;
        }
        if held == Modifiers::default() {
            return false;
        }
        let Some(gestures) = refresh(&mut self.last, runner) else {
            return false;
        };
        let ran = gestures
            .command(held, trigger)
            .is_some_and(|run| runner.run(run));
        if ran {
            self.pressed.push(trigger);
        }
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const TILE: Rect = Rect {
        x: 0,
        y: 0,
        width: 800,
        height: 600,
    };
    const NONE: Modifiers = keys(false, false, false, false);
    const CONTROL_OPTION: Modifiers = keys(false, true, true, false);
    const CONTROL_OPTION_COMMAND: Modifiers = keys(false, true, true, true);
    const COMMAND: Modifiers = keys(false, false, false, true);

    #[derive(Debug, PartialEq)]
    enum Call {
        Preview(Option<Modifiers>),
        Drop(Modifiers, bool),
        Frame(Rect),
        Tighten(Rect),
        Settled,
    }

    #[derive(Default)]
    struct Desk {
        frame: Cell<Option<Rect>>,
        restored: Cell<Option<Rect>>,
        app_smallest: Cell<Option<(i32, i32)>>,
        app_largest: Cell<Option<(i32, i32)>>,
        calls: RefCell<Vec<Call>>,
    }

    impl Desk {
        fn tiled() -> Self {
            let desk = Self::default();
            desk.frame.set(Some(TILE));
            desk
        }
        fn taken(&self, (width, height): (i32, i32)) -> (i32, i32) {
            let smallest = self.app_smallest.get().unwrap_or_default();
            let largest = self.app_largest.get().unwrap_or((i32::MAX, i32::MAX));
            (
                width.max(smallest.0).min(largest.0),
                height.max(smallest.1).min(largest.1),
            )
        }
        fn calls(&self) -> Vec<Call> {
            self.calls.take()
        }
        fn frames(&self) -> Vec<Rect> {
            self.calls()
                .into_iter()
                .filter_map(|call| match call {
                    Call::Frame(frame) => Some(frame),
                    _ => None,
                })
                .collect()
        }
    }

    impl Host for Desk {
        fn track(&self, _: Option<&WindowHandle>) -> bool {
            false
        }
        fn zone_key_held(&self, modifiers: Modifiers) -> Option<bool> {
            Some(TilingConfigFixture::config().zone_key_held(Platform::Macos, modifiers))
        }
        fn preview(&self, modifiers: Option<Modifiers>) {
            self.calls.borrow_mut().push(Call::Preview(modifiers));
        }
        fn drop(&self, modifiers: Modifiers, previewed_zones: bool) {
            self.calls
                .borrow_mut()
                .push(Call::Drop(modifiers, previewed_zones));
        }
    }

    impl Surface for Desk {
        fn frame(&self, _: &WindowHandle) -> Option<Rect> {
            self.frame.get()
        }
        fn set_frame(&self, _: &WindowHandle, frame: Rect) {
            let (width, height) = self.taken((frame.width, frame.height));
            self.frame.set(Some(Rect {
                width,
                height,
                ..frame
            }));
            self.calls.borrow_mut().push(Call::Frame(frame));
        }
        fn settled(&self) {
            self.calls.borrow_mut().push(Call::Settled);
        }
        fn smallest(&self, _: &WindowHandle) -> Option<(i32, i32)> {
            self.app_smallest.get()
        }
        fn largest(&self, _: &WindowHandle) -> Option<(i32, i32)> {
            self.app_largest.get()
        }
        fn loosen(&self, _: &WindowHandle, _: Gesture, _: (i32, i32)) -> Option<Rect> {
            self.restored.take()
        }
        fn tighten(&self, _: &WindowHandle, held: Rect) {
            self.calls.borrow_mut().push(Call::Tighten(held));
        }
    }

    struct ReadsBack<'a>(&'a Desk);

    impl Surface for ReadsBack<'_> {
        fn frame(&self, window: &WindowHandle) -> Option<Rect> {
            self.0.frame(window)
        }
        fn set_frame(&self, window: &WindowHandle, frame: Rect) {
            self.0.set_frame(window, frame);
        }
        fn settled(&self) {
            self.0.settled();
        }
        fn resize(&self, window: &WindowHandle, frame: Rect, corner: Corner) {
            let took = self.0.taken((frame.width, frame.height));
            self.set_frame(window, corner.hold(frame, took));
        }
    }

    struct TilingConfigFixture;

    impl TilingConfigFixture {
        fn config() -> super::super::TilingConfig {
            super::super::TilingConfig::default()
        }
    }

    fn keys_for(held: Modifiers) -> impl Fn() -> Modifiers {
        move || TilingConfigFixture::config().modifier_drag_keys(Platform::Macos, held)
    }

    fn start(desk: &Desk, button: Button, held: Modifiers, at: (i32, i32)) -> ModifierDrag {
        let gesture = TilingConfigFixture::config()
            .pointer
            .gesture(Platform::Macos, button, held)
            .expect("the move key starts a drag");
        let mut drag = ModifierDrag::default();
        assert!(drag.press(desk, gesture, WindowHandle::new(1_u32), at));
        drag
    }

    #[test]
    fn a_move_key_drag_carries_a_tiled_window_and_drops_it_like_a_title_bar_drag() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (400, 300));
        drag.motion(&desk, &desk, (400, 300), keys_for(CONTROL_OPTION));
        assert_eq!(desk.calls(), []);
        drag.motion(&desk, &desk, (900, 350), keys_for(CONTROL_OPTION));
        assert_eq!(
            desk.calls(),
            [
                Call::Frame(Rect {
                    x: 500,
                    y: 50,
                    ..TILE
                }),
                Call::Preview(Some(NONE)),
            ]
        );
        assert!(drag.release(&desk, &desk, keys_for(NONE)));
        assert_eq!(
            desk.calls(),
            [Call::Drop(NONE, false), Call::Preview(None), Call::Settled]
        );
        assert!(!drag.active());
    }

    #[test]
    fn holding_the_zone_key_with_the_move_key_drops_in_zones() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION_COMMAND, (10, 10));
        drag.motion(&desk, &desk, (300, 200), keys_for(CONTROL_OPTION_COMMAND));
        drag.release(&desk, &desk, keys_for(NONE));
        assert_eq!(
            desk.calls()[1..],
            [
                Call::Preview(Some(COMMAND)),
                Call::Drop(COMMAND, true),
                Call::Preview(None),
                Call::Settled,
            ]
        );
    }

    #[test]
    fn the_zone_key_is_followed_while_the_pointer_is_still() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (10, 10));
        assert_eq!(drag.key_check(), None);
        drag.motion(&desk, &desk, (300, 200), keys_for(CONTROL_OPTION));
        assert!(drag.key_check().is_some());
        desk.calls();
        drag.check_keys(&desk, keys_for(CONTROL_OPTION_COMMAND));
        assert_eq!(desk.calls(), [Call::Preview(Some(COMMAND))]);
        drag.check_keys(&desk, keys_for(CONTROL_OPTION));
        assert_eq!(desk.calls(), [Call::Preview(None)]);
        drag.release(&desk, &desk, keys_for(CONTROL_OPTION));
        assert_eq!(
            desk.calls(),
            [Call::Drop(NONE, true), Call::Preview(None), Call::Settled]
        );
        assert_eq!(drag.key_check(), None);
    }

    #[test]
    fn a_move_key_that_holds_the_zone_key_drops_in_zones() {
        use super::super::zones::{DesktopDragModifier, DragModifier};
        let alt = keys(false, false, true, false);
        let shift = keys(true, false, false, false);
        let mut config = TilingConfigFixture::config();
        config.pointer.desktop_move_drag_modifier = DesktopMoveDragModifier::Alt;
        config.desktop_zone_drag_modifier = DesktopDragModifier::Alt;
        assert!(config.zone_key_held(
            Platform::Windows,
            config.modifier_drag_keys(Platform::Windows, alt)
        ));
        config.desktop_zone_drag_modifier = DesktopDragModifier::Control;
        assert_eq!(config.modifier_drag_keys(Platform::Windows, alt), NONE);
        config.pointer.desktop_move_drag_modifier = DesktopMoveDragModifier::AltShift;
        config.desktop_zone_drag_modifier = DesktopDragModifier::Shift;
        let held = config.modifier_drag_keys(Platform::Linux, keys(true, false, true, false));
        assert_eq!(held, shift);
        assert!(config.zone_key_held(Platform::Linux, held));
        config.pointer.move_drag_modifier = MoveDragModifier::CommandOption;
        let held = config.modifier_drag_keys(Platform::Macos, keys(false, false, true, true));
        assert_eq!(held, COMMAND);
        assert!(config.zone_key_held(Platform::Macos, held));
        config.pointer.move_drag_modifier = MoveDragModifier::ControlOption;
        config.zone_drag_modifier = DragModifier::Control;
        assert!(config.zone_key_held(
            Platform::Macos,
            config.modifier_drag_keys(Platform::Macos, CONTROL_OPTION)
        ));
    }

    #[test]
    fn a_shift_drag_resizes_from_the_corner_nearest_the_pointer() {
        let desk = Desk::tiled();
        let shifted = keys(true, true, true, false);
        let mut drag = start(&desk, Button::Primary, shifted, (100, 80));
        drag.motion(&desk, &desk, (150, 20), keys_for(shifted));
        assert!(drag.release(&desk, &desk, keys_for(NONE)));
        assert_eq!(
            desk.calls(),
            [
                Call::Frame(Rect {
                    x: 50,
                    y: -60,
                    width: 750,
                    height: 660,
                }),
                Call::Settled,
            ]
        );
    }

    #[test]
    fn a_right_drag_resizes_and_never_shrinks_below_a_usable_size() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Secondary, CONTROL_OPTION, (700, 500));
        drag.motion(&desk, &desk, (750, 560), keys_for(CONTROL_OPTION));
        drag.motion(&desk, &desk, (-2000, -2000), keys_for(CONTROL_OPTION));
        drag.release(&desk, &desk, keys_for(NONE));
        assert_eq!(
            desk.frames(),
            [
                Rect {
                    width: 850,
                    height: 660,
                    ..TILE
                },
                Rect {
                    width: SMALLEST,
                    height: SMALLEST,
                    ..TILE
                },
            ]
        );
    }

    fn far_edges(desk: &Desk) -> (i32, i32) {
        let frame = desk.frame.get().expect("the window is open");
        (frame.x + frame.width, frame.y + frame.height)
    }

    #[test]
    fn a_left_edge_drag_past_the_apps_smallest_size_holds_the_right_edge() {
        let desk = Desk::tiled();
        desk.app_smallest.set(Some((500, 400)));
        let mut drag = start(&desk, Button::Secondary, CONTROL_OPTION, (100, 100));
        for pointer in [(300, 200), (500, 400), (700, 550), (250, 150)] {
            drag.motion(&desk, &desk, pointer, keys_for(CONTROL_OPTION));
            assert_eq!(far_edges(&desk), (TILE.width, TILE.height), "{pointer:?}");
        }
        assert_eq!(
            desk.frame.get(),
            Some(Rect {
                x: 150,
                y: 50,
                width: 650,
                height: 550,
            })
        );
    }

    #[test]
    fn a_left_edge_drag_outwards_past_the_apps_largest_size_holds_the_right_edge() {
        let desk = Desk::tiled();
        desk.app_largest.set(Some((900, 700)));
        let mut drag = start(&desk, Button::Secondary, CONTROL_OPTION, (100, 100));
        for pointer in [(50, 50), (-100, -50), (-400, -300), (50, 60)] {
            drag.motion(&desk, &desk, pointer, keys_for(CONTROL_OPTION));
            assert_eq!(far_edges(&desk), (TILE.width, TILE.height), "{pointer:?}");
        }
        assert_eq!(
            desk.frame.get(),
            Some(Rect {
                x: -50,
                y: -40,
                width: 850,
                height: 640,
            })
        );
    }

    #[test]
    fn a_window_already_larger_than_its_app_says_keeps_its_size_as_the_limit() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Secondary, CONTROL_OPTION, (100, 100));
        desk.app_largest.set(Some((400, 300)));
        drag.motion(&desk, &desk, (50, 50), keys_for(CONTROL_OPTION));
        drag.motion(&desk, &desk, (200, 200), keys_for(CONTROL_OPTION));
        assert_eq!(
            desk.frames(),
            [
                TILE,
                Rect {
                    x: 100,
                    y: 100,
                    width: 700,
                    height: 500,
                },
            ]
        );
    }

    #[test]
    fn a_size_read_back_from_the_app_holds_the_far_edge_past_either_limit() {
        for (grabbed, far) in [
            ((100, 100), (true, true)),
            ((700, 100), (false, true)),
            ((100, 500), (true, false)),
            ((700, 500), (false, false)),
        ] {
            let desk = Desk::tiled();
            desk.app_smallest.set(Some((500, 400)));
            desk.app_largest.set(Some((900, 700)));
            let mut drag = start(&desk, Button::Secondary, CONTROL_OPTION, grabbed);
            for (dx, dy) in [(600, 500), (-600, -500), (300, 200), (-300, -200)] {
                let pointer = (grabbed.0 + dx, grabbed.1 + dy);
                drag.motion(&desk, &ReadsBack(&desk), pointer, keys_for(CONTROL_OPTION));
                let frame = desk.frame.get().expect("the window is open");
                let edges = far_edges(&desk);
                let held = (
                    if far.0 { edges.0 } else { frame.x },
                    if far.1 { edges.1 } else { frame.y },
                );
                let expected = (
                    if far.0 { TILE.width } else { TILE.x },
                    if far.1 { TILE.height } else { TILE.y },
                );
                assert_eq!(held, expected, "{grabbed:?} by {dx},{dy}");
            }
        }
    }

    #[test]
    fn a_window_already_smaller_than_its_app_says_keeps_its_size_as_the_limit() {
        let desk = Desk::tiled();
        desk.app_smallest.set(Some((2000, 2000)));
        let mut drag = start(&desk, Button::Secondary, CONTROL_OPTION, (100, 100));
        drag.motion(&desk, &desk, (200, 200), keys_for(CONTROL_OPTION));
        drag.motion(&desk, &desk, (50, 50), keys_for(CONTROL_OPTION));
        assert_eq!(
            desk.frames(),
            [
                TILE,
                Rect {
                    x: -50,
                    y: -50,
                    width: 850,
                    height: 650,
                },
            ]
        );
    }

    #[test]
    fn a_maximised_window_is_restored_once_the_drag_moves_it() {
        let desk = Desk::tiled();
        let restored = Rect {
            x: 200,
            y: 150,
            width: 400,
            height: 300,
        };
        desk.restored.set(Some(restored));
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (400, 300));
        drag.motion(&desk, &desk, (400, 300), keys_for(CONTROL_OPTION));
        assert_eq!(desk.restored.get(), Some(restored));
        drag.motion(&desk, &desk, (410, 300), keys_for(CONTROL_OPTION));
        drag.motion(&desk, &desk, (420, 310), keys_for(CONTROL_OPTION));
        assert_eq!(
            desk.frames(),
            [
                Rect { x: 210, ..restored },
                Rect {
                    x: 220,
                    y: 160,
                    ..restored
                },
            ]
        );
    }

    #[test]
    fn escape_puts_the_window_back_and_cancels_the_drop() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (400, 300));
        drag.motion(&desk, &desk, (600, 300), keys_for(CONTROL_OPTION));
        desk.calls();
        assert!(drag.moving());
        drag.escape(&desk, &desk, keys_for(CONTROL_OPTION));
        assert!(!drag.moving() && drag.active());
        drag.motion(&desk, &desk, (900, 300), keys_for(CONTROL_OPTION));
        drag.release(&desk, &desk, keys_for(NONE));
        assert_eq!(
            desk.calls(),
            [
                Call::Frame(TILE),
                Call::Preview(None),
                Call::Drop(NONE, true),
                Call::Preview(None),
                Call::Settled,
            ]
        );
        assert_eq!(desk.frame.get(), Some(TILE));
    }

    #[test]
    fn escape_puts_a_maximised_window_back_as_it_was() {
        let desk = Desk::tiled();
        desk.restored.set(Some(Rect {
            x: 200,
            y: 150,
            width: 400,
            height: 300,
        }));
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (400, 300));
        drag.motion(&desk, &desk, (600, 300), keys_for(CONTROL_OPTION));
        desk.calls();
        drag.escape(&desk, &desk, keys_for(CONTROL_OPTION));
        assert_eq!(desk.calls()[0], Call::Tighten(TILE));
    }

    #[test]
    fn escape_with_the_pointer_still_then_a_release_puts_the_window_back() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (400, 300));
        drag.motion(&desk, &desk, (900, 300), keys_for(CONTROL_OPTION));
        desk.calls();
        drag.escape(&desk, &desk, keys_for(CONTROL_OPTION));
        drag.release(&desk, &desk, keys_for(CONTROL_OPTION));
        assert_eq!(
            desk.calls(),
            [
                Call::Frame(TILE),
                Call::Preview(None),
                Call::Drop(NONE, true),
                Call::Preview(None),
                Call::Settled,
            ]
        );
        assert_eq!(desk.frame.get(), Some(TILE));
    }

    #[test]
    fn a_lost_drag_puts_the_window_back_and_previews_nothing() {
        let desk = Desk::tiled();
        let mut drag = start(&desk, Button::Primary, CONTROL_OPTION, (400, 300));
        drag.motion(&desk, &desk, (600, 300), keys_for(CONTROL_OPTION));
        desk.calls();
        drag.cancel(&desk, &desk);
        assert_eq!(desk.calls(), [Call::Frame(TILE), Call::Preview(None)]);
        assert!(!drag.release(&desk, &desk, keys_for(NONE)));
    }

    #[test]
    fn a_window_without_a_frame_is_left_to_the_app() {
        let desk = Desk::default();
        let mut drag = ModifierDrag::default();
        assert!(!drag.press(&desk, Gesture::Move, WindowHandle::new(1_u32), (0, 0)));
        assert!(!drag.active());
    }

    #[test]
    fn each_system_reads_its_own_move_key_and_starts_off_away_from_the_mac() {
        let config = PointerConfig::default();
        assert!(config.watches(Platform::Macos, CONTROL_OPTION));
        assert!(!config.watches(Platform::Macos, keys(false, false, true, false)));
        for platform in [Platform::Windows, Platform::Linux] {
            assert_eq!(config.move_key(platform), None);
            assert_eq!(
                config.gesture(platform, Button::Primary, keys(false, false, true, false)),
                None
            );
        }
        let config: super::super::TilingConfig = serde_json::from_value(serde_json::json!({
            "pointer": {"moveDragModifier": "off", "desktopMoveDragModifier": "alt-shift"}
        }))
        .unwrap();
        assert_eq!(config.pointer.move_key(Platform::Macos), None);
        let alt_shift = keys(true, false, true, false);
        assert_eq!(
            config
                .pointer
                .gesture(Platform::Linux, Button::Primary, alt_shift),
            Some(Gesture::Move)
        );
        assert_eq!(
            config
                .pointer
                .gesture(Platform::Windows, Button::Secondary, alt_shift),
            Some(Gesture::Resize)
        );
        assert!(
            serde_json::from_value::<PointerConfig>(
                serde_json::json!({"moveDragModifier": "hyper"})
            )
            .is_err()
        );
    }

    #[derive(Debug, PartialEq)]
    enum Seen {
        Motion(i32),
        Release,
    }

    impl Coalesced for Seen {
        fn motion(&self) -> bool {
            matches!(self, Self::Motion(_))
        }
    }

    #[test]
    fn waiting_motions_are_skipped_for_the_latest_but_a_release_is_never_lost() {
        let (sender, receiver) = mpsc::channel();
        let mut events = Events::new(receiver);
        for event in [
            Seen::Motion(1),
            Seen::Motion(2),
            Seen::Release,
            Seen::Motion(3),
        ] {
            sender.send(event).unwrap();
        }
        let soon = Some(Duration::from_millis(1));
        assert_eq!(events.next(None), Ok(Seen::Motion(2)));
        assert_eq!(events.next(soon), Ok(Seen::Release));
        assert_eq!(events.next(None), Ok(Seen::Motion(3)));
        assert_eq!(events.next(soon), Err(mpsc::RecvTimeoutError::Timeout));
        drop(sender);
        assert_eq!(events.next(None), Err(mpsc::RecvTimeoutError::Disconnected));
    }

    #[derive(Default)]
    struct Desktop {
        held_by_another: Option<Modifiers>,
        calls: RefCell<Vec<&'static str>>,
    }

    impl Grab for Desktop {
        fn take(&self, keys: Modifiers, _: Option<Modifiers>) -> bool {
            self.calls.borrow_mut().push("take");
            self.held_by_another != Some(keys)
        }
        fn release(&self) {
            self.calls.borrow_mut().push("release");
        }
    }

    #[test]
    fn a_refused_grab_leaves_the_drag_to_the_desktop_until_the_key_changes() {
        let alt = keys(false, false, true, false);
        let desktop = Desktop {
            held_by_another: Some(alt),
            ..Desktop::default()
        };
        let mut grabbed = Grabbed::default();
        assert_eq!(grabbed.follow(&desktop, None, None), None);
        assert_eq!(grabbed.follow(&desktop, Some(alt), None), Some(true));
        assert_eq!(desktop.calls.take(), ["take", "release"]);
        assert_eq!(grabbed.follow(&desktop, Some(alt), None), None);
        assert!(desktop.calls.take().is_empty());
        let super_key = keys(false, false, false, true);
        assert_eq!(grabbed.follow(&desktop, Some(super_key), None), Some(false));
        assert_eq!(desktop.calls.take(), ["release", "take"]);
        let control = keys(false, true, false, false);
        assert_eq!(
            grabbed.follow(&desktop, Some(super_key), Some(control)),
            Some(false)
        );
        assert_eq!(desktop.calls.take(), ["release", "take"]);
        assert_eq!(grabbed.follow(&desktop, None, Some(control)), Some(false));
        assert_eq!(desktop.calls.take(), ["release"]);
    }

    struct Bound {
        gestures: Option<Gestures>,
        kept: Vec<Trigger>,
        busy: Cell<bool>,
        ran: RefCell<Vec<Run>>,
        ways: RefCell<Vec<Option<PanelWay>>>,
    }

    impl Bound {
        fn new(entries: &[(&str, &str)]) -> Self {
            let table = entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).into()))
                .collect();
            Self {
                gestures: Some(Gestures::new(&table, Platform::Linux)),
                kept: Vec::new(),
                busy: Cell::new(false),
                ran: RefCell::default(),
                ways: RefCell::default(),
            }
        }
        fn ran(&self) -> Vec<Run> {
            self.ran.take()
        }
    }

    impl Runner for Bound {
        fn gestures(&self) -> Lookup {
            match &self.gestures {
                _ if self.busy.get() => Lookup::Busy,
                Some(gestures) => Lookup::Bound(gestures.clone()),
                None => Lookup::Off,
            }
        }
        fn run(&self, run: &Run) -> bool {
            self.ran.borrow_mut().push(run.clone());
            !matches!(run, Run::Command(text) if text == "unknown")
        }
        fn kept(&self, trigger: Trigger) -> bool {
            self.kept.contains(&trigger)
        }
        fn swipe(&self, run: &Run, panel: Option<PanelWay>) -> bool {
            self.ways.borrow_mut().push(panel);
            self.run(run)
        }
    }

    const ALT: Modifiers = keys(false, false, true, false);

    #[test]
    fn a_bound_wheel_notch_runs_its_command_once_and_is_swallowed() {
        let bound = Bound::new(&[("Alt+WheelDown", "next"), ("Alt+WheelUp", "previous")]);
        let mut bindings = Bindings::default();
        let now = Instant::now();
        assert!(bindings.wheel(&bound, ALT, true, 1.0, false, now));
        assert!(bindings.wheel(&bound, ALT, true, -1.0, false, now));
        assert_eq!(
            bound.ran(),
            [Run::Command("next".into()), Run::Command("previous".into())]
        );
    }

    #[test]
    fn smooth_scrolling_steps_per_distance_and_swallows_the_partial_movement() {
        let bound = Bound::new(&[("Alt+WheelRight", "workspace-next")]);
        let mut bindings = Bindings::default();
        let now = Instant::now();
        assert!(bindings.wheel(&bound, ALT, false, 0.5, true, now));
        assert!(bound.ran().is_empty());
        assert!(bindings.wheel(&bound, ALT, false, 2.6, true, now));
        assert_eq!(bound.ran().len(), 3);
    }

    #[test]
    fn an_unbound_scroll_or_click_passes_through_to_the_app() {
        let bound = Bound::new(&[("Alt+WheelDown", "next"), ("Alt+MiddleClick", "unknown")]);
        let mut bindings = Bindings::default();
        let now = Instant::now();
        assert!(!bindings.wheel(&bound, NONE, true, 1.0, false, now));
        assert!(!bindings.wheel(&bound, CONTROL_OPTION, true, 1.0, false, now));
        assert!(!bindings.wheel(&bound, ALT, true, -1.0, false, now));
        assert!(!bindings.button(&bound, ALT, Trigger::Button4, true));
        assert!(!bindings.button(&bound, ALT, Trigger::MiddleClick, true));
        assert!(!bindings.button(&bound, ALT, Trigger::MiddleClick, false));
        let off = Bound {
            gestures: None,
            kept: Vec::new(),
            busy: Cell::new(false),
            ran: RefCell::default(),
            ways: RefCell::default(),
        };
        assert!(!bindings.wheel(&off, ALT, true, 1.0, false, now));
        // A command Nimble doesn't know is never bound, so its click passes.
        assert!(bound.ran().is_empty());
    }

    #[test]
    fn a_bound_button_runs_on_the_press_and_swallows_its_release_even_with_the_key_let_go() {
        let bound = Bound::new(&[("Alt+Button4", "workspace-previous")]);
        let mut bindings = Bindings::default();
        assert!(bindings.button(&bound, ALT, Trigger::Button4, true));
        assert!(bindings.button(&bound, NONE, Trigger::Button4, false));
        assert!(!bindings.button(&bound, NONE, Trigger::Button4, false));
        assert_eq!(bound.ran(), [Run::Command("workspace-previous".into())]);
    }

    #[test]
    fn a_busy_manager_keeps_the_last_bindings_until_tiling_turns_off() {
        let mut bound = Bound::new(&[
            ("Alt+WheelDown", "next"),
            ("Alt+MiddleClick", "toggle-float"),
        ]);
        let mut bindings = Bindings::default();
        let now = Instant::now();
        bound.busy.set(true);
        assert!(!bindings.wheel(&bound, ALT, true, 1.0, false, now));
        bound.busy.set(false);
        assert!(bindings.wheel(&bound, ALT, true, 1.0, false, now));
        bound.busy.set(true);
        assert!(bindings.wheel(&bound, ALT, true, 1.0, false, now));
        assert!(bindings.button(&bound, ALT, Trigger::MiddleClick, true));
        assert_eq!(bound.ran().len(), 3);
        bound.busy.set(false);
        bound.gestures = None;
        assert!(!bindings.wheel(&bound, ALT, true, 1.0, false, now));
        bound.busy.set(true);
        assert!(!bindings.wheel(&bound, ALT, true, 1.0, false, now));
        assert!(bound.ran().is_empty());
    }

    #[test]
    fn coasting_goes_where_the_scroll_it_follows_went_whatever_is_held_by_then() {
        use ScrollPhase::{Began, Ended, Momentum, Moved, Wheel};
        let bound = Bound::new(&[("Alt+WheelDown", "next")]);
        let mut bindings = Bindings::default();
        let now = Instant::now();
        let mut scroll = |held, down, phase| {
            let smooth = phase != Wheel;
            bindings.scroll(&bound, held, (down, 0.0), phase, smooth, now)
        };

        scroll(ALT, 0.0, Began);
        assert!(scroll(ALT, 0.4, Moved));
        scroll(NONE, 0.0, Ended);
        assert!(scroll(NONE, 3.0, Momentum), "the page must not coast on");
        assert!(scroll(ALT, 3.0, Momentum));
        assert!(!scroll(NONE, 1.0, Wheel), "a mouse wheel still scrolls");

        scroll(NONE, 0.0, Began);
        assert!(!scroll(NONE, 0.4, Moved));
        scroll(NONE, 0.0, Ended);
        assert!(!scroll(ALT, 3.0, Momentum), "the page must not stop dead");
        assert!(!scroll(NONE, 3.0, Momentum));
        assert!(bound.ran().is_empty(), "coasting takes no step");
    }

    #[test]
    fn a_long_four_finger_swipe_steps_workspaces_once_per_distance() {
        let bound = Bound::new(&[]);
        let mut swipes = Swipes::default();
        for at in [0.0, -0.4, -1.2, -2.1, -3.0] {
            swipes.frame(&bound, 4, (at, 0.0), false);
        }
        assert_eq!(bound.ran(), vec![Run::Command("workspace-next".into()); 3]);
        swipes.frame(&bound, 0, (0.0, 0.0), false);
        for at in [0.0, 0.5, 1.5] {
            swipes.frame(&bound, 2, (at, 0.0), false);
        }
        assert!(bound.ran().is_empty(), "two fingers scroll the app");
    }

    #[test]
    fn a_swipe_with_nothing_bound_runs_nothing() {
        let bound = Bound::new(&[("Swipe3Right", "off")]);
        let mut swipes = Swipes::default();
        for at in [0.0, 0.5, 1.5] {
            swipes.frame(&bound, 3, (at, 0.0), false);
        }
        assert!(bound.ran().is_empty());
    }

    #[test]
    fn swipes_start_off() {
        assert!(!PointerConfig::default().swipes);
        let config: PointerConfig =
            serde_json::from_value(serde_json::json!({ "swipes": true })).unwrap();
        assert!(config.swipes);
    }

    #[test]
    fn a_long_four_finger_swipe_up_opens_the_overview_once() {
        let bound = Bound::new(&[]);
        let mut swipes = Swipes::default();
        for at in [0.0, -0.5, -1.2, -2.4, -3.6] {
            swipes.frame(&bound, 4, (0.0, at), false);
        }
        assert_eq!(bound.ran(), [Run::Command("bar-panel overview".into())]);
        assert_eq!(bound.ways.take(), [Some(PanelWay::Open)]);
        swipes.frame(&bound, 0, (0.0, 0.0), false);
        for at in [0.0, 0.5, 1.2, 2.4] {
            swipes.frame(&bound, 4, (0.0, at), false);
        }
        assert_eq!(bound.ran(), [Run::Command("bar-panel overview".into())]);
        assert_eq!(
            bound.ways.take(),
            [Some(PanelWay::Close)],
            "down only closes"
        );
    }

    #[test]
    fn a_swipe_the_system_keeps_runs_nothing_and_the_others_still_run() {
        let mut bound = Bound::new(&[]);
        bound.kept = vec![Trigger::Swipe4Up, Trigger::Swipe4Down];
        let mut swipes = Swipes::default();
        for at in [(0.0, -1.2), (0.0, 1.2), (-1.2, 0.0)] {
            swipes.frame(&bound, 4, (0.0, 0.0), false);
            swipes.frame(&bound, 4, at, false);
            swipes.frame(&bound, 0, (0.0, 0.0), false);
        }
        assert_eq!(bound.ran(), [Run::Command("workspace-next".into())]);
    }

    #[test]
    fn a_flick_up_opens_the_overview_and_the_next_flick_down_closes_it() {
        let bound = Bound::new(&[]);
        let mut swipes = Swipes::default();
        for toward in [-0.6, 0.6] {
            swipes.frame(&bound, 4, (0.0, 0.0), false);
            swipes.frame(&bound, 4, (0.0, toward), false);
            swipes.frame(&bound, 0, (0.0, 0.0), false);
        }
        assert_eq!(
            bound.ways.take(),
            [Some(PanelWay::Open), Some(PanelWay::Close)]
        );
    }

    #[test]
    fn a_swipe_keeps_its_scrolling_and_coasting_from_the_app_until_a_new_scroll_begins() {
        use ScrollPhase::{Began, Ended, Momentum, Moved, Wheel};
        let swiping = SwipeScroll::Idle.touched(3, || true);
        assert!(swiping.scrolled(Began).1);
        assert!(swiping.scrolled(Moved).1);
        assert!(!swiping.scrolled(Ended).1, "the app sees its scroll end");
        assert!(!swiping.scrolled(Wheel).1, "a mouse wheel still scrolls");
        let lifting = swiping.touched(2, || true);
        assert!(lifting.scrolled(Moved).1);
        let lifted = lifting.touched(0, || true);
        assert!(lifted.scrolled(Momentum).1);
        let (idle, swallowed) = lifted.touched(2, || true).scrolled(Began);
        assert_eq!((idle, swallowed), (SwipeScroll::Idle, false));
        assert!(!idle.scrolled(Moved).1);
        assert!(!idle.scrolled(Momentum).1);
    }

    #[test]
    fn scrolling_reaches_the_app_unless_a_swipe_that_way_is_bound() {
        let bound = Bound::new(&[("Swipe4Left", "off"), ("Swipe4Right", "off")]);
        for (fingers, to, swallowed) in [
            (3, (0.0, 0.1), false),
            (3, (0.1, 0.9), false),
            (3, (0.5, 0.1), true),
            (4, (0.5, 0.1), false),
            (4, (0.1, 0.5), true),
            (5, (0.5, 0.1), false),
        ] {
            let mut swipes = Swipes::default();
            swipes.frame(&bound, fingers, (0.0, 0.0), false);
            swipes.frame(&bound, fingers, to, false);
            let scroll = SwipeScroll::Idle.touched(fingers, || swipes.bound(&bound));
            assert_eq!(
                scroll.scrolled(ScrollPhase::Moved).1,
                swallowed,
                "{fingers} fingers to {to:?}"
            );
        }
    }

    #[test]
    fn a_button_cancels_the_swipe_under_way() {
        let bound = Bound::new(&[]);
        let mut swipes = Swipes::default();
        swipes.frame(&bound, 3, (0.0, 0.0), false);
        swipes.frame(&bound, 3, (0.5, 0.0), false);
        swipes.cancel();
        swipes.frame(&bound, 3, (2.5, 0.0), false);
        assert!(bound.ran().is_empty());
    }
}
