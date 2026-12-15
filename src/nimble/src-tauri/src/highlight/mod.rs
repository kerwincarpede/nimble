use std::sync::{
    Condvar, LazyLock, Mutex, MutexGuard,
    atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[cfg(target_os = "macos")]
use tauri::WebviewWindow;
use tauri::{AppHandle, Listener, Manager, Runtime};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod macos_overlay;
#[cfg(any(test, target_os = "macos"))]
pub(crate) mod observers;
pub mod paint;
#[cfg(target_os = "macos")]
mod skylight;
#[cfg(target_os = "macos")]
pub(crate) mod wake;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
mod windows_overlay;
#[cfg(target_os = "windows")]
use windows as platform;
#[cfg(target_os = "linux")]
mod linux_overlay;
#[cfg(target_os = "linux")]
pub(crate) mod x11;
#[cfg(target_os = "linux")]
use x11 as platform;
#[cfg(target_os = "linux")]
mod gnome;

/// Redraws the GNOME highlight after the extension reports a change.
#[cfg(target_os = "linux")]
pub(crate) fn gnome_changed() {
    gnome::changed();
}

/// On GNOME Wayland, Nimble's extension draws the highlight itself.
#[cfg(target_os = "linux")]
fn extension_draws() -> bool {
    gnome::available()
}
#[cfg(not(target_os = "linux"))]
fn extension_draws() -> bool {
    false
}

fn start_drawing<R: Runtime>(app: AppHandle<R>, extension: bool) {
    #[cfg(target_os = "linux")]
    if extension {
        gnome::start();
        // Redraw now so a settings change shows at once.
        gnome::changed();
        return;
    }
    let _ = extension;
    platform::start(app);
}

/// Stops the extension's drawing and, where this system has one, the
/// window watcher.
fn stop_drawing(watcher: bool) {
    #[cfg(target_os = "linux")]
    gnome::stop();
    if watcher {
        platform::stop();
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod platform {
    pub(super) fn supported() -> bool {
        false
    }
    pub(super) fn start<R: tauri::Runtime>(_app: tauri::AppHandle<R>) {}
    pub(super) fn stop() {}
}

pub const SETTING: &str = "highlight";
pub const LABEL_PREFIX: &str = "highlight-";
pub const MARK_LABEL: &str = "highlight-mark";
const SEPARATE_MARK: bool = cfg!(target_os = "macos");
pub const MARK_MARGIN: f64 = 64.0;

pub const MAX_WIDTH: u8 = 12;
pub const MIN_OPACITY: u8 = 10;
pub const MAX_ROUNDNESS: u8 = 24;

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    #[default]
    #[serde(alias = "corners", alias = "tag", alias = "none")]
    Frame,
    Aura,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    #[default]
    Outside,
    Inside,
    Center,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    #[serde(alias = "flash")]
    Jump,
    Glide,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Auto {
    #[default]
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Roundness {
    Auto(Auto),
    Pixels(u8),
}

impl Default for Roundness {
    fn default() -> Self {
        Self::Auto(Auto::Auto)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct HighlightSettings {
    pub enabled: bool,
    pub mark: Mark,
    pub color: String,
    pub blend: u8,
    pub width: u8,
    pub opacity: u8,
    pub roundness: Roundness,
    pub placement: Placement,
    pub motion: Motion,
    pub signals: bool,
    pub hide_in_full_screen: bool,
    pub hide_while_moving: bool,
    pub ignore: Vec<String>,
    pub presets: Vec<Value>,
    pub custom: Option<Value>,
}

impl Default for HighlightSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mark: Mark::Frame,
            color: "accent".into(),
            blend: 0,
            width: 2,
            opacity: 100,
            roundness: Roundness::Pixels(16),
            placement: Placement::Outside,
            motion: Motion::Jump,
            signals: true,
            hide_in_full_screen: true,
            hide_while_moving: false,
            ignore: Vec::new(),
            presets: Vec::new(),
            custom: None,
        }
    }
}

impl HighlightSettings {
    pub fn clamped(self) -> Self {
        let color = self.color.trim().to_ascii_lowercase();
        let color = if matches!(color.as_str(), "accent" | "system" | "desk")
            || crate::manager::desk_config::is_hex_color(&color)
        {
            color
        } else {
            "accent".into()
        };
        Self {
            color,
            blend: self.blend.min(100),
            width: self.width.clamp(1, MAX_WIDTH),
            opacity: self.opacity.clamp(MIN_OPACITY, 100),
            roundness: match self.roundness {
                Roundness::Pixels(px) => Roundness::Pixels(px.min(MAX_ROUNDNESS)),
                auto => auto,
            },
            ..self
        }
    }

    pub fn ignores(&self, app: &str) -> bool {
        !app.is_empty()
            && self
                .ignore
                .iter()
                .any(|i| i.trim().eq_ignore_ascii_case(app))
    }

    pub fn from_value(value: Option<Value>) -> Self {
        value
            .and_then(|value| serde_json::from_value::<Self>(value).ok())
            .unwrap_or_default()
            .clamped()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Focused {
    pub rect: Rect,
    pub app: String,
    pub title: String,
    pub full_screen: bool,
    pub pid: u32,
    pub window: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    pub paused: bool,
    pub desk_color: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightState {
    pub visible: bool,
    pub rect: Option<Rect>,
    pub settings: HighlightSettings,
    pub desk_color: Option<String>,
    pub signal: Option<&'static str>,
    pub solid: bool,
    pub moving: bool,
    pub mark: bool,
    pub fill: Option<f64>,
    pub label: String,
    pub serial: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Display {
    area: Rect,
    css: f64,
}

impl Display {
    fn holds(&self, rect: Rect) -> bool {
        let (cx, cy) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        cx >= self.area.x
            && cx < self.area.x + self.area.width
            && cy >= self.area.y
            && cy < self.area.y + self.area.height
    }

    fn overlaps(&self, rect: Rect) -> bool {
        rect.x < self.area.x + self.area.width
            && rect.x + rect.width > self.area.x
            && rect.y < self.area.y + self.area.height
            && rect.y + rect.height > self.area.y
    }
}

#[derive(Default)]
struct Inner {
    colours: FocusColours,
    settings: HighlightSettings,
    focused: Option<Focused>,
    context: Context,
    moving: bool,
    overview: bool,
    leader: bool,
    serial: u64,
    running: bool,
    /// A compositor backend reports frames through `report_frame`.
    frames: bool,
    native: bool,
    overlays: Vec<(String, Display)>,
    sent: Vec<(String, HighlightState)>,
    #[cfg(any(not(target_os = "windows"), test))]
    mark_frame: Option<(Option<Rect>, u64)>,
    publish_seq: u64,
    native_window: Option<u64>,
    landed: Vec<(String, (f64, f64))>,
    layout: LayoutTransition,
}

#[derive(Default)]
struct LayoutTransition {
    active: usize,
    generation: u64,
    hidden: bool,
}

impl LayoutTransition {
    fn begin(&mut self) -> bool {
        self.active += 1;
        self.generation += 1;
        !std::mem::replace(&mut self.hidden, true)
    }

    fn ready(&self) -> Option<u64> {
        (self.hidden && self.active == 0).then_some(self.generation)
    }

    fn end(&mut self) -> bool {
        let Some(active) = self.active.checked_sub(1) else {
            return false;
        };
        self.active = active;
        self.ready().is_some()
    }
}

pub struct LayoutChange {
    on_end: Option<Box<dyn FnOnce() + Send>>,
    #[cfg(test)]
    local: bool,
}

impl Drop for LayoutChange {
    fn drop(&mut self) {
        #[cfg(test)]
        if self.local {
            if let Some(on_end) = self.on_end.take() {
                on_end();
            }
            return;
        }
        if lock().layout.end()
            && let Some(on_end) = self.on_end.take()
        {
            on_end();
        }
    }
}

#[cfg(test)]
pub(crate) fn test_layout_change(on_end: impl FnOnce() + Send + 'static) -> LayoutChange {
    LayoutChange {
        on_end: Some(Box::new(on_end)),
        local: true,
    }
}

pub(crate) fn begin_layout_change<R: Runtime>(app: &AppHandle<R>) -> LayoutChange {
    let first = lock().layout.begin();
    if first {
        publish(app);
        #[cfg(target_os = "windows")]
        windows::clear_border();
        #[cfg(target_os = "linux")]
        if extension_draws() {
            gnome::changed();
        }
    }
    let handle = app.clone();
    LayoutChange {
        on_end: Some(Box::new(move || finish_layout_change(&handle))),
        #[cfg(test)]
        local: false,
    }
}

fn finish_layout_change<R: Runtime>(app: &AppHandle<R>) {
    {
        let mut inner = lock();
        if !inner.running {
            if inner.layout.ready().is_some() {
                inner.layout.hidden = false;
                inner.moving = false;
            }
            return;
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        macos::wake();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = app;
        windows::wake();
    }
    #[cfg(target_os = "linux")]
    {
        if extension_draws() {
            let mut inner = lock();
            if inner.layout.ready().is_some() {
                inner.layout.hidden = false;
                inner.moving = false;
            }
            drop(inner);
            gnome::changed();
        } else if x11::supported() {
            x11::wake();
        } else {
            let resumed = {
                let mut inner = lock();
                if inner.layout.ready().is_some() {
                    inner.layout.hidden = false;
                    inner.moving = false;
                    refresh_context(&mut inner, crate::manager::highlight_context);
                    true
                } else {
                    false
                }
            };
            if resumed {
                publish(app);
            }
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let resumed = {
            let mut inner = lock();
            if inner.layout.ready().is_some() {
                inner.layout.hidden = false;
                inner.moving = false;
                true
            } else {
                false
            }
        };
        if resumed {
            publish(app);
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(super) fn layout_refresh() -> Option<u64> {
    lock().layout.ready()
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(super) fn layout_hidden() -> bool {
    lock().layout.hidden
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn resume_layout<R: Runtime>(
    app: &AppHandle<R>,
    generation: u64,
    focused: Option<Focused>,
) -> bool {
    if !take_after_layout(
        &mut lock(),
        generation,
        focused,
        crate::manager::highlight_context,
    ) {
        return false;
    }
    publish(app);
    true
}

#[cfg(target_os = "windows")]
pub(super) fn take_layout(generation: u64, focused: Option<Focused>) -> bool {
    take_after_layout(
        &mut lock(),
        generation,
        focused,
        crate::manager::highlight_context,
    )
}

#[cfg(target_os = "windows")]
pub(super) fn publish_now<R: Runtime>(app: &AppHandle<R>) {
    publish(app);
}

fn take_after_layout(
    inner: &mut Inner,
    generation: u64,
    focused: Option<Focused>,
    context: impl Fn(u64) -> Option<Context>,
) -> bool {
    if inner.layout.ready() != Some(generation) {
        return false;
    }
    let native = inner.native_window.take();
    take(inner, focused, context);
    inner.native_window = native;
    inner.moving = false;
    inner.layout.hidden = false;
    true
}

static STATE: LazyLock<Mutex<Inner>> = LazyLock::new(Mutex::default);

fn lock() -> MutexGuard<'static, Inner> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

const HELPER_TITLES: [&str; 2] = ["Nimble leader", OVERLAY_TITLE];
const OVERLAY_TITLE: &str = "Nimble focus";

fn helper(focused: &Focused) -> bool {
    focused.pid == std::process::id() && HELPER_TITLES.contains(&focused.title.as_str())
}

fn shows(settings: &HighlightSettings, focused: Option<&Focused>) -> bool {
    let Some(focused) = focused else {
        return false;
    };
    let full_screen = settings.hide_in_full_screen && focused.full_screen;
    settings.enabled
        && !helper(focused)
        && !full_screen
        && !settings.ignores(&focused.app)
        && focused.rect.width > 0.0
        && focused.rect.height > 0.0
}

fn signal(settings: &HighlightSettings, leader: bool, paused: bool) -> Option<&'static str> {
    if !settings.signals {
        None
    } else if leader {
        Some("leader")
    } else if paused {
        Some("paused")
    } else {
        None
    }
}

fn relative(rect: Rect, display: Display) -> Rect {
    Rect {
        x: (rect.x - display.area.x) * display.css,
        y: (rect.y - display.area.y) * display.css,
        width: rect.width * display.css,
        height: rect.height * display.css,
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn landed(inner: &mut Inner, label: &str, origin: (f64, f64)) -> bool {
    match inner.landed.iter_mut().find(|(l, _)| l == label) {
        Some((_, at)) if *at == origin => false,
        Some((_, at)) => {
            *at = origin;
            true
        }
        None => {
            inner.landed.push((label.into(), origin));
            true
        }
    }
}

#[cfg(target_os = "linux")]
fn report_landed<R: Runtime>(app: &AppHandle<R>, label: &str, origin: (f64, f64)) {
    if landed(&mut lock(), label, origin) {
        publish(app);
    }
}

/// The display an overlay covers, starting where the overlay really is.
fn overlay_display(inner: &Inner, label: &str, display: Display) -> Display {
    match inner.landed.iter().find(|(l, _)| l == label) {
        Some(&(_, (x, y))) => Display {
            area: Rect {
                x,
                y,
                ..display.area
            },
            ..display
        },
        None => display,
    }
}

fn marked(inner: &Inner) -> bool {
    if inner.layout.hidden || inner.context.hidden {
        return false;
    }
    let signal = signal(&inner.settings, inner.leader, inner.context.paused);
    let native = inner.native && signal.is_none();
    let moving = inner.settings.hide_while_moving && inner.moving;
    !native && !inner.overview && !moving && shows(&inner.settings, inner.focused.as_ref())
}

fn state_for(inner: &Inner, display: Display) -> HighlightState {
    state_on(inner, display, !SEPARATE_MARK)
}

fn state_on(inner: &Inner, display: Display, mark: bool) -> HighlightState {
    let signal = signal(&inner.settings, inner.leader, inner.context.paused);
    let visible = marked(inner);
    let rect = inner
        .focused
        .as_ref()
        .filter(|f| visible && mark && (display.holds(f.rect) || display.overlaps(f.rect)))
        .map(|f| relative(f.rect, display));
    HighlightState {
        visible: visible && mark && rect.is_some(),
        rect,
        settings: HighlightSettings {
            presets: Vec::new(),
            custom: None,
            ignore: Vec::new(),
            ..inner.settings.clone()
        },
        desk_color: inner.context.desk_color.clone(),
        signal,
        solid: solid(),
        moving: inner.moving,
        mark,
        fill: None,
        label: String::new(),
        serial: inner.serial,
    }
}

#[cfg(any(not(target_os = "windows"), test))]
fn mark_state(inner: &Inner) -> HighlightState {
    HighlightState {
        visible: marked(inner),
        rect: None,
        solid: false,
        mark: true,
        fill: Some(MARK_MARGIN),
        ..state_on(inner, Display::default(), false)
    }
}

#[cfg(any(not(target_os = "windows"), test))]
fn mark_frame(inner: &Inner) -> Option<Rect> {
    let focused = inner.focused.as_ref().filter(|_| marked(inner))?;
    Some(around(focused.rect))
}

#[cfg(any(not(target_os = "windows"), test))]
fn around(rect: Rect) -> Rect {
    Rect {
        x: rect.x - MARK_MARGIN,
        y: rect.y - MARK_MARGIN,
        width: rect.width + MARK_MARGIN * 2.0,
        height: rect.height + MARK_MARGIN * 2.0,
    }
}

#[cfg(any(target_os = "macos", test))]
fn apply_native_move(inner: &mut Inner, window: u64, rect: Rect) -> bool {
    if inner.layout.hidden {
        return false;
    }
    let Some(focused) = inner.focused.as_mut().filter(|f| f.window == window) else {
        return false;
    };
    if focused.rect == rect {
        return false;
    }
    focused.rect = rect;
    inner.moving = true;
    true
}

#[cfg(target_os = "macos")]
fn moved_natively<R: Runtime>(app: &AppHandle<R>, window: u64, rect: Rect) {
    if !apply_native_move(&mut lock(), window, rect) {
        return;
    }
    publish(app);
}

#[cfg(any(target_os = "macos", test))]
fn should_apply_mark(
    frame: Option<Rect>,
    seq: u64,
    current_frame: Option<(Option<Rect>, u64)>,
    current_seq: u64,
) -> bool {
    if frame.is_none() {
        current_frame.is_none_or(|(now, _)| now.is_none())
    } else {
        current_seq == seq
    }
}

#[cfg(target_os = "macos")]
fn native_window(window: Option<u64>) {
    lock().native_window = window;
}

#[cfg(target_os = "linux")]
fn solid() -> bool {
    !wayland() && !x11::composited()
}

#[cfg(not(target_os = "linux"))]
fn solid() -> bool {
    false
}

static DARK: AtomicBool = AtomicBool::new(false);

fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

fn store_dark<R: Runtime>(app: &AppHandle<R>, dark: bool) {
    if DARK.swap(dark, Ordering::SeqCst) != dark {
        let running = {
            let mut inner = lock();
            inner.sent.clear();
            let Inner {
                colours, settings, ..
            } = &mut *inner;
            colours.paint(settings, is_dark());
            inner.running
        };
        if running {
            publish(app);
        }
    }
}

pub(crate) fn refresh_theme<R: Runtime>(app: &AppHandle<R>) {
    let explicit = app
        .try_state::<crate::appearance::Appearance>()
        .map(|state| state.theme());
    match explicit {
        Some(crate::appearance::Theme::Dark) => store_dark(app, true),
        Some(crate::appearance::Theme::Light) => store_dark(app, false),
        _ => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let dark = handle
                    .get_webview_window(crate::background::MAIN)
                    .and_then(|window| window.theme().ok())
                    .is_some_and(|theme| theme == tauri::Theme::Dark);
                store_dark(&handle, dark);
            });
        }
    }
}

pub(crate) fn on_theme_changed<R: Runtime>(app: &AppHandle<R>, dark: bool) {
    let resolved = match app
        .try_state::<crate::appearance::Appearance>()
        .map(|state| state.theme())
    {
        Some(crate::appearance::Theme::Dark) => true,
        Some(crate::appearance::Theme::Light) => false,
        _ => dark,
    };
    store_dark(app, resolved);
}

fn publish<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "windows")]
    {
        let _ = app;
        let (seq, dark, windows_entries) = {
            let mut inner = lock();
            let dark = is_dark();
            let mut states: Vec<(String, Display, HighlightState)> = inner
                .overlays
                .iter()
                .map(|(label, display)| {
                    let actual = overlay_display(&inner, label, *display);
                    let mut state = state_for(&inner, actual);
                    state.label = label.clone();
                    (label.clone(), actual, state)
                })
                .collect();
            let mut changed = false;
            for (label, _, state) in &states {
                if !inner
                    .sent
                    .iter()
                    .any(|(sent, before)| sent == label && before == state)
                {
                    changed = true;
                    match inner.sent.iter_mut().find(|(sent, _)| sent == label) {
                        Some((_, before)) => *before = state.clone(),
                        None => inner.sent.push((label.clone(), state.clone())),
                    }
                }
            }
            if !changed {
                return;
            }
            inner.publish_seq += 1;
            let entries = states
                .drain(..)
                .map(|(label, display, state)| windows_overlay::OverlayEntry {
                    label,
                    area: display.area,
                    css: display.css,
                    state,
                })
                .collect::<Vec<_>>();
            (inner.publish_seq, dark, entries)
        };
        windows_overlay::submit(seq, windows_entries, dark);
    }

    #[cfg(not(target_os = "windows"))]
    let (states, placement, current_mark, dark, seq) = {
        let mut inner = lock();
        let dark = is_dark();
        let mut states: Vec<(String, HighlightState)> = inner
            .overlays
            .iter()
            .map(|(label, display)| {
                let display = overlay_display(&inner, label, *display);
                (label.clone(), state_for(&inner, display))
            })
            .collect();
        let current_mark = SEPARATE_MARK.then(|| {
            let mut state = mark_state(&inner);
            state.label = MARK_LABEL.into();
            state
        });
        if let Some(state) = current_mark.as_ref() {
            states.push((MARK_LABEL.into(), state.clone()));
        }
        for (label, state) in &mut states {
            state.label = label.clone();
        }
        states.retain(|(label, state)| {
            !inner
                .sent
                .iter()
                .any(|(sent, before)| sent == label && before == state)
        });
        for (label, state) in &states {
            match inner.sent.iter_mut().find(|(sent, _)| sent == label) {
                Some((_, before)) => *before = state.clone(),
                None => inner.sent.push((label.clone(), state.clone())),
            }
        }
        let frame = mark_frame(&inner);
        let placement = (SEPARATE_MARK
            && inner.mark_frame.map(|(before, _)| before) != Some(frame))
        .then(|| {
            let glide = inner.settings.motion == Motion::Glide
                && !inner.moving
                && inner
                    .mark_frame
                    .is_some_and(|(before, serial)| before.is_some() && serial != inner.serial);
            inner.mark_frame = Some((frame, inner.serial));
            (frame, glide, inner.serial)
        });
        if placement.is_some() || !states.is_empty() {
            inner.publish_seq += 1;
        }
        (states, placement, current_mark, dark, inner.publish_seq)
    };
    #[cfg(target_os = "macos")]
    {
        let mark_changed = states.iter().any(|(label, _)| label == MARK_LABEL);
        if placement.is_some() || mark_changed {
            let (frame, glide) = match placement {
                Some((frame, glide, _)) => (frame, glide),
                None => (lock().mark_frame.and_then(|(frame, _)| frame), false),
            };
            let render = move || {
                let apply = {
                    let current = lock();
                    should_apply_mark(frame, seq, current.mark_frame, current.publish_seq)
                };
                if apply {
                    macos_overlay::place_and_render(frame, glide, current_mark.as_ref(), dark);
                }
            };
            if macos::on_main_thread() {
                render();
            } else {
                let _ = app.run_on_main_thread(render);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (placement, current_mark, seq);
        if !states.is_empty() {
            let draw = move || linux_overlay::render(states, dark);
            if gtk::is_initialized_main_thread() {
                draw();
            } else {
                let _ = app.run_on_main_thread(draw);
            }
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = (states, placement, current_mark, dark, seq);
    }
}

pub fn report<R: Runtime>(app: &AppHandle<R>, focused: Option<Focused>) {
    {
        let mut inner = lock();
        if !take(&mut inner, focused, crate::manager::highlight_context) {
            return;
        }
    }
    publish(app);
}

fn take(
    inner: &mut Inner,
    focused: Option<Focused>,
    context: impl Fn(u64) -> Option<Context>,
) -> bool {
    if inner.leader
        && focused
            .as_ref()
            .is_some_and(|f| f.pid == std::process::id())
    {
        return false;
    }
    let changed = inner.focused.as_ref().map(|f| f.window) != focused.as_ref().map(|f| f.window);
    if changed {
        inner.serial += 1;
    }
    let mut focused = focused;
    if !changed
        && let (Some(next), Some(before)) = (focused.as_mut(), inner.focused.as_ref())
        && inner.native_window == Some(next.window)
    {
        next.rect = before.rect;
    }
    match focused.as_ref() {
        Some(f) => match context(f.window) {
            Some(found) => inner.context = found,
            None if changed => {
                inner.context.desk_color = None;
                inner.context.hidden = false;
            }
            None => {}
        },
        None => {
            inner.context.desk_color = None;
            inner.context.hidden = false;
        }
    }
    inner.focused = focused;
    true
}

fn refresh_context(inner: &mut Inner, context: impl Fn(u64) -> Option<Context>) -> bool {
    let Some(window) = inner.focused.as_ref().map(|f| f.window) else {
        return false;
    };
    match context(window) {
        Some(found) if found != inner.context => {
            inner.context = found;
            true
        }
        _ => false,
    }
}

pub fn report_drag<R: Runtime>(app: &AppHandle<R>, dragging: bool) {
    {
        let mut inner = lock();
        if inner.moving == dragging {
            return;
        }
        inner.moving = dragging;
    }
    publish(app);
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn report_overview<R: Runtime>(app: &AppHandle<R>, open: bool) {
    {
        let mut inner = lock();
        if inner.overview == open {
            return;
        }
        inner.overview = open;
    }
    publish(app);
}

pub fn report_leader<R: Runtime>(app: &AppHandle<R>, open: bool) {
    {
        let mut inner = lock();
        if inner.leader == open || !inner.running {
            inner.leader = open;
            return;
        }
        inner.leader = open;
    }
    publish(app);
}

pub fn current_settings<R: Runtime>(_app: &AppHandle<R>) -> HighlightSettings {
    lock().settings.clone()
}

pub fn native_border<R: Runtime>(_app: &AppHandle<R>, focused: &Focused) -> Option<u32> {
    native_for(&lock(), focused)
}

fn native_for(inner: &Inner, focused: &Focused) -> Option<u32> {
    if inner.layout.hidden || inner.context.hidden {
        return None;
    }
    let quiet = signal(&inner.settings, inner.leader, inner.context.paused).is_none();
    if quiet && shows(&inner.settings, Some(focused)) {
        native_color(&inner.settings)
    } else {
        None
    }
}

pub fn report_native(native: bool) {
    lock().native = native;
}

fn native_color(settings: &HighlightSettings) -> Option<u32> {
    if !(settings.enabled
        && settings.mark == Mark::Frame
        && settings.width == 1
        && settings.opacity == 100
        && settings.blend == 0)
    {
        return None;
    }
    let hex = settings.color.strip_prefix('#')?;
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
    Some((b << 16) | (g << 8) | r)
}

/// The highlight's colour and opacity in each appearance: the Workspace
/// bar theme's focus colour, drawn at the theme's focus opacity, where the
/// theme gives one, else the highlight's own.
#[derive(Default)]
struct FocusColours {
    light: Option<String>,
    dark: Option<String>,
    strength: (u8, u8),
    own: (String, u8),
}

impl FocusColours {
    fn from_bar(bar: Option<Value>, settings: &HighlightSettings) -> Self {
        let theme = bar
            .and_then(|mut bar| bar.get_mut("theme").map(Value::take))
            .and_then(|value| {
                serde_json::from_value::<crate::bar::settings::ThemeColours>(value).ok()
            })
            .unwrap_or_default();
        Self {
            light: theme.accent(false).map(str::to_owned),
            dark: theme.accent(true).map(str::to_owned),
            strength: (theme.focus_strength(true), theme.focus_strength(false)),
            own: (settings.color.clone(), settings.opacity),
        }
    }

    fn for_appearance(&self, dark: bool) -> &str {
        let themed = if dark { &self.dark } else { &self.light };
        themed.as_deref().unwrap_or(&self.own.0)
    }

    fn opacity(&self, dark: bool) -> u8 {
        let themed = if dark { &self.dark } else { &self.light };
        let (_, own) = self.own;
        if themed.is_some() {
            let strength = if dark {
                self.strength.0
            } else {
                self.strength.1
            };
            // At most 100 × 100, so the share is at most 100.
            #[allow(clippy::cast_possible_truncation)]
            let share = ((u32::from(own) * u32::from(strength) + 50) / 100) as u8;
            share.max(MIN_OPACITY)
        } else {
            own
        }
    }

    fn paint(&self, settings: &mut HighlightSettings, dark: bool) {
        settings.color = self.for_appearance(dark).to_owned();
        settings.opacity = self.opacity(dark);
    }
}

fn apply<R: Runtime>(app: &AppHandle<R>) {
    let runtime = app.state::<crate::runtime::RuntimeState>();
    let mut settings = HighlightSettings::from_value(runtime.setting(SETTING));
    let colours = FocusColours::from_bar(runtime.setting("bar"), &settings);
    let watcher = platform::supported();
    // On GNOME Wayland Nimble's extension draws the highlight: no overlay
    // windows or layer surfaces there.
    let extension = extension_draws();
    let was = {
        let mut inner = lock();
        let enabled = runs(settings.enabled, watcher || extension, inner.frames);
        let was = inner.running;
        colours.paint(&mut settings, is_dark());
        inner.colours = colours;
        inner.settings = settings;
        inner.running = enabled;
        (was, enabled)
    };
    let (was, enabled) = was;
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        sync_windows(&handle, enabled && !extension);
        if enabled && extension {
            start_drawing(handle.clone(), true);
        } else if enabled && watcher {
            start_drawing(handle.clone(), false);
        } else if was && !enabled {
            stop_drawing(watcher);
            lock().focused = None;
        }
        publish(&handle);
    });
}

fn sync_windows<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    let monitors = if enabled {
        app.available_monitors().unwrap_or_default()
    } else {
        Vec::new()
    };
    let displays: Vec<(
        Display,
        tauri::PhysicalPosition<i32>,
        tauri::PhysicalSize<u32>,
        f64,
    )> = monitors
        .iter()
        .map(|monitor| {
            let (position, size) = (*monitor.position(), *monitor.size());
            let scale = monitor.scale_factor();
            let display =
                display_in_desktop_units((position.x, position.y, size.width, size.height), scale);
            (display, position, size, scale)
        })
        .collect();
    let overlays: Vec<(String, Display)> = displays
        .iter()
        .enumerate()
        .map(|(index, (display, _, _, _))| (format!("{LABEL_PREFIX}{index}"), *display))
        .collect();
    #[cfg(target_os = "linux")]
    {
        let entries: Vec<linux_overlay::MonitorSpec> = displays
            .iter()
            .enumerate()
            .map(
                |(index, (_, position, size, scale))| linux_overlay::MonitorSpec {
                    label: format!("{LABEL_PREFIX}{index}"),
                    index,
                    position: *position,
                    size: *size,
                    scale: *scale,
                },
            )
            .collect();
        linux_overlay::sync(app, &entries, is_dark());
    }
    #[cfg(target_os = "macos")]
    {
        macos_overlay::sync(enabled);
    }
    #[cfg(target_os = "windows")]
    if !enabled {
        let seq = {
            let mut inner = lock();
            inner.publish_seq += 1;
            inner.publish_seq
        };
        windows_overlay::submit(seq, Vec::new(), is_dark());
    }
    let mut inner = lock();
    inner.overlays = overlays;
    inner.sent.clear();
    #[cfg(any(not(target_os = "windows"), test))]
    {
        inner.mark_frame = None;
    }
}

fn display_in_desktop_units(physical: (i32, i32, u32, u32), scale: f64) -> Display {
    let (x, y, width, height) = physical;
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let area = Rect {
        x: f64::from(x),
        y: f64::from(y),
        width: f64::from(width),
        height: f64::from(height),
    };
    if cfg!(target_os = "macos") || wayland() {
        Display {
            area: Rect {
                x: area.x / scale,
                y: area.y / scale,
                width: area.width / scale,
                height: area.height / scale,
            },
            css: 1.0,
        }
    } else {
        Display {
            area,
            css: 1.0 / scale,
        }
    }
}

fn monitor_key<R: Runtime>(app: &AppHandle<R>) -> Vec<(i32, i32, u32, u32, u64)> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            (p.x, p.y, s.width, s.height, m.scale_factor().to_bits())
        })
        .collect()
}

#[cfg(target_os = "macos")]
pub(crate) fn wake_watcher() {
    macos::wake();
}

static CONTEXT_WAKE: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());

pub(crate) fn notify_context_changed() {
    let (count, wake) = &CONTEXT_WAKE;
    *count.lock().unwrap_or_else(|p| p.into_inner()) += 1;
    wake.notify_all();
}

const REFRESH: std::time::Duration = std::time::Duration::from_millis(400);

fn watch<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let mut monitors = monitor_key(&app);
        let mut seen = *CONTEXT_WAKE.0.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            let (count, wake) = &CONTEXT_WAKE;
            let mut current = count.lock().unwrap_or_else(|p| p.into_inner());
            if *current == seen {
                current = wake
                    .wait_timeout(current, REFRESH)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
            let context_woken = *current != seen;
            seen = *current;
            drop(current);
            if !lock().running {
                monitors.clear();
                continue;
            }
            if !context_woken {
                let now = monitor_key(&app);
                if now != monitors {
                    monitors = now;
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let running = lock().running;
                        sync_windows(&handle, running);
                        publish(&handle);
                    });
                }
            }
            if refresh_context(&mut lock(), crate::manager::highlight_context) {
                publish(&app);
            }
        }
    });
}

#[cfg(target_os = "macos")]
pub(crate) fn create_panel<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    window: &str,
) -> Option<WebviewWindow<R>> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let window = WebviewWindowBuilder::new(
        app,
        label,
        WebviewUrl::App(format!("index.html?window={window}&label={label}").into()),
    )
    .title(OVERLAY_TITLE)
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .resizable(false)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .skip_taskbar(true)
    .focused(false)
    .focusable(false)
    .visible(false)
    .build()
    .ok()?;
    let _ = window.set_ignore_cursor_events(true);
    crate::leader::panel::convert_click_through(&window);
    let _ = window.show();
    Some(window)
}

