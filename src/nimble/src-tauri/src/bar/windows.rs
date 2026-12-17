//! The Windows bar backend: each bar is a borderless, non-activating tool
//! window registered with the shell as a top app bar, so Explorer keeps its
//! space clear of other windows and reports it out of the work area.
//!
//! A watcher thread follows display, scale, work area (taskbar auto-hide),
//! sleep and fullscreen changes by measuring the monitors once a second and
//! reconciling only when the measurement changes. Geometry rules live in
//! `super::appbar` and `super::screens`, which every system tests.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock, RwLock, TryLockError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DISPLAY_DEVICEW, DeleteObject, EnumDisplayDevicesW,
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONULL, MONITORINFO,
    MONITORINFOEXW, MonitorFromWindow, RGN_OR, SetWindowRgn,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EDD_GET_DEVICE_INTERFACE_NAME, EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    HWND_TOPMOST, IsIconic, IsWindowVisible, MONITORINFOF_PRIMARY, SW_HIDE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WM_APP, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::PCWSTR;

use super::appbar::{self, AppWindow, Edge, Place, ScreenRect};
use super::bench::BenchProgress;
use super::island::{Drawn, Fit, fitted_island_frame, fresh_fit};
use super::layout::{self, Frame, Layout, Reservation};
use super::notice::LayoutNotice;
use super::panels::{OpenPanel, PanelId};
use super::placement::{self, Room};
use super::registry::{PanelState, State, commit_detail, label_for, reservations};
use super::screens::{self, Screen};
use super::settings::{self, BarSettings};
use super::window::{BarWindows, DisplayArea, Level};
use super::wing::Presentation;
use super::{Snapshot, Workspaces, device, front_app, system};

const STATE_CHANGED: &str = "bar://state-changed";
const LAYOUT_CHANGED: &str = "bar://layout-changed";
/// The message the shell would send app bar notices with. Nimble polls
/// instead of subclassing the webview, so it only names the bar to Explorer.
const APPBAR_CALLBACK: u32 = WM_APP + 0x235;
const RELEASE_WAIT: Duration = Duration::from_millis(500);
const WATCH_EVERY: Duration = Duration::from_secs(1);
/// How many times a second a clicked panel checks whether the keyboard
/// moved to another app.
const WATCH_STEPS: u32 = 10;

static APP: OnceLock<AppHandle> = OnceLock::new();
static RESERVATIONS: RwLock<BTreeMap<String, Reservation>> = RwLock::new(BTreeMap::new());
static DESKTOP: Mutex<Desktop> = Mutex::new(Desktop::new());
static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();
static REQUESTS: OnceLock<Sender<Request>> = OnceLock::new();

enum Request {
    Apply,
    Reconcile,
    ClosePanels(Vec<String>),
}

fn request(request: Request) {
    if let Some(requests) = REQUESTS.get() {
        let _ = requests.send(request);
    }
}

fn answer(app: &AppHandle, request: Request) {
    match request {
        Request::Apply => apply(app),
        Request::Reconcile => reconcile(app),
        Request::ClosePanels(labels) => {
            for label in labels {
                let _ = close_detail_command(app, &label);
            }
        }
    }
}

/// One monitor as Win32 reports it, in physical screen pixels.
#[derive(Clone, Debug, PartialEq)]
struct Monitor {
    id: String,
    name: String,
    bounds: ScreenRect,
    work: ScreenRect,
    scale: f64,
    primary: bool,
    full_screen: bool,
    built_in: bool,
}

struct Bar {
    window: WebviewWindow,
    handle: isize,
    /// The monitor this bar sits on, which converts its frames to pixels.
    monitor: ScreenRect,
    scale: f64,
    /// The strip the shell granted, while the bar is registered.
    strip: Option<ScreenRect>,
    shown: bool,
    /// The bar's resting frame and its display's visible frame, which an
    /// open panel grows from.
    closed_frame: Option<Frame>,
    visible_frame: Option<Frame>,
    /// The app window to hand the keyboard back to when a clicked panel
    /// closes: the last app in front before the click.
    return_to: Option<isize>,
    /// A clicked panel is open, so the bar never hands the keyboard away
    /// on its own until the panel closes.
    clicked: bool,
    /// A clicked panel is open but Windows refused it the keyboard, so the
    /// watch closes it on a click outside the bar or on Escape instead.
    unfocused: bool,
    /// Whether the watch has cleared key presses older than the panel, so
    /// the click that opened it never counts as a click away.
    armed: std::cell::Cell<bool>,
    layout: Layout,
    /// The edge the strip sits on, while the bar holds one.
    edge: Option<Edge>,
    /// The bar has grown for Bench progress or a layout notice.
    bench_expanded: bool,
    notice_expanded: bool,
    notice_card: std::cell::Cell<Option<appbar::NoticeCard>>,
    /// The frame last applied, and where the page put an open panel's card.
    applied: std::cell::Cell<Option<Frame>>,
    card_start: std::cell::Cell<Option<f64>>,
    /// Where the page drew the Workspace tab, `(left, width, height)` in
    /// points, so the rest of the tab's window lets clicks through.
    tab: std::cell::Cell<Option<(f64, f64, f64)>>,
    /// The parts of the bar the page drew, spans along it in points
    /// (`(top, bottom)` on a rail), so the row beside a pill or between islands lets clicks
    /// through. Empty when the whole row takes clicks.
    parts: std::cell::RefCell<Vec<(f64, f64)>>,
    /// The parts of the window that take clicks, relative to the window;
    /// empty when the whole window does.
    hits: std::cell::RefCell<Vec<ScreenRect>>,
    island: std::cell::Cell<bool>,
    drawn: std::cell::RefCell<Option<Drawn>>,
}

impl Bar {
    fn hwnd(&self) -> HWND {
        HWND(self.handle as *mut core::ffi::c_void)
    }

    fn place(&self) -> Option<Place> {
        Some(Place {
            monitor: self.monitor,
            scale: self.scale,
            layout: self.layout,
            closed: self.closed_frame?,
            visible: self.visible_frame?,
        })
    }
}

struct Desktop {
    enabled: bool,
    settings: Option<BarSettings>,
    ai_configured: bool,
    measured: Vec<Monitor>,
    bars: BTreeMap<String, Bar>,
    /// When a bar or overlay came to the front without a clicked panel.
    in_front: Option<Instant>,
}

impl Desktop {
    const fn new() -> Self {
        Self {
            enabled: false,
            settings: None,
            ai_configured: false,
            measured: Vec::new(),
            bars: BTreeMap::new(),
            in_front: None,
        }
    }
}

fn desktop() -> std::sync::MutexGuard<'static, Desktop> {
    DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner())
}

