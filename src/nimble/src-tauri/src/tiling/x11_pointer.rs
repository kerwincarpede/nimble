//! Catches a move-key drag on X11 with a button grab on the root window.
//! When another client, usually the window manager, already holds the move
//! key's drag, the grab is refused and the drag stays the desktop's.
//! Wheel and button bindings get their own grabs, so X11 hands Nimble only
//! the scrolls and clicks that run a command. While swipes are on, it
//! listens for XInput 2.4 swipe gestures (X.Org 21.1 or later, libinput),
//! which libinput reports only for three or more fingers.

use std::{
    cell::Cell,
    os::fd::AsRawFd,
    sync::{Arc, Once},
    time::{Duration, Instant},
};

use x11rb::{
    connection::Connection,
    errors::ConnectionError,
    protocol::{
        Event,
        xinput::{self, ConnectionExt as _, Device, XIEventMask},
        xproto::{
            Allow, ButtonIndex, ButtonPressEvent, ConnectionExt as _, EventMask, GrabMode, ModMask,
        },
    },
    rust_connection::RustConnection,
};

use super::{
    TilingConfig, WindowHandle, WindowId,
    drag::Windows,
    gestures::{Gestures, Lookup, Trigger},
    pointer::{
        self, Bindings, Button, Gesture, Grab, Grabbed, Live, ModifierDrag, Surface, Swipes,
    },
    tree::Rect,
    x11::{self, SizeLimits},
    x11_desktop::{Connected, connect},
    zones::Modifiers,
};
use crate::runtime::action::Platform;

/// How often the grab follows a changed move key.
const RECHECK: Duration = Duration::from_secs(1);

/// How far the fingers travel, in libinput's unaccelerated units, for one
/// swipe step.
const SWIPE_STEP: f64 = 250.0;

const NO_SWIPES: &str =
    "This X server can't report swipes. They need X.Org 21.1 or later with libinput.";

/// XInput 2.4's swipe begin, update and end, which x11rb names no mask for:
/// bits 30 and 31 of the first word and bit 0 of the second.
fn swipe_mask(on: bool) -> Vec<XIEventMask> {
    if on {
        vec![
            XIEventMask::from((1_u32 << 30) | (1_u32 << 31)),
            XIEventMask::from(1_u32),
        ]
    } else {
        vec![XIEventMask::from(0_u32)]
    }
}

/// X11's masks for buttons 1 to 5 being held.
const BUTTONS: u16 = 0x1F00;

/// Fixed-point 16.16 to a number.
fn fixed(value: i32) -> f64 {
    f64::from(value) / 65536.0
}

/// The modifier mask of a move key.
fn mask(keys: Modifiers) -> u16 {
    u16::from(keys.shift)
        | u16::from(keys.control) << 2
        | u16::from(keys.alt) << 3
        | u16::from(keys.command) << 6
}

/// Every mask the grab needs: the move key, and the move key with the zone
/// key, as X11 hands a press only to a grab of exactly the keys held. Each
/// comes with `⇧` for a resize, and with and without Caps Lock and Num
/// Lock, which X11 counts as modifiers.
pub(crate) fn grab_masks(keys: Modifiers, zone: Option<Modifiers>) -> Vec<(u8, u16)> {
    let mut bases = vec![mask(keys)];
    if let Some(zone) = zone.map(mask)
        && !bases.contains(&(bases[0] | zone))
    {
        bases.push(bases[0] | zone);
    }
    let mut masks = Vec::new();
    for button in [1_u8, 3] {
        for &base in &bases {
            let mut held = vec![base];
            if button == 1 && base & 1 == 0 {
                held.push(base | 1);
            }
            for mask in held {
                for locks in LOCKS {
                    if !masks.contains(&(button, mask | locks)) {
                        masks.push((button, mask | locks));
                    }
                }
            }
        }
    }
    masks
}

const LOCKS: [u16; 4] = [0, 1 << 1, 1 << 4, (1 << 1) | (1 << 4)];