/// Whether the overlays run: the highlight is on and something reports
/// frames, either this system's own watcher or a compositor backend.
const fn runs(enabled: bool, watcher: bool, frames: bool) -> bool {
    enabled && (watcher || frames)
}

/// Draws the border and dim around a frame a compositor backend reports,
/// for Wayland desktops where Nimble can't watch windows itself. `None`
/// clears the highlight. The first call starts the click-through overlays.
pub fn report_frame<R: Runtime>(app: &AppHandle<R>, focused: Option<Focused>) {
    let start = {
        let mut inner = lock();
        let start = !inner.frames;
        inner.frames = true;
        start
    };
    if start {
        apply(app);
    }
    report(app, focused);
}

#[cfg(target_os = "linux")]
pub(crate) fn drawing() -> bool {
    let inner = lock();
    inner.frames && inner.running
}

pub fn start<R: Runtime>(app: &AppHandle<R>) {
    refresh_theme(app);
    apply(app);
    watch(app.clone());
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |_| {
        apply(&handle)
    });
}

pub fn stop() {
    stop_drawing(true);
}

fn compositor() -> Option<&'static str> {
    compositor_from(
        |name| std::env::var_os(name).is_some(),
        std::env::var("XDG_CURRENT_DESKTOP").ok(),
    )
}