pub(super) fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let _ = MAIN_THREAD.set(std::thread::current().id());
    let (sender, requests) = mpsc::channel();
    let _ = REQUESTS.set(sender);
    // The app in front before any bar exists gets the keyboard back if a
    // bar ever takes it without a panel open.
    let front = unsafe { GetForegroundWindow() };
    if !is_own_overlay(front) {
        LAST_APP.store(front.0 as isize, std::sync::atomic::Ordering::Relaxed);
    }
    system::start(app);
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::bar::bar_presets::touches_bar(payload["file"].as_str()) {
            if MAIN_THREAD.get() == Some(&std::thread::current().id()) {
                request(Request::Apply);
            } else {
                apply(&handle);
            }
        }
    });
    let handle = app.clone();
    let _ = std::thread::Builder::new()
        .name("nimble-bar".into())
        .spawn(move || {
            apply(&handle);
            let mut front = 0;
            loop {
                for _ in 0..WATCH_STEPS {
                    match requests.recv_timeout(WATCH_EVERY / WATCH_STEPS) {
                        Ok(request) => answer(&handle, request),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    close_on_click_away(&handle);
                    update_front_app(&handle);
                    let now = unsafe { GetForegroundWindow() }.0 as isize;
                    if std::mem::replace(&mut front, now) != now {
                        break;
                    }
                }
                let measured = monitors();
                let changed = {
                    let mut desktop = desktop();
                    if desktop.enabled && desktop.measured != measured {
                        desktop.measured = measured;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    reconcile(&handle);
                }
            }
        });
}

/// Shows the app that owns the foreground window. Nimble's own windows,
/// the bar included, keep the app that was in front before them, or show
/// Nimble when no other app has been in front.
fn update_front_app(app: &AppHandle) {
    let current = front_app::current_front_app();
    let state = app.state::<State>();
    let snapshots = {
        let mut registry = state.registry.lock().unwrap();
        if registry.panels.is_empty() {
            return;
        }
        let next = front_app::shown_after(
            &registry.front_app,
            current,
            i32::try_from(std::process::id()).unwrap_or(i32::MAX),
            front_app::is_running,
        );
        if next == registry.front_app {
            return;
        }
        registry.set_front_app(next)
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

/// Hands every strip back to the shell, so a closing Nimble leaves no
/// reserved space behind.
pub(crate) fn release_all() {
    let mut held = None;
    crate::backoff::wait_until(
        || {
            held = match DESKTOP.try_lock() {
                Ok(desktop) => Some(desktop),
                Err(TryLockError::Poisoned(poison)) => Some(poison.into_inner()),
                Err(TryLockError::WouldBlock) => None,
            };
            held.is_some()
        },
        RELEASE_WAIT,
        crate::backoff::FIRST_STEP,
    );
    if let Some(mut desktop) = held {
        for bar in desktop.bars.values_mut() {
            unregister(bar);
        }
    }
}

fn apply(app: &AppHandle) {
    let saved = settings::load(app);
    // AI usage arrives with its own sub-issue; until then it stays off here.
    let ai_configured = false;
    {
        let mut desktop = desktop();
        if desktop.enabled == saved.enabled
            && desktop.settings.as_ref() == Some(&saved)
            && desktop.ai_configured == ai_configured
        {
            return;
        }
        desktop.enabled = saved.enabled;
        desktop.settings = Some(saved);
        desktop.ai_configured = ai_configured;
        desktop.measured = monitors();
    }
    reconcile(app);
}

fn reconcile(app: &AppHandle) {
    let mut desktop = desktop();
    let enabled = desktop.enabled;
    let saved = desktop.settings.clone().unwrap_or_default();
    let ai_configured = desktop.ai_configured;
    let measured = desktop.measured.clone();
    let mut previous = std::mem::take(&mut desktop.bars);
    let mut next = BTreeMap::new();
    let mut system_readings = Vec::new();
    let mut device_readings = Vec::new();
    if enabled {
        let own = previous.values().filter_map(|bar| bar.strip).collect();
        let mut backend = Win32 {
            app,
            measured: &measured,
            own,
        };
        let screens = screens::bars(&mut backend, &saved, ai_configured, |_, _, _| None);
        // Bound first: a lock taken in the loop's own expression would be
        // held through the loop, which locks the registry again.
        let screens = {
            let state = app.state::<State>();
            let registry = state.registry.lock().unwrap();
            screens::without_empty_tabs(screens, &registry.workspaces)
        };
        for Screen {
            display,
            frame,
            visible,
            reservation,
            full_screen,
            ..
        } in screens
        {
            let label = label_for(&display);
            let layout = Layout::from_name(display.layout).unwrap_or(Layout::Full);
            let Some(monitor) = measured.iter().find(|monitor| monitor.id == display.id) else {
                note_error(format!("No monitor matches display {}.", display.id));
                continue;
            };
            let shown = !full_screen;
            let room = Room::of(&display);
            let (panel_state, previous_state, open, rows) = {
                let state = app.state::<State>();
                let mut registry = state.registry.lock().unwrap();
                // The bar window spans the strip and the page centres the
                // wing in it, so the wing is ready to draw at once.
                let wing = (layout == Layout::CentreWing).then(|| {
                    registry
                        .panels
                        .get(&label)
                        .and_then(|panel| panel.wing)
                        .unwrap_or(Presentation {
                            id: 1,
                            appeared: true,
                        })
                });
                let panel_state = PanelState {
                    display,
                    shown,
                    reservation,
                    wing,
                };
                let previous_state = registry.panels.insert(label.clone(), panel_state.clone());
                (
                    panel_state,
                    previous_state,
                    registry.details.get(&label).cloned(),
                    workspace_rows(&registry),
                )
            };
            let Some(mut bar) = previous.remove(&label).or_else(|| backend.create(&label)) else {
                app.state::<State>()
                    .registry
                    .lock()
                    .unwrap()
                    .panels
                    .remove(&label);
                continue;
            };
            let place = Place {
                monitor: monitor.bounds,
                scale: monitor.scale,
                layout,
                closed: frame,
                visible,
            };
            let open = open.filter(|_| place.keeps_panel(bar.place(), shown));
            if open.is_none() {
                close_open_panel(app, &label, &mut bar, false);
            }
            bar.monitor = place.monitor;
            bar.scale = place.scale;
            bar.layout = layout;
            bar.closed_frame = Some(frame);
            bar.visible_frame = Some(visible);
            if let Some(open) = open {
                backend.hold_strip(&mut bar, frame);
                keep_panel(app, &label, &bar, (place, room), (open, rows), &measured);
            } else if shown {
                backend.place(&mut bar, frame);
            } else {
                backend.hide(&mut bar, false);
            }
            emit_snapshot(app, &label);
            if previous_state.is_none() {
                system_readings.push(label.clone());
            }
            panel_state.notify_after_reconcile(
                previous_state.as_ref(),
                false,
                false,
                false,
                || {},
                || system_readings.push(label.clone()),
            );
            panel_state.catch_up_device(previous_state.as_ref(), false, || {
                device_readings.push(label.clone());
            });
            next.insert(label, bar);
        }
    }
    for (label, mut bar) in previous {
        let closed = forget_bar(app, &label);
        end_panel(app, &mut bar, closed, false);
        let mut backend = Win32 {
            app,
            measured: &measured,
            own: Vec::new(),
        };
        backend.destroy(&bar);
    }
    desktop.bars = next;
    drop(desktop);
    update_reservations(app);
    for label in system_readings {
        send_system_reading(app, &label);
    }
    for label in device_readings {
        device::send_current(app, &label);
    }
}

fn keep_panel(
    app: &AppHandle,
    label: &str,
    bar: &Bar,
    (place, room): (Place, Room),
    (open, rows): (OpenPanel, usize),
    measured: &[Monitor],
) {
    if bar.island.get() == room.island
        && let Some(frame) = bar.applied.get()
    {
        resize(bar, frame, measured, Some(&open));
        return;
    }
    let (frame, detail) = place.refit(room, &open, rows);
    bar.island.set(room.island);
    bar.card_start.set(None);
    bar.drawn.replace(None);
    resize(bar, frame, measured, Some(&detail));
    commit_detail(&app.state::<State>().registry, label, detail, |_| {});
}

fn send_system_reading(app: &AppHandle, label: &str) {
    if super::registry::has_system_detail(app, label) {
        system::catch_up_panel(app, label);
    } else {
        system::send_current(app, label);
    }
}

fn emit_snapshot(app: &AppHandle, label: &str) {
    let state = app.state::<State>();
    let snapshot = {
        let mut registry = state.registry.lock().unwrap();
        registry.revision += 1;
        registry
            .panels
            .get(label)
            .map(|panel| registry.snapshot(label, &panel.display))
    };
    if let Some(snapshot) = snapshot {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

fn update_reservations(app: &AppHandle) {
    let state = app.state::<State>();
    let ((reserved, visible), ai_widget_visible) = {
        let registry = state.registry.lock().unwrap();
        (
            reservations(&registry.panels),
            registry.has_visible_ai_widget(),
        )
    };
    {
        let mut current = RESERVATIONS.write().unwrap();
        if *current != reserved {
            *current = reserved;
            crate::manager::window_settled();
        }
    }
    if super::registry::follow_visibility(app, visible, ai_widget_visible) {
        crate::manager::bar_changed();
    }
}

pub(super) fn reservation(id: &str) -> Option<Reservation> {
    RESERVATIONS.read().unwrap().get(id).copied()
}

pub(super) fn snapshot(app: &AppHandle, label: &str) -> Option<Snapshot> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panel = registry.panels.get(label)?;
    Some(registry.snapshot(label, &panel.display))
}

pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    let measured = monitors();
    screens::bars(
        &mut Win32 {
            app,
            measured: &measured,
            own: desktop()
                .bars
                .values()
                .filter_map(|bar| bar.strip)
                .collect(),
        },
        &BarSettings::default(),
        false,
        |_, _, _| None,
    )
    .into_iter()
    .filter(|screen| super::registry::display_label_is_bar(&label_for(&screen.display)))
    .map(|screen| (screen.display.id, screen.name, false))
    .collect()
}

pub(super) fn desk(app: &AppHandle) -> Option<super::registry::Desk> {
    let measured = monitors();
    let mut backend = Win32 {
        app,
        measured: &measured,
        own: desktop()
            .bars
            .values()
            .filter_map(|bar| bar.strip)
            .collect(),
    };
    let (areas, desktop_top) = super::window::BarWindows::displays(&mut backend);
    Some(super::registry::Desk {
        areas,
        desktop_top,
        top_only: false,
    })
}

pub(super) fn close(app: &AppHandle, label: &str) {
    let bar = {
        let mut desktop = desktop();
        let mut bar = desktop.bars.remove(label);
        let closed = forget_bar(app, label);
        if let Some(bar) = &mut bar {
            end_panel(app, bar, closed, false);
        }
        bar
    };
    if let Some(bar) = bar {
        let measured = Vec::new();
        Win32 {
            app,
            measured: &measured,
            own: Vec::new(),
        }
        .destroy(&bar);
    }
    update_reservations(app);
}

pub(crate) fn publish(app: &AppHandle, workspaces: Workspaces) {
    if !workspaces.managing {
        let open = open_sessions(app, PanelId::Overview);
        if !open.is_empty() {
            request(Request::ClosePanels(
                open.into_iter().map(|(label, _)| label).collect(),
            ));
        }
    }
    let state = app.state::<State>();
    let Some((tabs_changed, snapshots)) = state.registry.lock().unwrap().set_workspaces(workspaces)
    else {
        return;
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
    if tabs_changed {
        request(Request::Reconcile);
    }
}

/// The bars with panel `id` open, and each panel's session.
pub(crate) fn open_sessions(app: &AppHandle, id: PanelId) -> Vec<(String, u64)> {
    let Some(state) = app.try_state::<State>() else {
        return Vec::new();
    };
    state.registry.lock().unwrap().details.sessions(id)
}

/// Sends the Overview's Workspace cards to each open Overview panel.
pub(crate) fn publish_overview(
    app: &AppHandle,
    sessions: Vec<(String, u64)>,
    overview: super::overview::Overview,
) {
    for (label, session) in sessions {
        let changed = app
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .details
            .update(&label, session, &overview);
        if changed {
            emit_snapshot(app, &label);
        }
    }
}

pub(crate) fn showing_bench_progress(app: &AppHandle) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .showing_bench_progress()
}

pub(crate) fn publish_bench(app: &AppHandle, progress: BenchProgress) {
    let snapshots = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .set_bench(progress);
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

/// What the desktop tests check: each bar, whether it shows, whether the
/// shell keeps its strip out of the work area, and whether any monitor has
/// top space reserved that neither a top taskbar nor a running bar explains.
#[cfg(feature = "desktop-tests")]
pub(super) fn probe_panels(app: &AppHandle) -> serde_json::Value {
    let measured = monitors();
    type Probed = (
        String,
        Option<ScreenRect>,
        Option<ScreenRect>,
        Vec<ScreenRect>,
        i64,
    );
    // Lock the desktop before the registry and never the other way round:
    // reconcile and the click-away watch hold the desktop while they update
    // the registry, so taking them in the opposite order can deadlock.
    let desktop = desktop();
    let enabled = desktop.enabled;
    let clicked: Vec<String> = desktop
        .bars
        .iter()
        .filter(|(_, bar)| bar.clicked)
        .map(|(label, _)| label.clone())
        .collect();
    let strips: Vec<Probed> = desktop
        .bars
        .iter()
        .map(|(label, bar)| {
            let mut rect = RECT::default();
            let window = unsafe { GetWindowRect(bar.hwnd(), &raw mut rect) }
                .ok()
                .map(|()| from_rect(rect));
            let style = unsafe { GetWindowLongPtrW(bar.hwnd(), GWL_STYLE) as i64 };
            (
                label.clone(),
                bar.strip,
                window,
                bar.hits.borrow().clone(),
                style,
            )
        })
        .collect();
    drop(desktop);
    let own: Vec<ScreenRect> = strips
        .iter()
        .filter_map(|(_, strip, _, _, _)| *strip)
        .collect();
    let taskbar = top_taskbar();
    let leftover = measured
        .iter()
        .any(|monitor| appbar::leftover_reservation(monitor.bounds, monitor.work, taskbar, &own));
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panels: Vec<_> = registry
        .panels
        .iter()
        .map(|(label, panel)| {
            let found = strips.iter().find(|(bar, _, _, _, _)| bar == label);
            let strip = found.and_then(|(_, strip, _, _, _)| *strip);
            let window = found.and_then(|(_, _, window, _, _)| *window);
            let style = found.map_or(0, |(_, _, _, _, style)| *style);
            // Where clicks land on the bar, in screen pixels.
            let hits: Vec<[i32; 4]> = found
                .zip(window)
                .map(|((_, _, _, hits, _), window)| {
                    hits.iter()
                        .map(|hit| {
                            [
                                window.left + hit.left,
                                window.top + hit.top,
                                window.left + hit.right,
                                window.top + hit.bottom,
                            ]
                        })
                        .collect()
                })
                .unwrap_or_default();
            // The shell keeps the strip out of its monitor's work area.
            let reserved = strip.is_some_and(|strip| {
                measured.iter().any(|monitor| {
                    monitor.bounds.top <= strip.top
                        && monitor.bounds.bottom >= strip.bottom
                        && monitor.bounds.left <= strip.left
                        && monitor.bounds.right >= strip.right
                        && (monitor.work.top >= strip.bottom
                            || monitor.work.bottom <= strip.top
                            || monitor.work.left >= strip.right
                            || monitor.work.right <= strip.left)
                })
            });
            serde_json::json!({
                "label": label,
                "displayId": panel.display.id,
                "primary": panel.display.primary,
                "layout": panel.display.layout,
                "shown": panel.shown,
                "reserved": reserved,
                "strip": strip.map(|strip| [strip.left, strip.top, strip.right, strip.bottom]),
                "window": window.map(|rect| [rect.left, rect.top, rect.right, rect.bottom]),
                "panel": registry.details.get(label).map(|detail| detail.id),
                "clicked": clicked.contains(label),
                "overview": registry
                    .details
                    .get(label)
                    .and_then(|detail| detail.overview.as_ref())
                    .map(|overview| overview.displays.len()),
                "hits": hits,
                "style": style,
            })
        })
        .collect();
    drop(registry);
    serde_json::json!({
        "visible": super::registry::has_visible_panels(),
        "leftover": leftover,
        "enabled": enabled,
        "monitors": measured.len(),
        "error": LAST_ERROR.lock().unwrap_or_else(|poison| poison.into_inner()).clone(),
        "panels": panels,
    })
}

/// What Settings shows on the Themes page, built the way
/// `bar_settings` builds it, so a desktop test can read it with the bar off.
#[cfg(feature = "desktop-tests")]
pub(super) fn probe_settings_status(app: &AppHandle) -> serde_json::Value {
    let connected = connected(app);
    let desk = desk(app)
        .filter(|desk| !desk.areas.is_empty())
        .or_else(super::registry::last_desk);
    let saved = settings::load(app);
    let status = settings::build_status(&settings::StatusInputs {
        saved: &saved,
        connected: &connected,
        showing: &super::registry::showing(app),
        desk: desk.as_ref(),
        windows: &super::registry::windows(app),
        workspaces: &super::registry::workspaces(app),
        catalogue: &super::bar_presets::current(),
        ai_configured: false,
        menu_bar_auto_hide: false,
    });
    serde_json::to_value(status).unwrap_or_default()
}

/// The taskbar's strip when it sits at the top and keeps its space. An
/// auto-hide taskbar reserves nothing, so it does not count.
#[cfg(feature = "desktop-tests")]
fn top_taskbar() -> Option<ScreenRect> {
    use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE};
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        ..APPBARDATA::default()
    };
    unsafe {
        let state = SHAppBarMessage(ABM_GETSTATE, &raw mut data);
        if state & ABS_AUTOHIDE as usize != 0
            || SHAppBarMessage(ABM_GETTASKBARPOS, &raw mut data) == 0
            || data.uEdge != ABE_TOP
        {
            return None;
        }
    }
    Some(from_rect(data.rc))
}

/// The bar the desktop tests drive: the primary display's, or any shown.
#[cfg(feature = "desktop-tests")]
pub(super) fn primary_label(app: &AppHandle) -> Option<String> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    registry
        .panels
        .iter()
        .find(|(_, panel)| panel.display.primary && panel.shown)
        .or_else(|| registry.panels.iter().find(|(_, panel)| panel.shown))
        .map(|(label, _)| label.clone())
}

/// Grows the primary bar for Bench progress, or puts it back, for the
/// desktop tests.
#[cfg(feature = "desktop-tests")]
pub(super) fn probe_expand(app: &AppHandle, expanded: bool) -> Result<(), String> {
    let label = primary_label(app).ok_or("No visible Workspace bar is open.")?;
    expand(app, &label, true, expanded)
}

/// Tells the bars on a display that its Workspace layout changed.
pub(crate) fn announce_layout(change: crate::tiling::LayoutChange) {
    let Some(app) = APP.get() else {
        return;
    };
    let labels = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .layout_notice_targets(&change.display);
    let settings = desktop().settings.clone().unwrap_or_default();
    let Some(notice) = LayoutNotice::new(change, &settings.layout_notice) else {
        return;
    };
    for label in labels {
        let _ = app.emit_to(label, LAYOUT_CHANGED, notice.clone());
    }
}

/// The Win32 side of the bar: real windows and real monitors.
struct Win32<'a> {
    app: &'a AppHandle,
    measured: &'a [Monitor],
    /// The strips Nimble's own bars hold. The shell already took them out of
    /// each work area, so they are added back before placing the bars.
    own: Vec<ScreenRect>,
}