/// The X11 button for a binding's trigger: the wheel is buttons 4 to 7.
/// A swipe has none.
const fn x_button(trigger: Trigger) -> Option<u8> {
    Some(match trigger {
        Trigger::MiddleClick => 2,
        Trigger::WheelUp => 4,
        Trigger::WheelDown => 5,
        Trigger::WheelLeft => 6,
        Trigger::WheelRight => 7,
        Trigger::Button4 => 8,
        Trigger::Button5 => 9,
        Trigger::Swipe3Left
        | Trigger::Swipe3Right
        | Trigger::Swipe3Up
        | Trigger::Swipe3Down
        | Trigger::Swipe4Left
        | Trigger::Swipe4Right
        | Trigger::Swipe4Up
        | Trigger::Swipe4Down => return None,
    })
}

const fn trigger_of(button: u8) -> Option<Trigger> {
    Some(match button {
        2 => Trigger::MiddleClick,
        4 => Trigger::WheelUp,
        5 => Trigger::WheelDown,
        6 => Trigger::WheelLeft,
        7 => Trigger::WheelRight,
        8 => Trigger::Button4,
        9 => Trigger::Button5,
        _ => return None,
    })
}

/// Every grab the bindings need, each with and without the lock keys.
pub(crate) fn binding_masks(gestures: &Gestures) -> Vec<(u8, u16)> {
    let mut masks: Vec<(u8, u16)> = gestures
        .chords()
        .filter_map(|chord| Some((x_button(chord.trigger)?, mask(chord.keys))))
        .flat_map(|(button, keys)| LOCKS.into_iter().map(move |locks| (button, keys | locks)))
        .collect();
    masks.sort_unstable();
    masks.dedup();
    masks
}

struct X {
    desktop: Connected,
    read_with_the_smallest: Cell<Option<(u32, SizeLimits)>>,
}

impl X {
    fn new(desktop: Connected) -> Self {
        Self {
            desktop,
            read_with_the_smallest: Cell::default(),
        }
    }
}

impl Surface for X {
    fn frame(&self, window: &WindowHandle) -> Option<Rect> {
        let client = u32::try_from(*window.native::<WindowId>()?).ok()?;
        self.desktop
            .frame_within(client, self.desktop.extents(client))
    }
    fn set_frame(&self, window: &WindowHandle, frame: Rect) {
        if let Some(client) = window
            .native::<WindowId>()
            .and_then(|&id| u32::try_from(id).ok())
        {
            self.desktop
                .move_to(client, frame, self.desktop.extents(client));
        }
    }
    fn settled(&self) {
        crate::manager::window_settled();
    }
    fn smallest(&self, window: &WindowHandle) -> Option<(i32, i32)> {
        let client = u32::try_from(*window.native::<WindowId>()?).ok()?;
        let limits = self.desktop.size_limits(client);
        let smallest = limits.smallest;
        self.read_with_the_smallest.set(Some((client, limits)));
        smallest
    }
    fn largest(&self, window: &WindowHandle) -> Option<(i32, i32)> {
        let client = u32::try_from(*window.native::<WindowId>()?).ok()?;
        match self.read_with_the_smallest.take() {
            Some((read, limits)) if read == client => limits.largest,
            _ => self.desktop.size_limits(client).largest,
        }
    }
}

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let (Some((conn, root, _)), Some(surface)) = (connect(), connect()) else {
            return;
        };
        let conn = Arc::new(conn);
        let grabs = Arc::clone(&conn);
        let _ = std::thread::Builder::new()
            .name("nimble-move-key-grab".into())
            .spawn(move || keep_grab(&grabs, root));
        let _ = std::thread::Builder::new()
            .name("nimble-move-key".into())
            .spawn(move || follow(&conn, &X::new(Connected::new(surface))));
    });
}

struct RootGrab<'a> {
    conn: &'a RustConnection,
    root: u32,
}