fn compositor_from(set: impl Fn(&str) -> bool, desktop: Option<String>) -> Option<&'static str> {
    let desktop = desktop.unwrap_or_default().to_ascii_lowercase();
    if set("HYPRLAND_INSTANCE_SIGNATURE") || desktop.contains("hyprland") {
        Some("hyprland")
    } else if set("SWAYSOCK") || desktop.contains("sway") {
        Some("sway")
    } else if set("NIRI_SOCKET") || desktop.contains("niri") {
        Some("niri")
    } else {
        Some("other")
    }
}

fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland"))
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HighlightRequest {
    Support,
}

#[tauri::command]
pub fn highlight_request(request: HighlightRequest) -> Result<Value, String> {
    match request {
        HighlightRequest::Support => {
            let backend = if extension_draws() {
                "gnome"
            } else if crate::wayland::ready() {
                "compositor"
            } else if wayland() {
                "wayland"
            } else if !platform::supported() {
                "none"
            } else if cfg!(target_os = "macos") {
                "macos"
            } else if cfg!(target_os = "windows") {
                "windows"
            } else {
                "x11"
            };
            Ok(json!({
                "backend": backend,
                "compositor": if backend == "wayland" { compositor() } else { None },
                "composited": !solid(),
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(color: &str, opacity: u8) -> HighlightSettings {
        HighlightSettings {
            color: color.into(),
            opacity,
            ..HighlightSettings::default()
        }
    }

    fn painted(colours: &FocusColours, dark: bool) -> (String, u8) {
        let mut settings = own("", 0);
        colours.paint(&mut settings, dark);
        (settings.color, settings.opacity)
    }

    #[test]
    fn a_theme_overrides_focus_only_in_the_configured_appearance() {
        let colours = FocusColours::from_bar(
            Some(serde_json::json!({
                "theme": {"dark": {"accent": "#73e5cf"}, "light": {"accent": "invalid"}}
            })),
            &own("desk", 80),
        );
        assert_eq!(painted(&colours, true), ("#73e5cf".into(), 80));
        assert_eq!(painted(&colours, false), ("desk".into(), 80));
        assert_eq!(
            painted(&FocusColours::from_bar(None, &own("system", 70)), true),
            ("system".into(), 70)
        );
    }

    #[test]
    fn a_theme_s_focus_colour_draws_at_its_share_of_the_highlight_s_opacity() {
        let bar = |theme: serde_json::Value| Some(serde_json::json!({ "theme": theme }));
        let monolith = FocusColours::from_bar(
            bar(serde_json::json!({"palettes": {"focus": "monolith"}})),
            &own("accent", 100),
        );
        assert_eq!(
            painted(&monolith, true),
            ("#ecedef".into(), 90),
            "the Original palette gives Monolith's ink at 90%"
        );
        assert_eq!(painted(&monolith, false), ("#0e1014".into(), 90));
        let ember = FocusColours::from_bar(
            bar(serde_json::json!({"palettes": {"focus": "ember"}})),
            &own("accent", 80),
        );
        assert_eq!(painted(&ember, true), ("#f4a259".into(), 44), "80% × 55%");
        let chosen = FocusColours::from_bar(
            bar(serde_json::json!({
                "palettes": {"focus": "ember", "ember": "Copper"},
                "focusOpacity": {"ember": 40}
            })),
            &own("accent", 100),
        );
        let (colour, opacity) = painted(&chosen, true);
        assert_ne!(colour, "#f4a259", "a palette gives its own accent");
        assert_eq!(opacity, 40);
        let faint = FocusColours::from_bar(
            bar(serde_json::json!({"palettes": {"focus": "ember"}, "focusOpacity": {"ember": 0}})),
            &own("accent", 15),
        );
        assert_eq!(
            painted(&faint, true).1,
            MIN_OPACITY,
            "never fainter than the highlight's own least opacity"
        );
        let halo = FocusColours::from_bar(
            bar(serde_json::json!({"palettes": {"focus": "halo", "halo": "Frost"}})),
            &own("accent", 100),
        );
        assert_eq!(
            (painted(&halo, true), painted(&halo, false)),
            (("#8ab4ff".into(), 55), ("#3f6fd8".into(), 80)),
            "Halo's palettes draw the focus at their own strength in each appearance"
        );
        let mut settings = own("#ff0000", 100);
        settings.width = 1;
        settings.enabled = true;
        chosen.paint(&mut settings, true);
        assert_eq!(
            native_color(&settings),
            None,
            "a see-through highlight is never drawn as the system's solid border"
        );
    }

    fn state_for(inner: &Inner, display: Display) -> HighlightState {
        state_on(inner, display, true)
    }

    #[test]
    fn the_mark_can_hide_while_its_window_moves() {
        let mut inner = Inner {
            settings: on(),
            focused: Some(window(100.0)),
            moving: true,
            ..Inner::default()
        };
        assert!(marked(&inner));
        inner.settings.hide_while_moving = true;
        assert!(!marked(&inner));
        assert!(!state_for(&inner, screen(0.0, 1.0)).visible);
        assert_eq!(mark_frame(&inner), None);
        inner.moving = false;
        assert!(marked(&inner));
        let value = serde_json::to_value(HighlightSettings::default()).unwrap();
        assert_eq!(value["hideWhileMoving"], json!(false));
    }

    #[test]
    fn the_mark_waits_for_the_last_layout_change_and_a_fresh_frame() {
        let mut inner = Inner {
            settings: on(),
            focused: Some(window(100.0)),
            ..Inner::default()
        };
        inner.native_window = inner.focused.as_ref().map(|window| window.window);
        let context = |_| Some(Context::default());
        assert!(marked(&inner));
        assert!(inner.layout.begin());
        assert!(!inner.layout.begin());
        inner.layout.end();
        assert!(inner.layout.ready().is_none());
        assert!(!marked(&inner));
        inner.layout.end();
        let earlier = inner.layout.ready().unwrap();
        assert!(!inner.layout.begin());
        assert!(!take_after_layout(
            &mut inner,
            earlier,
            Some(window(150.0)),
            context
        ));
        inner.layout.end();
        assert!(!take_after_layout(
            &mut inner,
            earlier,
            Some(window(150.0)),
            context
        ));
        assert_eq!(mark_frame(&inner), None);

        let latest = inner.layout.ready().unwrap();
        let settled = window(200.0);
        inner.moving = true;
        assert!(take_after_layout(
            &mut inner,
            latest,
            Some(settled.clone()),
            context
        ));
        assert!(!inner.moving);
        assert_eq!(mark_frame(&inner), Some(around(settled.rect)));
        assert_eq!(inner.native_window, Some(settled.window));
    }

    #[test]
    fn only_the_last_layout_change_to_finish_settles_the_mark() {
        let mut layout = LayoutTransition::default();
        assert!(layout.begin());
        assert!(!layout.begin());
        assert!(!layout.end());
        assert!(layout.end());
        assert!(!layout.end());
    }

    #[test]
    fn parked_window_and_active_layout_change_suppress_overlay_and_native_border() {
        let focused = window(100.0);
        let mut inner = Inner {
            settings: HighlightSettings {
                enabled: true,
                width: 1,
                color: "#336699".into(),
                ..HighlightSettings::default()
            },
            ..Inner::default()
        };
        assert!(take(&mut inner, Some(focused.clone()), |_| {
            Some(Context {
                hidden: true,
                ..Context::default()
            })
        }));
        assert!(!marked(&inner));
        assert_eq!(mark_frame(&inner), None);
        assert_eq!(native_for(&inner, &focused), None);

        assert!(take(&mut inner, Some(focused.clone()), |_| {
            Some(Context::default())
        }));
        assert!(marked(&inner));
        assert!(native_for(&inner, &focused).is_some());

        inner.layout.begin();
        assert!(!marked(&inner));
        assert_eq!(native_for(&inner, &focused), None);
    }

    #[test]
    fn native_moves_during_a_layout_change_do_not_mutate_focus_or_start_a_drag() {
        let mut inner = Inner {
            settings: on(),
            focused: Some(window(100.0)),
            ..Inner::default()
        };
        inner.layout.begin();
        let parked = Rect {
            x: 1439.0,
            y: 899.0,
            width: 800.0,
            height: 600.0,
        };
        assert!(!apply_native_move(&mut inner, 7, parked));
        assert!(!inner.moving);
        assert_eq!(inner.focused.as_ref().unwrap().rect.x, 100.0);
    }

    #[test]
    fn stale_mark_shows_are_skipped_while_hides_apply_when_hidden() {
        let rect = Rect {
            x: 10.0,
            y: 20.0,
            width: 500.0,
            height: 400.0,
        };
        assert!(!should_apply_mark(Some(rect), 2, Some((None, 2)), 3));
        assert!(should_apply_mark(Some(rect), 3, Some((Some(rect), 2)), 3));
        assert!(should_apply_mark(None, 2, Some((None, 5)), 6));
        assert!(!should_apply_mark(None, 2, Some((Some(rect), 3)), 4));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_last_layout_change_to_finish_wakes_the_highlight_at_once() {
        let _wake = macos::WAKE.attach().expect("a run loop source");
        let was_running = {
            let mut inner = lock();
            let was = inner.running;
            inner.running = true;
            inner.layout.begin();
            inner.layout.begin();
            was
        };
        let first = LayoutChange {
            on_end: Some(Box::new(macos::wake)),
            local: false,
        };
        let last = LayoutChange {
            on_end: Some(Box::new(macos::wake)),
            local: false,
        };
        drop(first);
        assert!(lock().layout.ready().is_none());
        drop(last);
        let started = std::time::Instant::now();
        assert!(wake::run_until_woken(std::time::Duration::from_secs(5)));
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        let mut inner = lock();
        assert!(inner.layout.ready().is_some());
        inner.layout.hidden = false;
        inner.running = was_running;
    }

    #[test]
    fn the_window_server_s_frame_wins_over_a_late_accessibility_one() {
        let mut inner = Inner {
            settings: on(),
            ..Inner::default()
        };
        let none = |_| Some(Context::default());
        assert!(take(&mut inner, Some(window(100.0)), none));
        inner.native_window = Some(7);
        inner.focused.as_mut().unwrap().rect.x = 400.0;
        take(&mut inner, Some(window(120.0)), none);
        assert_eq!(inner.focused.as_ref().unwrap().rect.x, 400.0);
        let other = Focused {
            window: 8,
            ..window(50.0)
        };
        take(&mut inner, Some(other), none);
        assert_eq!(inner.focused.as_ref().unwrap().rect.x, 50.0);
        inner.native_window = None;
        take(
            &mut inner,
            Some(Focused {
                window: 8,
                ..window(60.0)
            }),
            none,
        );
        assert_eq!(inner.focused.as_ref().unwrap().rect.x, 60.0);
    }

    #[test]
    fn where_the_mark_has_its_own_window_the_display_overlays_stay_hidden() {
        let mut inner = Inner {
            settings: on(),
            focused: Some(window(100.0)),
            serial: 4,
            ..Inner::default()
        };
        let overlay = state_on(&inner, screen(0.0, 1.0), false);
        assert!(!overlay.visible && !overlay.mark && overlay.rect.is_none());
        let mark = mark_state(&inner);
        assert!(mark.visible && mark.mark);
        assert_eq!(mark.fill, Some(MARK_MARGIN));
        assert_eq!(mark.serial, 4);
        assert_eq!(
            mark_frame(&inner),
            Some(Rect {
                x: 100.0 - MARK_MARGIN,
                y: 40.0 - MARK_MARGIN,
                width: 800.0 + MARK_MARGIN * 2.0,
                height: 600.0 + MARK_MARGIN * 2.0,
            })
        );
        inner.overview = true;
        assert!(!mark_state(&inner).visible);
        assert_eq!(mark_frame(&inner), None);
    }

    fn window(x: f64) -> Focused {
        Focused {
            rect: Rect {
                x,
                y: 40.0,
                width: 800.0,
                height: 600.0,
            },
            app: "com.apple.Safari".into(),
            title: "Safari".into(),
            full_screen: false,
            pid: 1,
            window: 7,
        }
    }

    fn on() -> HighlightSettings {
        HighlightSettings {
            enabled: true,
            ..HighlightSettings::default()
        }
    }

    #[test]
    fn missing_keys_take_the_frame_preset_and_off() {
        let settings = HighlightSettings::from_value(Some(json!({})));
        assert_eq!(settings, HighlightSettings::default());
        assert!(!settings.enabled);
        assert_eq!(settings.mark, Mark::Frame);
        assert_eq!(settings.width, 2);
        assert_eq!(settings.roundness, Roundness::Pixels(16));
        assert!(settings.signals && settings.hide_in_full_screen);
        let value = serde_json::to_value(&settings).unwrap();
        assert_eq!(value["roundness"], json!(16));
        assert_eq!(
            HighlightSettings::from_value(Some(json!({"roundness": "auto"}))).roundness,
            Roundness::Auto(Auto::Auto)
        );
        assert_eq!(value["hideInFullScreen"], json!(true));
    }

    #[test]
    fn every_key_reads_and_comes_into_range() {
        let settings = HighlightSettings::from_value(Some(json!({
            "enabled": true, "mark": "aura", "color": "#AABBCC", "blend": 250,
            "width": 30, "opacity": 2, "roundness": 90, "placement": "inside",
            "dimOthers": 99, "motion": "glide", "signals": false,
            "hideInFullScreen": false, "ignore": ["com.apple.Finder"]
        })));
        assert_eq!(settings.mark, Mark::Aura);
        assert_eq!(settings.color, "#aabbcc");
        assert_eq!(settings.blend, 100);
        assert_eq!(settings.width, MAX_WIDTH);
        assert_eq!(settings.opacity, MIN_OPACITY);
        assert_eq!(settings.roundness, Roundness::Pixels(MAX_ROUNDNESS));
        assert_eq!(settings.placement, Placement::Inside);
        assert_eq!(settings.motion, Motion::Glide);
        assert!(!settings.signals && !settings.hide_in_full_screen);
        assert!(settings.ignores("com.apple.finder"));
        for removed in ["corners", "tag", "none"] {
            let legacy =
                HighlightSettings::from_value(Some(json!({"enabled": true, "mark": removed})));
            assert!(legacy.enabled);
            assert_eq!(legacy.mark, Mark::Frame);
        }
        let legacy_motion =
            HighlightSettings::from_value(Some(json!({"enabled": true, "motion": "flash"})));
        assert!(legacy_motion.enabled);
        assert_eq!(legacy_motion.motion, Motion::Jump);
        let bad = HighlightSettings::from_value(Some(json!({"color": "red", "enabled": true})));
        assert_eq!(bad.color, "accent");
        assert_eq!(
            HighlightSettings::from_value(Some(json!({"mark": "neon"}))),
            HighlightSettings::default()
        );
    }

    #[test]
    fn the_mark_hides_in_full_screen_for_ignored_apps_and_nimble() {
        let settings = on();
        assert!(shows(&settings, Some(&window(0.0))));
        assert!(!shows(&settings, None));
        assert!(!shows(&HighlightSettings::default(), Some(&window(0.0))));
        let full = Focused {
            full_screen: true,
            ..window(0.0)
        };
        assert!(!shows(&settings, Some(&full)));
        let kept = HighlightSettings {
            hide_in_full_screen: false,
            ..on()
        };
        assert!(shows(&kept, Some(&full)));
        let ignoring = HighlightSettings {
            ignore: vec!["COM.APPLE.SAFARI".into()],
            ..on()
        };
        assert!(!shows(&ignoring, Some(&window(0.0))));
        let own = Focused {
            pid: std::process::id(),
            title: "Nimble".into(),
            ..window(0.0)
        };
        assert!(shows(&settings, Some(&own)));
        for title in ["Nimble leader", "Nimble focus"] {
            let helper = Focused {
                title: title.into(),
                ..own.clone()
            };
            assert!(!shows(&settings, Some(&helper)), "{title}");
        }
        let other = Focused {
            title: "Nimble leader".into(),
            ..window(0.0)
        };
        assert!(shows(&settings, Some(&other)));
    }

    #[test]
    fn a_leader_menu_wins_over_a_pause_and_signals_can_be_off() {
        let settings = on();
        assert_eq!(signal(&settings, true, true), Some("leader"));
        assert_eq!(signal(&settings, false, true), Some("paused"));
        assert_eq!(signal(&settings, false, false), None);
        let quiet = HighlightSettings {
            signals: false,
            ..on()
        };
        assert_eq!(signal(&quiet, true, true), None);
    }

    #[test]
    fn an_overlay_the_window_manager_moved_draws_the_ring_where_it_landed() {
        let mut inner = Inner {
            settings: on(),
            focused: Some(window(100.0)),
            ..Inner::default()
        };
        let display = screen(0.0, 1.0);
        let label = format!("{LABEL_PREFIX}0");
        landed(&mut inner, &label, (0.0, 46.0));
        let state = state_for(&inner, overlay_display(&inner, &label, display));
        assert_eq!(state.rect.unwrap().y, 40.0 - 46.0);
        assert_eq!(state.rect.unwrap().x, 100.0);
        let other = format!("{LABEL_PREFIX}1");
        let state = state_for(&inner, overlay_display(&inner, &other, display));
        assert_eq!(state.rect.unwrap().y, 40.0);
    }

    #[test]
    fn each_overlay_gets_the_window_in_its_own_space() {
        let inner = Inner {
            settings: on(),
            focused: Some(window(1940.0)),
            serial: 3,
            ..Inner::default()
        };
        let display = screen(1920.0, 1.0);
        let state = state_for(&inner, display);
        assert!(state.visible);
        assert_eq!(state.rect.unwrap().x, 20.0);
        assert_eq!(state.rect.unwrap().y, 40.0);
        assert_eq!(state.serial, 3);
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["deskColor"], Value::Null);
        assert_eq!(json["signal"], Value::Null);
        let moving = state_for(
            &Inner {
                moving: true,
                ..Inner {
                    settings: on(),
                    focused: Some(window(1990.0)),
                    ..Inner::default()
                }
            },
            display,
        );
        assert!(moving.visible && moving.moving);
        assert_eq!(moving.rect.unwrap().x, 70.0);
        let hidden = state_for(
            &Inner {
                overview: true,
                ..inner
            },
            display,
        );
        assert!(!hidden.visible && hidden.rect.is_none());
    }

    #[test]
    fn presets_belong_to_focus_and_never_spoil_the_settings() {
        let settings = HighlightSettings::from_value(Some(json!({
            "enabled": true,
            "width": 3,
            "presets": [{"name": "Mine", "mark": "neon"}, "broken"],
            "custom": {"mark": "aura"}
        })));
        assert!(settings.enabled);
        assert_eq!(settings.width, 3);
        assert_eq!(settings.presets.len(), 2);
        let inner = Inner {
            settings,
            focused: Some(window(0.0)),
            ..Inner::default()
        };
        let state = state_for(&inner, screen(0.0, 1.0));
        assert!(state.settings.presets.is_empty() && state.settings.custom.is_none());
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["settings"]["width"], json!(3));
        assert_eq!(json["moving"], json!(false));
    }

    fn screen(x: f64, css: f64) -> Display {
        Display {
            area: Rect {
                x,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
            },
            css,
        }
    }

    #[test]
    fn other_displays_stay_hidden_when_focus_is_elsewhere() {
        let plain = Inner {
            settings: on(),
            focused: Some(window(2600.0)),
            ..Inner::default()
        };
        assert!(!state_for(&plain, screen(0.0, 1.0)).visible);
    }

    #[test]
    fn mixed_scales_share_one_space_and_convert_per_display() {
        let inner = Inner {
            settings: on(),
            focused: Some(window(2000.0)),
            ..Inner::default()
        };
        assert!(state_for(&inner, screen(0.0, 1.0)).rect.is_none());
        let second = state_for(&inner, screen(1920.0, 1.0 / 1.5));
        let rect = second.rect.unwrap();
        assert!((rect.x - 80.0 / 1.5).abs() < 1e-9);
        assert!((rect.width - 800.0 / 1.5).abs() < 1e-9);
        let display = display_in_desktop_units((1920, 0, 2880, 1620), 1.5);
        if cfg!(target_os = "macos") {
            assert_eq!(display.area.x, 1280.0);
            assert_eq!(display.css, 1.0);
        } else {
            assert_eq!(display.area.x, 1920.0);
            assert!((display.css - 1.0 / 1.5).abs() < 1e-9);
        }
    }

    #[test]
    fn an_open_leader_menu_keeps_the_mark_on_the_window_it_opened_over() {
        let mut inner = Inner {
            settings: on(),
            ..Inner::default()
        };
        let none = |_| Some(Context::default());
        assert!(take(&mut inner, Some(window(0.0)), none));
        inner.leader = true;
        let own = Focused {
            pid: std::process::id(),
            title: "Nimble leader".into(),
            window: 99,
            ..window(0.0)
        };
        assert!(!take(&mut inner, Some(own.clone()), none));
        assert_eq!(inner.focused.as_ref().unwrap().window, 7);
        let state = state_for(&inner, screen(0.0, 1.0));
        assert!(state.visible);
        assert_eq!(state.signal, Some("leader"));
        inner.leader = false;
        assert!(take(&mut inner, Some(own), none));
        assert!(!state_for(&inner, screen(0.0, 1.0)).visible);
    }

    #[test]
    fn a_busy_manager_keeps_the_answer_for_the_same_window_and_is_asked_again() {
        let mut inner = Inner {
            settings: on(),
            ..Inner::default()
        };
        let desk = |_| {
            Some(Context {
                paused: false,
                desk_color: Some("var(--c2)".into()),
                hidden: false,
            })
        };
        let busy = |_| None;
        take(&mut inner, Some(window(0.0)), desk);
        assert_eq!(inner.context.desk_color.as_deref(), Some("var(--c2)"));
        take(&mut inner, Some(window(10.0)), busy);
        assert_eq!(inner.context.desk_color.as_deref(), Some("var(--c2)"));
        let other = Focused {
            window: 8,
            ..window(0.0)
        };
        take(&mut inner, Some(other), busy);
        assert_eq!(inner.context.desk_color, None);
        assert!(refresh_context(&mut inner, desk));
        assert_eq!(inner.context.desk_color.as_deref(), Some("var(--c2)"));
        assert!(!refresh_context(&mut inner, desk));
        let paused = |_| {
            Some(Context {
                paused: true,
                desk_color: Some("var(--c2)".into()),
                hidden: false,
            })
        };
        assert!(refresh_context(&mut inner, paused));
        assert_eq!(state_for(&inner, screen(0.0, 1.0)).signal, Some("paused"));
    }

    #[test]
    fn the_native_border_follows_the_marking_rules_and_yields_to_signals() {
        let thin = HighlightSettings {
            width: 1,
            color: "#112233".into(),
            ignore: vec!["Code.exe".into()],
            ..on()
        };
        let mut inner = Inner {
            settings: thin,
            ..Inner::default()
        };
        assert_eq!(native_for(&inner, &window(0.0)), Some(0x0033_2211));
        let code = Focused {
            app: "Code.exe".into(),
            ..window(0.0)
        };
        assert_eq!(native_for(&inner, &code), None);
        let full = Focused {
            full_screen: true,
            ..window(0.0)
        };
        assert_eq!(native_for(&inner, &full), None);
        let own = Focused {
            pid: std::process::id(),
            title: "Nimble leader".into(),
            ..window(0.0)
        };
        assert_eq!(native_for(&inner, &own), None);
        inner.moving = true;
        assert_eq!(native_for(&inner, &window(0.0)), Some(0x0033_2211));
        inner.moving = false;
        inner.context.paused = true;
        assert_eq!(native_for(&inner, &window(0.0)), None);
        inner.native = true;
        inner.focused = Some(window(0.0));
        assert!(state_for(&inner, screen(0.0, 1.0)).visible);
        inner.context.paused = false;
        assert!(!state_for(&inner, screen(0.0, 1.0)).visible);
    }

    #[test]
    fn only_a_thin_solid_custom_frame_uses_the_native_border() {
        let thin = HighlightSettings {
            width: 1,
            color: "#112233".into(),
            ..on()
        };
        assert_eq!(native_color(&thin), Some(0x0033_2211));
        for other in [
            HighlightSettings {
                width: 2,
                ..thin.clone()
            },
            HighlightSettings {
                opacity: 90,
                ..thin.clone()
            },
            HighlightSettings {
                blend: 10,
                ..thin.clone()
            },
            HighlightSettings {
                mark: Mark::Aura,
                ..thin.clone()
            },
            HighlightSettings {
                color: "accent".into(),
                ..thin.clone()
            },
            HighlightSettings {
                enabled: false,
                ..thin.clone()
            },
        ] {
            assert_eq!(native_color(&other), None);
        }
    }

    #[test]
    fn overlays_run_for_a_compositor_backend_when_the_system_has_no_watcher() {
        assert!(runs(true, true, false));
        assert!(runs(true, false, true));
        assert!(!runs(true, false, false));
        assert!(!runs(false, true, true));
    }

    #[test]
    fn the_wayland_compositor_is_named_from_its_environment() {
        let none = |_: &str| false;
        assert_eq!(compositor_from(|n| n == "SWAYSOCK", None), Some("sway"));
        assert_eq!(
            compositor_from(|n| n == "HYPRLAND_INSTANCE_SIGNATURE", None),
            Some("hyprland")
        );
        assert_eq!(compositor_from(none, Some("niri".into())), Some("niri"));
        assert_eq!(compositor_from(none, Some("GNOME".into())), Some("other"));
    }
}