impl BarWindows for Win32<'_> {
    type Window = Bar;

    fn displays(&mut self) -> (Vec<DisplayArea>, f64) {
        let desktop_top = desktop_height(self.measured);
        let areas = self
            .measured
            .iter()
            .map(|monitor| DisplayArea {
                id: monitor.id.clone(),
                name: monitor.name.clone(),
                full: to_frame(monitor.bounds, monitor.scale, desktop_top),
                visible: to_frame(
                    appbar::without_own(monitor.bounds, monitor.work, &self.own),
                    monitor.scale,
                    desktop_top,
                ),
                notch_height: 0.0,
                notch_left: 0.0,
                notch_right: 0.0,
                primary: monitor.primary,
                full_screen: monitor.full_screen,
                built_in: monitor.built_in,
            })
            .collect();
        (areas, desktop_top)
    }

    fn create(&mut self, label: &str) -> Option<Bar> {
        let window = WebviewWindowBuilder::new(
            self.app,
            label,
            WebviewUrl::App("index.html?window=bar".into()),
        )
        .title("Workspace bar")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .build()
        .map_err(|error| note_error(format!("Could not make the bar window {label}: {error}")))
        .ok()?;
        let hwnd = HWND(
            window
                .hwnd()
                .map_err(|error| {
                    note_error(format!("The bar window {label} has no handle: {error}"))
                })
                .ok()?
                .0,
        );
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.0 as isize);
            crate::foreground::leave_switcher(hwnd);
            // A bar has no caption, frame or system menu, so a click never
            // makes Windows draw a title strip over it.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            SetWindowLongPtrW(hwnd, GWL_STYLE, appbar::bar_style(style) as isize);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        Some(Bar {
            window,
            handle: hwnd.0 as isize,
            monitor: ScreenRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            scale: 1.0,
            strip: None,
            shown: false,
            closed_frame: None,
            visible_frame: None,
            return_to: None,
            clicked: false,
            unfocused: false,
            armed: std::cell::Cell::new(false),
            layout: Layout::Full,
            edge: None,
            bench_expanded: false,
            notice_expanded: false,
            notice_card: std::cell::Cell::new(None),
            applied: std::cell::Cell::new(None),
            card_start: std::cell::Cell::new(None),
            tab: std::cell::Cell::new(None),
            parts: std::cell::RefCell::new(Vec::new()),
            hits: std::cell::RefCell::new(Vec::new()),
            island: std::cell::Cell::new(false),
            drawn: std::cell::RefCell::new(None),
        })
    }

    fn place(&mut self, bar: &mut Bar, frame: Frame) {
        self.hold_strip(bar, frame);
        let frame = resting(bar, frame);
        bar.shown = true;
        resize(bar, frame, self.measured, None);
    }

    /// Hides the window but keeps its strip, so tiled windows stay put while
    /// a fullscreen app covers the display. The strip goes back to the shell
    /// only when the bar is turned off or its display goes away (`destroy`).
    fn hide(&mut self, bar: &mut Bar, _animate: bool) {
        unsafe {
            let _ = ShowWindow(bar.hwnd(), SW_HIDE);
        }
        bar.shown = false;
    }

    fn destroy(&mut self, bar: &Bar) -> bool {
        remove_strip(bar.hwnd());
        bar.window.destroy().is_ok()
    }

    fn set_level(&mut self, _bar: &Bar, _level: Level) {}

    fn take_keyboard(&mut self, bar: &Bar) -> bool {
        let hwnd = bar.hwnd();
        // The shared route retries while Nimble holds the last input and
        // checks the bar really came to the front, which a console or
        // another process in front can refuse.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !(WS_EX_NOACTIVATE.0 as isize));
            let focused = crate::foreground::activate(hwnd);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            focused
        }
    }

    fn watch_pointer(&mut self, _watch: bool) {}

    fn watch_click_away(&mut self, _label: &str) {}

    fn stop_click_away(&mut self, _label: &str) -> bool {
        false
    }

    fn set_click_through(&mut self, bar: &Bar, through: bool) {
        let hwnd = bar.hwnd();
        let flags = (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as isize;
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let next = if through {
                style | flags
            } else {
                style & !flags
            };
            if next != style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            }
        }
    }
}