impl Grab for RootGrab<'_> {
    fn take(&self, keys: Modifiers, zone: Option<Modifiers>) -> bool {
        let events =
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        let grab = |(button, modifiers): (u8, u16)| {
            self.conn
                .grab_button(
                    false,
                    self.root,
                    events,
                    GrabMode::SYNC,
                    GrabMode::ASYNC,
                    x11rb::NONE,
                    x11rb::NONE,
                    ButtonIndex::from(button),
                    ModMask::from(modifiers),
                )
                .ok()
                .and_then(|cookie| cookie.check().ok())
                .is_some()
        };
        let needed = grab_masks(keys, None);
        if !needed.iter().all(|&mask| grab(mask)) {
            return false;
        }
        // The zone key's grab is a bonus: when the desktop holds it, a move
        // key drag still works, only without zones.
        for extra in grab_masks(keys, zone) {
            if !needed.contains(&extra) {
                grab(extra);
            }
        }
        true
    }
    fn release(&self) {
        // Only the move key's buttons: the bindings hold the others.
        for button in [ButtonIndex::M1, ButtonIndex::M3] {
            let _ = self.conn.ungrab_button(button, self.root, ModMask::ANY);
        }
        let _ = self.conn.flush();
    }
}

impl RootGrab<'_> {
    /// Listens for swipes on the root while they are on. Returns why it
    /// can't, when the X server is older than XInput 2.4.
    fn swipes(&self, on: bool) -> Option<&'static str> {
        if on {
            let version = self
                .conn
                .xinput_xi_query_version(2, 4)
                .ok()
                .and_then(|cookie| cookie.reply().ok());
            if version.is_none_or(|reply| (reply.major_version, reply.minor_version) < (2, 4)) {
                return Some(NO_SWIPES);
            }
        }
        let events = xinput::EventMask {
            deviceid: u16::from(Device::ALL_MASTER),
            mask: swipe_mask(on),
        };
        let _ = self
            .conn
            .xinput_xi_select_events(self.root, &[events])
            .map(|_| self.conn.flush());
        None
    }

    /// Follows changed bindings. A chord another client holds stays its.
    fn bindings(&self, held: &mut Vec<(u8, u16)>, wanted: Vec<(u8, u16)>) {
        if *held == wanted {
            return;
        }
        for &(button, modifiers) in held.iter() {
            let _ = self.conn.ungrab_button(
                ButtonIndex::from(button),
                self.root,
                ModMask::from(modifiers),
            );
        }
        let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE;
        for &(button, modifiers) in &wanted {
            let _ = self.conn.grab_button(
                false,
                self.root,
                events,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
                x11rb::NONE,
                x11rb::NONE,
                ButtonIndex::from(button),
                ModMask::from(modifiers),
            );
        }
        let _ = self.conn.flush();
        *held = wanted;
    }
}

/// Grabs the move key's drag on the root, and lets it go again when the
/// move key changes or Nimble stops arranging windows.
fn keep_grab(conn: &RustConnection, root: u32) {
    let grab = RootGrab { conn, root };
    let mut grabbed = Grabbed::default();
    let mut bound = Vec::new();
    let mut swiping = false;
    let mut off = 0_u8;
    loop {
        let config = crate::manager::tiling_config();
        // A busy manager reads as off once; stop only when it says so twice.
        off = if config.as_ref().is_some_and(|config| config.pointer.swipes) {
            0
        } else {
            off.saturating_add(1)
        };
        let wanted = off == 0 || (swiping && off < 2);
        if wanted != swiping {
            let problem = grab.swipes(wanted);
            swiping = wanted && problem.is_none();
            pointer::set_swipes_unavailable(problem);
        }
        let wanted = config
            .as_ref()
            .and_then(|config| config.pointer.move_key(Platform::Linux));
        let zone = config
            .as_ref()
            .and_then(|config| config.zone_key(Platform::Linux));
        if let Some(refused) = grabbed.follow(&grab, wanted, zone) {
            pointer::set_refused(refused);
        }
        // A busy manager keeps the grabs it has, so a scroll never slips
        // through to an app while it works.
        match crate::manager::tiling_gestures(Platform::Linux) {
            Lookup::Bound(gestures) => grab.bindings(&mut bound, binding_masks(&gestures)),
            Lookup::Off => grab.bindings(&mut bound, Vec::new()),
            Lookup::Busy => {}
        }
        std::thread::sleep(RECHECK);
    }
}

fn next_event(
    conn: &RustConnection,
    wait: Option<Duration>,
) -> Result<Option<Event>, ConnectionError> {
    let Some(wait) = wait else {
        return conn.wait_for_event().map(Some);
    };
    if let Some(event) = conn.poll_for_event()? {
        return Ok(Some(event));
    }
    let mut socket = libc::pollfd {
        fd: conn.stream().as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let wait = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX);
    unsafe { libc::poll(&raw mut socket, 1, wait) };
    conn.poll_for_event()
}