impl Win32<'_> {
    fn hold_strip(&self, bar: &mut Bar, frame: Frame) {
        let wanted = to_screen(frame, bar.scale, desktop_height(self.measured));
        match appbar::strip_for(bar.layout, wanted, bar.monitor, bar.scale) {
            Some((edge, thickness)) => {
                if bar.edge.is_some_and(|held| held != edge) {
                    unregister(bar);
                }
                bar.strip = register(bar.hwnd(), bar.monitor, edge, thickness, bar.strip);
                bar.edge = bar.strip.map(|_| edge);
            }
            None => {
                unregister(bar);
                bar.edge = None;
            }
        }
    }
}

/// Moves a bar's window to `frame` without changing the strip it holds, as
/// an open panel or an expansion does when it grows below the bar, and lets
/// clicks outside the row and `panel`'s card reach the windows beneath.
fn resize(bar: &Bar, frame: Frame, measured: &[Monitor], panel: Option<&OpenPanel>) {
    let hwnd = bar.hwnd();
    let wanted = to_screen(frame, bar.scale, desktop_height(measured));
    let (dx, dy) = match (bar.edge, bar.strip) {
        (Some(edge), Some(strip)) => appbar::shift(wanted, edge, strip),
        _ => (0, 0),
    };
    let window = ScreenRect {
        left: 0,
        top: 0,
        right: wanted.width(),
        bottom: wanted.height(),
    };
    let bench = panel.is_none() && bar.bench_expanded;
    let closed = bar.closed_frame.map_or(window, |closed| {
        let closed = to_screen(closed, bar.scale, desktop_height(measured));
        ScreenRect {
            left: 0,
            top: 0,
            right: closed.width(),
            bottom: closed.height(),
        }
    });
    bar.applied.set(Some(frame));
    if panel.is_none() {
        bar.card_start.set(None);
        bar.drawn.replace(None);
    }
    let island = panel.filter(|_| bar.island.get()).map(|panel| {
        appbar::island_open_hits(
            bar.layout,
            window,
            closed,
            bar.scale,
            panel,
            &bar.parts.borrow(),
            bar.drawn.borrow().as_ref(),
        )
    });
    let hits = appbar::hit_rects(
        bar.layout,
        window,
        closed,
        bar.scale,
        panel,
        bar.card_start.get(),
        bench,
    );
    let hits = match (bar.layout, bar.tab.get()) {
        (Layout::NotchTab, Some(tab)) => hits.map(|rects| appbar::tab_hits(rects, tab, bar.scale)),
        (layout, _) if appbar::narrows_to_parts(layout) => {
            let parts = bar.parts.borrow();
            // A closed rail has no hit rects of its own; its parts still narrow it.
            let hits =
                hits.or_else(|| (layout.is_rail() && !parts.is_empty()).then(|| vec![window]));
            hits.map(|rects| appbar::part_hits(rects, &parts, bar.scale, layout.is_rail()))
        }
        _ => hits,
    };
    let hits = island.or(hits);
    bar.hits.replace(hits.clone().unwrap_or_default());
    let notice = bar
        .notice_card
        .get()
        .filter(|_| panel.is_none() && bar.notice_expanded);
    let drawn = hits.map(|mut rects| {
        rects.extend(notice.map(|card| appbar::notice_area(card, window, bar.scale)));
        rects
    });
    if !bar.shown {
        return;
    }
    let target = ScreenRect {
        left: wanted.left + dx,
        top: wanted.top + dy,
        right: wanted.right + dx,
        bottom: wanted.bottom + dy,
    };
    let place = || unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            target.left,
            target.top,
            target.width(),
            target.height(),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    };
    place();
    let mut landed = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut landed) }.is_ok() && from_rect(landed) != target {
        place();
    }
    unsafe {
        let region = drawn.and_then(|rects| {
            let mut rects = rects.into_iter();
            let first = rects.next()?;
            let region = CreateRectRgn(first.left, first.top, first.right, first.bottom);
            for rect in rects {
                let part = CreateRectRgn(rect.left, rect.top, rect.right, rect.bottom);
                CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
                let _ = DeleteObject(part.into());
            }
            Some(region)
        });
        // The window owns the region from here on.
        SetWindowRgn(hwnd, region, true);
    }
}

/// Records where the page put the open panel's card, so clicks beside it
/// reach the windows beneath.
pub(super) fn place_card(
    app: &AppHandle,
    label: &str,
    session: u64,
    start: f64,
) -> Result<(), String> {
    if !start.is_finite() {
        return Err("The panel start must be a number.".into());
    }
    let desktop = desktop();
    let Some(open) = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get_session(label, session)
        .cloned()
    else {
        return Ok(());
    };
    if let Some(bar) = desktop.bars.get(label)
        && let Some(frame) = bar.applied.get()
        && bar.card_start.get() != Some(start)
    {
        bar.card_start.set(Some(start));
        resize(bar, frame, &desktop.measured, Some(&open));
    }
    Ok(())
}

pub(super) fn place_drawn(app: &AppHandle, label: &str, drawn: Drawn) -> Result<(), String> {
    let desktop = desktop();
    let Some(open) = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get_session(label, drawn.session)
        .cloned()
    else {
        return Ok(());
    };
    if let Some(bar) = desktop.bars.get(label)
        && bar.island.get()
        && let Some(frame) = bar.applied.get()
    {
        bar.drawn.replace(Some(drawn));
        resize(bar, frame, &desktop.measured, Some(&open));
    }
    Ok(())
}

/// The page reports where it drew the Workspace tab, so only the tab takes
/// clicks and the rest of its window lets them through.
pub(super) fn place_tab(app: &AppHandle, label: &str, tab: (f64, f64, f64)) -> Result<(), String> {
    if snapshot(app, label).is_none() {
        return Err("This window has no Workspace bar.".into());
    }
    let (left, width, height) = tab;
    if ![left, width, height].iter().all(|value| value.is_finite()) || width <= 0.0 {
        return Err("The tab must have a size.".into());
    }
    let desktop = desktop();
    let open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get(label)
        .cloned();
    if let Some(bar) = desktop.bars.get(label)
        && bar.tab.get() != Some(tab)
    {
        bar.tab.set(Some(tab));
        if let Some(frame) = bar.applied.get() {
            resize(bar, frame, &desktop.measured, open.as_ref());
        }
    }
    Ok(())
}

/// The page reports the parts of a top or bottom bar it drew, so only they
/// take clicks and the row beside a pill or between islands lets them
/// through to the windows beneath.
pub(super) fn place_parts(
    app: &AppHandle,
    label: &str,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    if snapshot(app, label).is_none() {
        return Err("This window has no Workspace bar.".into());
    }
    let desktop = desktop();
    let open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get(label)
        .cloned();
    if let Some(bar) = desktop.bars.get(label)
        && *bar.parts.borrow() != parts
    {
        bar.parts.replace(parts);
        if let Some(frame) = bar.applied.get() {
            resize(bar, frame, &desktop.measured, open.as_ref());
        }
    }
    Ok(())
}

pub(super) fn place_notice(
    app: &AppHandle,
    label: &str,
    card: appbar::NoticeCard,
) -> Result<(), String> {
    let desktop = desktop();
    let detail_open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get(label)
        .is_some();
    if let Some(bar) = desktop.bars.get(label)
        && bar.notice_card.replace(Some(card)) != Some(card)
        && bar.notice_expanded
        && !detail_open
        && let Some(frame) = bar.applied.get()
    {
        resize(bar, frame, &desktop.measured, None);
    }
    Ok(())
}