fn wanted_gesture(press: &ButtonPressEvent) -> Option<(TilingConfig, Gesture)> {
    let button = match press.detail {
        1 => Button::Primary,
        3 => Button::Secondary,
        _ => return None,
    };
    let held = x11::modifiers(u16::from(press.state));
    let settings = crate::manager::tiling_config()?;
    let gesture = settings.pointer.gesture(Platform::Linux, button, held)?;
    Some((settings, gesture))
}

const fn answer(dragging: bool) -> Allow {
    if dragging {
        Allow::ASYNC_POINTER
    } else {
        Allow::REPLAY_POINTER
    }
}

fn follow(conn: &RustConnection, surface: &X) {
    let mut drag = ModifierDrag::default();
    let mut config = TilingConfig::default();
    let mut pending = None;
    let mut bindings = Bindings::default();
    let mut swipes = Swipes::default();
    let mut swiped = (0.0, 0.0);
    let runner = Live(Platform::Linux);
    loop {
        let event = match pending.take() {
            Some(event) => event,
            None => match next_event(conn, drag.key_check()) {
                Ok(Some(event)) => event,
                Ok(None) => {
                    if let Some((_, held)) = surface.desktop.pointer() {
                        drag.check_keys(&Windows, || {
                            config.modifier_drag_keys(Platform::Linux, x11::modifiers(held))
                        });
                    }
                    continue;
                }
                Err(_) => {
                    // The connection is gone, and the release with it.
                    drag.cancel(&Windows, surface);
                    pointer::set_dragging(false);
                    surface.desktop.watch_escape(false);
                    return;
                }
            },
        };
        if matches!(event, Event::ButtonPress(_)) {
            swipes.cancel();
        }
        match event {
            Event::XinputGestureSwipeBegin(begin) => {
                swiped = (0.0, 0.0);
                let fingers = usize::try_from(begin.detail).unwrap_or(0);
                swipes.frame(&runner, fingers, swiped, false);
            }
            Event::XinputGestureSwipeUpdate(update) => {
                swiped.0 += fixed(update.delta_unaccel_x) / SWIPE_STEP;
                swiped.1 += fixed(update.delta_unaccel_y) / SWIPE_STEP;
                let fingers = usize::try_from(update.detail).unwrap_or(0);
                // The swipe carries no buttons, and a click on the touchpad
                // reaches Nimble only when bound, so ask for them.
                let button = surface
                    .desktop
                    .pointer()
                    .is_some_and(|(_, held)| held & BUTTONS != 0);
                swipes.frame(&runner, fingers, swiped, button);
            }
            Event::XinputGestureSwipeEnd(end) => {
                if end
                    .flags
                    .contains(xinput::GestureSwipeEventFlags::GESTURE_SWIPE_CANCELLED)
                {
                    swipes.cancel();
                }
                swipes.frame(&runner, 0, (0.0, 0.0), false);
            }
            Event::ButtonPress(press) if trigger_of(press.detail).is_some() => {
                let Some(trigger) = trigger_of(press.detail) else {
                    continue;
                };
                let held = x11::modifiers(u16::from(press.state));
                if trigger.wheel() {
                    let by = if matches!(trigger, Trigger::WheelUp | Trigger::WheelLeft) {
                        -1.0
                    } else {
                        1.0
                    };
                    let vertical = matches!(trigger, Trigger::WheelUp | Trigger::WheelDown);
                    bindings.wheel(&runner, held, vertical, by, false, Instant::now());
                } else {
                    bindings.button(&runner, held, trigger, true);
                }
            }
            Event::ButtonRelease(release) if trigger_of(release.detail).is_some() => {
                if let Some(trigger) = trigger_of(release.detail).filter(|trigger| !trigger.wheel())
                {
                    bindings.button(&runner, Modifiers::default(), trigger, false);
                }
            }
            Event::ButtonPress(press) => {
                if !drag.active()
                    && let Some((settings, gesture)) = wanted_gesture(&press)
                {
                    config = settings;
                    let at = (i32::from(press.root_x), i32::from(press.root_y));
                    if press.child != x11rb::NONE
                        && let Some(client) = surface.desktop.client_in(press.child)
                    {
                        drag.press(
                            surface,
                            gesture,
                            WindowHandle::new(WindowId::from(client)),
                            at,
                        );
                    }
                    pointer::set_dragging(drag.active());
                    surface.desktop.watch_escape(drag.active());
                }
                let _ = conn.allow_events(answer(drag.active()), x11rb::CURRENT_TIME);
                let _ = conn.flush();
            }
            Event::MotionNotify(mut motion) if drag.active() => {
                // Only the latest of several waiting motions matters.
                while let Ok(Some(next)) = conn.poll_for_event() {
                    if let Event::MotionNotify(later) = next {
                        motion = later;
                    } else {
                        pending = Some(next);
                        break;
                    }
                }
                let held = x11::modifiers(u16::from(motion.state));
                let keys = || config.modifier_drag_keys(Platform::Linux, held);
                if surface.desktop.escape_pressed() {
                    drag.escape(&Windows, surface, keys);
                }
                let at = (i32::from(motion.root_x), i32::from(motion.root_y));
                drag.motion(&Windows, surface, at, keys);
            }
            Event::ButtonRelease(release) if drag.active() => {
                let held = x11::modifiers(u16::from(release.state));
                let keys = || config.modifier_drag_keys(Platform::Linux, held);
                // `Esc` pressed while the pointer stood still.
                if surface.desktop.escape_pressed() {
                    drag.escape(&Windows, surface, keys);
                }
                drag.release(&Windows, surface, keys);
                pointer::set_dragging(false);
                surface.desktop.watch_escape(false);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_with_the_move_key_reaches_the_app_when_no_window_is_dragged() {
        assert_eq!(answer(false), Allow::REPLAY_POINTER);
        assert_eq!(answer(true), Allow::ASYNC_POINTER);
    }

    #[test]
    fn the_grab_covers_resize_and_the_lock_keys() {
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let masks = grab_masks(alt, None);
        assert!(masks.contains(&(1, 8)));
        assert!(masks.contains(&(1, 9)));
        assert!(masks.contains(&(3, 8 | 16 | 2)));
        assert!(!masks.contains(&(3, 9)));
        assert_eq!(masks.len(), 12);
        let alt_shift = Modifiers { shift: true, ..alt };
        assert_eq!(grab_masks(alt_shift, None).len(), 8);
    }

    #[test]
    fn the_grab_covers_the_zone_key_held_with_the_move_key() {
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let masks = grab_masks(alt, Some(control));
        assert!(masks.contains(&(1, 8 | 4)));
        assert!(masks.contains(&(1, 8 | 4 | 1)));
        assert!(masks.contains(&(1, 8 | 4 | 2 | 16)));
        assert!(masks.contains(&(3, 8 | 4)));
        assert!(!masks.contains(&(3, 8 | 4 | 1)));
        assert_eq!(masks.len(), 24);
        let alt_control = Modifiers {
            alt: true,
            ..control
        };
        assert_eq!(grab_masks(alt_control, Some(control)).len(), 12);
    }

    #[test]
    fn the_swipe_mask_selects_xinput_2_4_swipes_only_while_on() {
        let on: Vec<u32> = swipe_mask(true).into_iter().map(u32::from).collect();
        assert_eq!(on, [0xC000_0000, 1]);
        let off: Vec<u32> = swipe_mask(false).into_iter().map(u32::from).collect();
        assert_eq!(off, [0]);
        assert!((fixed(0x18000) - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn the_bindings_grab_only_their_buttons_with_the_lock_keys() {
        let table = [
            ("Alt+WheelDown".to_owned(), "next".into()),
            ("Alt+Button4".to_owned(), "workspace-previous".into()),
        ]
        .into_iter()
        .collect();
        let masks = binding_masks(&Gestures::new(&table, Platform::Linux));
        assert_eq!(masks.len(), 8);
        assert!(masks.contains(&(5, 8)));
        assert!(masks.contains(&(8, 8 | 2)));
        assert!(!masks.iter().any(|(button, _)| [1, 3].contains(button)));
        for button in 1..=12 {
            if let Some(trigger) = trigger_of(button) {
                assert_eq!(x_button(trigger), Some(button));
            }
        }
    }
}