/// Grows the bar for Bench progress or a layout notice, or puts it back,
/// without changing the strip it holds. An open panel keeps its size.
pub(super) fn expand(
    app: &AppHandle,
    label: &str,
    bench: bool,
    expanded: bool,
) -> Result<(), String> {
    let mut desktop = desktop();
    let detail_open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get(label)
        .is_some();
    let measured = desktop.measured.clone();
    let Some(bar) = desktop.bars.get_mut(label) else {
        return Ok(());
    };
    let current = if bench {
        &mut bar.bench_expanded
    } else {
        &mut bar.notice_expanded
    };
    if *current == expanded {
        return Ok(());
    }
    *current = expanded;
    if !detail_open
        && bar.shown
        && let Some(closed) = bar.closed_frame
    {
        let frame = if bar.bench_expanded || bar.notice_expanded {
            layout::bench_frame(closed, bar.layout, None)
        } else {
            closed
        };
        resize(bar, frame, &measured, None);
    }
    Ok(())
}

/// Where a bar rests with no panel open: grown while it shows Bench
/// progress or a layout notice.
fn resting(bar: &Bar, closed: Frame) -> Frame {
    if bar.bench_expanded || bar.notice_expanded {
        layout::bench_frame(closed, bar.layout, None)
    } else {
        closed
    }
}

fn workspace_rows(registry: &super::registry::Registry) -> usize {
    registry
        .workspaces
        .rows
        .iter()
        .map(|row| row.display_id.as_deref())
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// Opens panel `id` below the bar in `label`. A clicked panel takes the
/// keyboard and remembers the app that had it; a hover panel leaves the
/// keyboard where it is.
pub(super) fn open_detail(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    let state = app.state::<State>();
    let (room, session, rows, switching) = {
        let registry = state.registry.lock().unwrap();
        let panel = registry
            .panels
            .get(label)
            .filter(|panel| panel.interactive())
            .ok_or("This window has no visible Workspace bar.")?;
        if id == PanelId::Overview && !registry.workspaces.managing {
            return Err("Window management is off.".into());
        }
        if !id.opens_on_windows() {
            return Err("This reading is not available on Windows yet.".into());
        }
        super::opt_in::check_panel(&panel.display, id)?;
        (
            Room::of(&panel.display),
            registry.revision + 1,
            workspace_rows(&registry),
            registry.details.get(label).is_some(),
        )
    };
    let others: Vec<String> = desktop()
        .bars
        .keys()
        .filter(|other| *other != label)
        .cloned()
        .collect();
    for other in others {
        close_detail_command(app, &other).ok();
    }
    {
        let mut desktop = desktop();
        let measured = desktop.measured.clone();
        if !hover {
            remember_app_in_front(&desktop, unsafe { GetForegroundWindow() }.0 as isize);
        }
        let bar = desktop
            .bars
            .get_mut(label)
            .filter(|bar| bar.shown)
            .ok_or("This window has no visible Workspace bar.")?;
        let (closed, visible) = bar
            .closed_frame
            .zip(bar.visible_frame)
            .ok_or("The Workspace bar is not placed yet.")?;
        let (frame, detail) =
            placement::detail_frame(closed, visible, room, id, session, rows, None);
        let frame = match bar.applied.get() {
            Some(current) if room.island && switching => placement::switching_frame(current, frame),
            _ => frame,
        };
        bar.island.set(room.island);
        bar.card_start.set(None);
        if !switching {
            bar.drawn.replace(None);
        }
        if !hover {
            hold_keyboard(app, bar, &measured);
        }
        resize(bar, frame, &measured, Some(&detail));
        // Under the desktop lock, as closing is, so a panel closed on
        // another thread is never recorded as open again.
        commit_detail(&state.registry, label, detail, |_| {});
        refresh_system_detail(app);
    }
    super::registry::follow_opt_in(app);
    if id.is_system() {
        system::catch_up_panel(app, label);
    }
    emit_snapshot(app, label);
    crate::manager::bar_changed();
    Ok(())
}

/// Takes the keyboard for the panel the pointer opened in `label` once a
/// click pins it, so it closes on Escape or click-away and hands the
/// keyboard back, as a panel opened by a click does.
pub(super) fn pin_detail(app: &AppHandle, label: &str) -> Result<(), String> {
    let open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get(label)
        .is_some();
    if !open {
        return Ok(());
    }
    let mut desktop = desktop();
    let measured = desktop.measured.clone();
    remember_app_in_front(&desktop, unsafe { GetForegroundWindow() }.0 as isize);
    let bar = desktop
        .bars
        .get_mut(label)
        .ok_or("This window has no Workspace bar.")?;
    if bar.clicked {
        return Ok(());
    }
    hold_keyboard(app, bar, &measured);
    Ok(())
}

/// Gives a clicked panel the keyboard and remembers the app to hand it back
/// to. When Windows refuses the bar the foreground, the panel stays open and
/// the watch closes it on a click outside the bar or on Escape instead, so
/// it is never stuck open. The Overview and the Clock both come this way.
///
/// The app to hand back to is the last app in front before the click, not
/// the foreground now: while Nimble's own main window is in front, the
/// click itself can already have brought the bar forward.
fn hold_keyboard(app: &AppHandle, bar: &mut Bar, measured: &[Monitor]) {
    let last = LAST_APP.load(std::sync::atomic::Ordering::Relaxed);
    bar.return_to = (last != 0).then_some(last);
    bar.clicked = true;
    let mut backend = Win32 {
        app,
        measured,
        own: Vec::new(),
    };
    if backend.take_keyboard(bar) {
        bar.unfocused = false;
    } else {
        crate::foreground::trace(|| {
            format!(
                "the bar could not take the keyboard from {}",
                crate::foreground::front()
            )
        });
        bar.unfocused = true;
        bar.armed.set(false);
    }
}

/// Fits the open panel to the height its page measured.
pub(super) fn fit_detail(
    app: &AppHandle,
    label: &str,
    session: u64,
    fit: Fit,
) -> Result<(), String> {
    let height = fit.height;
    if !height.is_finite() {
        return Err("The panel height must be a number.".into());
    }
    let state = app.state::<State>();
    // Held from reading the open panel to recording its new size, so a panel
    // closed meanwhile does not come back.
    let desktop = desktop();
    let (room, open, rows) = {
        let registry = state.registry.lock().unwrap();
        let Some(open) = registry.details.get_session(label, session).cloned() else {
            return Ok(());
        };
        let Some(panel) = registry.panels.get(label) else {
            return Ok(());
        };
        (Room::of(&panel.display), open, workspace_rows(&registry))
    };
    if !fresh_fit(label, session, fit.seq) {
        return Ok(());
    }
    let Some(bar) = desktop.bars.get(label) else {
        return Ok(());
    };
    let Some((closed, visible)) = bar.closed_frame.zip(bar.visible_frame) else {
        return Ok(());
    };
    // The Overview grows to its cards here too, keeping the cards it has.
    let (frame, detail) = placement::fitted_frame(
        closed,
        visible,
        room,
        open.id,
        open.session,
        rows,
        Some(height),
        true,
    );
    let detail = OpenPanel {
        overview: open.overview.clone(),
        ..detail
    };
    let frame = if room.island {
        fitted_island_frame(bar.applied.get(), frame, fit.phase)
    } else {
        frame
    };
    if detail == open {
        if room.island && bar.applied.get() != Some(frame) {
            resize(bar, frame, &desktop.measured, Some(&detail));
        }
        return Ok(());
    }
    resize(bar, frame, &desktop.measured, Some(&detail));
    commit_detail(&state.registry, label, detail, |_| {});
    drop(desktop);
    emit_snapshot(app, label);
    Ok(())
}

/// Closes the panel in `label` on Escape or its own close button, and hands
/// the keyboard back to the app that had it.
pub(super) fn close_detail_command(app: &AppHandle, label: &str) -> Result<(), String> {
    if snapshot(app, label).is_none() {
        return Err("This window has no Workspace bar.".into());
    }
    let mut desktop = desktop();
    let measured = desktop.measured.clone();
    if let Some(bar) = desktop.bars.get_mut(label)
        && close_open_panel(app, label, bar, true)
        && let Some(frame) = bar.closed_frame
    {
        resize(bar, resting(bar, frame), &measured, None);
    }
    drop(desktop);
    emit_snapshot(app, label);
    Ok(())
}

/// Forgets the open panel in `label`, returning the keyboard to the app
/// that had it when `give_back`. Returns whether a panel was open.
fn close_open_panel(app: &AppHandle, label: &str, bar: &mut Bar, give_back: bool) -> bool {
    let closed = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .close(label);
    end_panel(app, bar, closed, give_back);
    closed
}

fn forget_bar(app: &AppHandle, label: &str) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .remove_bar(label)
}

fn end_panel(app: &AppHandle, bar: &mut Bar, closed: bool, give_back: bool) {
    bar.unfocused = false;
    bar.clicked = false;
    if let Some(window) = bar.return_to.take()
        && give_back
    {
        crate::foreground::claim();
        unsafe {
            let _ = SetForegroundWindow(HWND(window as *mut core::ffi::c_void));
        }
    }
    if closed {
        refresh_system_detail(app);
        super::registry::follow_opt_in(app);
        crate::manager::bar_changed();
    }
}

fn refresh_system_detail(app: &AppHandle) {
    let open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .any_system();
    system::set_detail_open(app, open);
}

/// The app window that last had the keyboard, outside Nimble's bars.
static LAST_APP: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// How long a click on the bar may take to open or pin its panel before the
/// keyboard goes back to the app.
const CLICK_GRACE: Duration = Duration::from_millis(500);
/// The longest to wait for the app to come back to the front.
const HAND_BACK: Duration = Duration::from_millis(100);

/// A bar only holds the keyboard while a clicked panel is open, and Nimble's
/// click-through overlays, such as the focus highlight, never do. If anything
/// brings one to the front, such as the webview focusing itself as it loads or
/// an overlay shown as Nimble restarts, the keyboard goes straight back to the
/// app that had it. `front` must be read while `desktop` is held, so a panel
/// opening on another thread is never judged against an older foreground.
fn keep_app_in_front(desktop: &mut Desktop, front: isize) {
    if front == 0 || remember_app_in_front(desktop, front) {
        desktop.in_front = None;
        return;
    }
    let panel_open = desktop.bars.values().any(|bar| bar.clicked);
    let app = LAST_APP.load(std::sync::atomic::Ordering::Relaxed);
    if panel_open || app == 0 {
        return;
    }
    // A click brings the bar forward before its page asks for the panel.
    let since = *desktop.in_front.get_or_insert_with(Instant::now);
    if desktop.bars.values().any(pointer_on) && since.elapsed() < CLICK_GRACE {
        return;
    }
    let app = HWND(app as *mut core::ffi::c_void);
    crate::foreground::claim();
    let asked = unsafe { SetForegroundWindow(app) }.as_bool();
    // Windows brings the app forward in its own time. Waiting here, with the
    // desktop locked, keeps it from landing on top of a panel that has just
    // taken the keyboard.
    if asked {
        crate::backoff::wait_until(|| crate::foreground::is_front(app), HAND_BACK, HAND_BACK);
    }
}

/// Records `front` as the last app in front unless it is a bar or one of
/// Nimble's overlays. Nimble's main window counts as an app. Returns whether
/// `front` is an app.
fn remember_app_in_front(desktop: &Desktop, front: isize) -> bool {
    if front == 0 {
        return false;
    }
    let is_bar = desktop.bars.values().any(|bar| bar.handle == front);
    if is_bar || is_own_overlay(HWND(front as *mut core::ffi::c_void)) {
        return false;
    }
    LAST_APP.store(front, std::sync::atomic::Ordering::Relaxed);
    true
}

/// Whether `window` is one of Nimble's own overlays that let every click
/// through and refuse activation, so it should never hold the keyboard.
fn is_own_overlay(window: HWND) -> bool {
    if window.is_invalid() {
        return false;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    pid == std::process::id() && overlay_style(unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) })
}

/// Whether an extended window style lets clicks through and refuses
/// activation, as Nimble's overlays do.
fn overlay_style(style: isize) -> bool {
    let overlay = (WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) as isize;
    style & overlay == overlay
}

/// Closes a clicked panel once another window takes the keyboard, the way a
/// click away from the bar does. The app clicked keeps the keyboard.
///
/// The foreground is read only once the desktop is locked: a panel opening on
/// another thread sets `clicked` and takes the keyboard under the same lock,
/// so an older reading would close the panel it just opened.
fn close_on_click_away(app: &AppHandle) {
    let away: Vec<String> = {
        let mut desktop = desktop();
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        keep_app_in_front(&mut desktop, front);
        let measured = desktop.measured.clone();
        desktop
            .bars
            .iter_mut()
            .filter(|(_, bar)| {
                if bar.unfocused {
                    return pressed_away(bar);
                }
                bar.clicked && bar.handle != front
            })
            .map(|(label, bar)| {
                bar.return_to = None;
                if close_open_panel(app, label, bar, false)
                    && let Some(frame) = bar.closed_frame
                {
                    resize(bar, resting(bar, frame), &measured, None);
                }
                label.clone()
            })
            .collect()
    };
    for label in away {
        emit_snapshot(app, &label);
    }
}

/// For a panel open without the keyboard: whether Escape or a mouse button
/// went down since the last look, with the pointer outside the parts of the
/// bar that take clicks.
fn pressed_away(bar: &Bar) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
    };
    // The high bit is down now; the low bit is down since the last call.
    let pressed = |key: u16| ((unsafe { GetAsyncKeyState(i32::from(key)) } as u16) & 0x8001) != 0;
    if !bar.armed.replace(true) {
        for key in [VK_ESCAPE, VK_LBUTTON, VK_RBUTTON] {
            let _ = pressed(key.0);
        }
        return false;
    }
    if pressed(VK_ESCAPE.0) {
        return true;
    }
    if !(pressed(VK_LBUTTON.0) | pressed(VK_RBUTTON.0)) {
        return false;
    }
    !pointer_on(bar)
}

/// Whether the pointer is over a part of the bar that takes clicks.
fn pointer_on(bar: &Bar) -> bool {
    let mut window = RECT::default();
    let mut point = windows::Win32::Foundation::POINT::default();
    if unsafe { GetWindowRect(bar.hwnd(), &raw mut window) }.is_err()
        || unsafe { GetCursorPos(&raw mut point) }.is_err()
    {
        return false;
    }
    let point = (point.x - window.left, point.y - window.top);
    let hits = bar.hits.borrow();
    if hits.is_empty() {
        let (width, height) = (window.right - window.left, window.bottom - window.top);
        return (0..width).contains(&point.0) && (0..height).contains(&point.1);
    }
    appbar::inside_hits(point, &hits)
}

/// Registers `hwnd` as an app bar on `monitor` when nothing is `held`, then asks for a
/// strip `thickness` pixels deep along `edge` and takes what the shell grants.
fn register(
    hwnd: HWND,
    monitor: ScreenRect,
    edge: Edge,
    thickness: i32,
    held: Option<ScreenRect>,
) -> Option<ScreenRect> {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: APPBAR_CALLBACK,
        uEdge: match edge {
            Edge::Top => ABE_TOP,
            Edge::Bottom => ABE_BOTTOM,
            Edge::Left => ABE_LEFT,
            Edge::Right => ABE_RIGHT,
        },
        ..APPBARDATA::default()
    };
    unsafe {
        if held.is_none() && SHAppBarMessage(ABM_NEW, &raw mut data) == 0 {
            note_error("Windows refused to register the bar as an app bar.".into());
            return None;
        }
        data.rc = to_rect(appbar::request_edge(monitor, edge, thickness));
        SHAppBarMessage(ABM_QUERYPOS, &raw mut data);
        let strip = appbar::settle_edge(monitor, edge, from_rect(data.rc), thickness);
        if held == Some(strip) {
            return held;
        }
        data.rc = to_rect(strip);
        SHAppBarMessage(ABM_SETPOS, &raw mut data);
        Some(strip)
    }
}

/// The last thing that stopped a bar from showing, for the desktop tests.
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn note_error(message: String) {
    eprintln!("{message}");
    *LAST_ERROR
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = Some(message);
}

fn unregister(bar: &mut Bar) {
    if bar.strip.take().is_some() {
        remove_strip(bar.hwnd());
    }
}

fn remove_strip(hwnd: HWND) {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        ..APPBARDATA::default()
    };
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &raw mut data);
    }
}

/// The primary monitor's height in its own logical units, the reference the
/// shared placement code flips every other display against.
fn desktop_height(measured: &[Monitor]) -> f64 {
    measured
        .iter()
        .find(|monitor| monitor.primary)
        .or_else(|| measured.first())
        .map_or(0.0, |monitor| {
            f64::from(monitor.bounds.bottom) / monitor.scale
        })
}

/// A pixel rectangle as a bottom-left-origin frame in the monitor's logical
/// units, so bar heights match the monitor's scale.
fn to_frame(rect: ScreenRect, scale: f64, desktop_top: f64) -> Frame {
    Frame {
        x: f64::from(rect.left) / scale,
        y: desktop_top - f64::from(rect.bottom) / scale,
        width: f64::from(rect.width()) / scale,
        height: f64::from(rect.height()) / scale,
    }
}

/// The inverse of `to_frame`.
#[allow(clippy::cast_possible_truncation)]
fn to_screen(frame: Frame, scale: f64, desktop_top: f64) -> ScreenRect {
    let left = (frame.x * scale).round() as i32;
    let top = ((desktop_top - frame.y - frame.height) * scale).round() as i32;
    ScreenRect {
        left,
        top,
        right: left + (frame.width * scale).round() as i32,
        bottom: top + (frame.height * scale).round() as i32,
    }
}

const fn from_rect(rect: RECT) -> ScreenRect {
    ScreenRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

const fn to_rect(rect: ScreenRect) -> RECT {
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

fn wide(values: &[u16]) -> String {
    String::from_utf16_lossy(values.split(|value| *value == 0).next().unwrap_or_default())
}

/// Measures every monitor, and marks the one a fullscreen app covers.
fn monitors() -> Vec<Monitor> {
    let mut measured: Vec<(Monitor, String)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&raw mut measured as isize),
        );
    }
    let (mut found, connected): (Vec<Monitor>, Vec<(String, String)>) = measured
        .into_iter()
        .map(|(mut monitor, device_id)| {
            let source = std::mem::take(&mut monitor.name);
            (monitor, (source, device_id))
        })
        .unzip();
    let names = crate::workspace::cached_display_names(&connected);
    for (monitor, (name, built_in)) in found.iter_mut().zip(names) {
        monitor.name = name;
        monitor.built_in = built_in;
    }
    found.sort_by_key(|monitor| !monitor.primary);
    let windows = app_windows();
    for entry in &mut found {
        entry.full_screen = appbar::covered(entry.bounds, &windows);
    }
    found
}

fn app_windows() -> Vec<AppWindow> {
    let mut windows: Vec<AppWindow> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect_app), LPARAM(&raw mut windows as isize)) };
    windows
}

unsafe extern "system" fn collect_app(window: HWND, data: LPARAM) -> windows::core::BOOL {
    let windows = unsafe { &mut *(data.0 as *mut Vec<AppWindow>) };
    windows.extend(app_window(window));
    true.into()
}

fn app_window(window: HWND) -> Option<AppWindow> {
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return None;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let has = |flag: WINDOW_EX_STYLE| style & flag.0 as isize != 0;
        if has(WS_EX_TRANSPARENT) || has(WS_EX_NOACTIVATE) {
            return None;
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(window, &mut class);
        let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
        if appbar::is_shell_window(&class, has(WS_EX_TOOLWINDOW))
            && (has(WS_EX_TOOLWINDOW)
                || class != appbar::CORE_WINDOW
                || !appbar::is_app_core_window(&class, executable_of(window).as_deref()))
        {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        let mut rect = RECT::default();
        GetWindowRect(window, &raw mut rect).ok()?;
        let frame = from_rect(rect);
        if frame.width() <= 0 || frame.height() <= 0 {
            return None;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        GetMonitorInfoW(monitor, &raw mut info)
            .as_bool()
            .then(|| AppWindow {
                monitor: from_rect(info.rcMonitor),
                frame,
                topmost: has(WS_EX_TOPMOST),
            })
    }
}

fn executable_of(window: HWND) -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    front_app::executable(pid)
}

unsafe extern "system" fn collect(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> windows::core::BOOL {
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..MONITORINFO::default()
        },
        ..MONITORINFOEXW::default()
    };
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..DISPLAY_DEVICEW::default()
    };
    unsafe {
        if GetMonitorInfoW(monitor, &raw mut info.monitorInfo).as_bool() {
            let found = EnumDisplayDevicesW(
                PCWSTR(info.szDevice.as_ptr()),
                0,
                &raw mut device,
                EDD_GET_DEVICE_INTERFACE_NAME,
            );
            let device_id = wide(&device.DeviceID);
            let fallback = wide(&info.szDevice);
            let id = if found.as_bool() && !device_id.is_empty() {
                device_id.clone()
            } else {
                fallback.clone()
            };
            let (mut dpi_x, mut dpi_y) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let list = &mut *(data.0 as *mut Vec<(Monitor, String)>);
            let entry = Monitor {
                id,
                name: fallback,
                bounds: from_rect(info.monitorInfo.rcMonitor),
                work: from_rect(info.monitorInfo.rcWork),
                scale: f64::from(dpi_x.max(1)) / 96.0,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                full_screen: false,
                built_in: false,
            };
            list.push((entry, device_id));
        }
    }
    true.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_click_through_windows_that_refuse_activation_count_as_overlays() {
        let through = WS_EX_TRANSPARENT.0 as isize;
        let inactive = WS_EX_NOACTIVATE.0 as isize;
        let layered = WS_EX_LAYERED.0 as isize;
        assert!(overlay_style(through | inactive | layered));
        assert!(!overlay_style(inactive | layered));
        assert!(!overlay_style(through | layered));
        assert!(!overlay_style(0));
    }

    #[test]
    fn frames_round_trip_through_screen_pixels_at_any_scale() {
        let rect = ScreenRect {
            left: 2560,
            top: -200,
            right: 4480,
            bottom: -152,
        };
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let frame = to_frame(rect, scale, 1440.0 / 1.5);
            assert_eq!(to_screen(frame, scale, 1440.0 / 1.5), rect);
        }
    }
}
