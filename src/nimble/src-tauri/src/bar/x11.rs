use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::{
    AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::front_app::{self, FrontApp};
use super::layout::{self, Frame, Reservation};
use super::notice::LayoutNotice;
use super::panels::PanelId;
use super::registry::{PanelState, State, combine, commit_detail, label_for, reservations};
use super::screens::{self, Screen};
use super::settings::{self, BarSettings};
use super::window::{BarWindows, DisplayArea, Level, Support};
use super::wing::Presentation;
use super::{ai_usage, system};

pub(super) const STATE_CHANGED: &str = "bar://state-changed";
const LAYOUT_CHANGED: &str = "bar://layout-changed";
const PARKED: &str = "bar://parked";
static WING_PRESENTATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const WATCH_INTERVAL: Duration = Duration::from_millis(750);

x11rb::atom_manager! {
    Atoms: AtomCookies {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STRUT,
        _NET_WM_STRUT_PARTIAL,
        CARDINAL,
    }
}

struct Connected {
    conn: RustConnection,
    root: u32,
    atoms: Atoms,
}

static CONNECTION: Mutex<Option<Connected>> = Mutex::new(None);

fn with_connection<T>(run: impl FnOnce(&Connected) -> Option<T>) -> Option<T> {
    let mut slot = CONNECTION
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if slot.is_none() {
        let display = std::env::var("DISPLAY").ok()?;
        let (conn, screen) = RustConnection::connect(Some(&display)).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
        *slot = Some(Connected { conn, root, atoms });
    }
    let result = run(slot.as_ref()?);
    if result.is_none() {
        *slot = None;
    }
    result
}

pub(super) const SUPPORT: Support = Support {
    shows_bar: true,
    reserves_space: true,
    notch: false,
    menu_bar: false,
};

pub(crate) fn available() -> bool {
    offered(
        crate::workspace::is_wayland_session(),
        std::env::var("DISPLAY").is_ok_and(|display| !display.is_empty()),
    )
}

pub(super) const fn offered(wayland_session: bool, display: bool) -> bool {
    display && !wayland_session
}

struct Bar {
    window: WebviewWindow,
    frame: Option<Frame>,
    shown: bool,
    strut: Option<[u32; 12]>,
    closed: Option<Frame>,
    visible: Option<Frame>,
    shadow_room: f64,
    desktop_height: i32,
    scale: f64,
    wing_limit: Option<Frame>,
    wing_width: Option<f64>,
    want: Option<(Bounds, Vec<Bounds>)>,
    layout: layout::Layout,
    bench_expanded: bool,
    notice_expanded: bool,
    tab: Option<(f64, f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expansion {
    Bench,
    Notice,
}

#[derive(Default)]
struct Desktop {
    enabled: bool,
    settings: BarSettings,
    ai_configured: bool,
    closed: BTreeSet<String>,
    bars: BTreeMap<String, Bar>,
    seen: String,
}

static DESKTOP: Mutex<Option<Desktop>> = Mutex::new(None);
static RESERVATIONS: RwLock<BTreeMap<String, Reservation>> = RwLock::new(BTreeMap::new());

fn desktop<T>(run: impl FnOnce(&mut Desktop) -> T) -> T {
    let mut slot = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    run(slot.get_or_insert_with(Desktop::default))
}

pub(super) fn start(app: &AppHandle) {
    ai_usage::start(app);
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::runtime::touches_settings(payload["file"].as_str()) {
            apply(&handle);
        }
    });
    apply(app);
    watch_clicks(app);
    let watcher = app.clone();
    let _ = std::thread::Builder::new()
        .name("bar-x11-watch".into())
        .spawn(move || {
            loop {
                std::thread::sleep(WATCH_INTERVAL);
                watch(&watcher);
            }
        });
}

fn watch(app: &AppHandle) {
    if !desktop(|desktop| desktop.enabled) {
        return;
    }
    update_front_app(app);
    let _ = app.run_on_main_thread(|| {
        desktop(|desktop| desktop.bars.values().for_each(sync_native));
    });
    let scale = scale(app);
    let Some((areas, _)) = measure(scale) else {
        return;
    };
    let seen = format!("{scale}{areas:?}");
    let changed = desktop(|desktop| {
        let changed = desktop.seen != seen;
        desktop.seen = seen;
        changed
    });
    if changed {
        redraw(app);
    }
}

fn apply(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let saved = settings::load(&app);
        let ai_configured = ai_usage::configured(&app);
        let changed = desktop(|desktop| {
            if desktop.enabled == saved.enabled
                && desktop.settings == saved
                && desktop.ai_configured == ai_configured
            {
                return false;
            }
            if desktop.enabled != saved.enabled {
                desktop.closed.clear();
            }
            desktop.enabled = saved.enabled;
            desktop.settings = saved;
            desktop.ai_configured = ai_configured;
            true
        });
        if changed {
            redraw(&app);
        }
    });
}

pub(super) fn redraw(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || reconcile(&handle));
}

fn scale(app: &AppHandle) -> f64 {
    app.primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor())
        .max(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Bounds {
    fn right(self) -> i32 {
        self.x + self.width
    }
    fn bottom(self) -> i32 {
        self.y + self.height
    }
}

pub(super) fn to_frame(bounds: Bounds, desktop_height: i32, scale: f64) -> Frame {
    Frame {
        x: f64::from(bounds.x) / scale,
        y: f64::from(desktop_height - bounds.bottom()) / scale,
        width: f64::from(bounds.width) / scale,
        height: f64::from(bounds.height) / scale,
    }
}

pub(super) fn to_bounds(frame: Frame, desktop_height: i32, scale: f64) -> Bounds {
    let width = (frame.width * scale).round() as i32;
    let height = (frame.height * scale).round() as i32;
    let x = (frame.x * scale).round() as i32;
    let y = desktop_height - (frame.y * scale).round() as i32 - height;
    Bounds {
        x,
        y,
        width,
        height,
    }
}

pub(super) fn visible_area(full: Bounds, desktop: (i32, i32), struts: &[[u32; 12]]) -> Bounds {
    let (desktop_width, desktop_height) = desktop;
    let (mut left, mut top, mut right, mut bottom) = (full.x, full.y, full.right(), full.bottom());
    let overlaps = |start: u32, end: u32, low: i32, high: i32| {
        i64::from(start) < i64::from(high) && i64::from(end) >= i64::from(low)
    };
    for strut in struts {
        let [l, r, t, b, ls, le, rs, re, ts, te, bs, be] = strut.map(|value| value as i32);
        if l > 0 && overlaps(ls as u32, le as u32, full.y, full.bottom()) {
            left = left.max(l.min(full.right()));
        }
        if r > 0 && overlaps(rs as u32, re as u32, full.y, full.bottom()) {
            right = right.min((desktop_width - r).max(full.x));
        }
        if t > 0 && overlaps(ts as u32, te as u32, full.x, full.right()) {
            top = top.max(t.min(full.bottom()));
        }
        if b > 0 && overlaps(bs as u32, be as u32, full.x, full.right()) {
            bottom = bottom.min((desktop_height - b).max(full.y));
        }
    }
    Bounds {
        x: left,
        y: top,
        width: (right - left).max(0),
        height: (bottom - top).max(0),
    }
}

pub(super) fn strut_for(
    full: Bounds,
    others: &[Bounds],
    desktop: (i32, i32),
    reservation: Reservation,
) -> (Option<[u32; 12]>, Reservation) {
    let (desktop_width, _) = desktop;
    let across = |other: &Bounds| other.x < full.right() && other.right() > full.x;
    let down = |other: &Bounds| other.y < full.bottom() && other.bottom() > full.y;
    let mut strut = [0u32; 12];
    let mut left_over = Reservation::default();
    let clamp = |value: i32| value.max(0) as u32;
    if let Some(edge) = reservation.top {
        if others
            .iter()
            .any(|other| across(other) && other.bottom() <= full.y)
        {
            left_over.top = Some(edge);
        } else {
            strut[2] = clamp(edge);
            strut[8] = clamp(full.x);
            strut[9] = clamp(full.right() - 1);
        }
    }
    if let Some(edge) = reservation.left {
        if others
            .iter()
            .any(|other| down(other) && other.right() <= full.x)
        {
            left_over.left = Some(edge);
        } else {
            strut[0] = clamp(edge);
            strut[4] = clamp(full.y);
            strut[5] = clamp(full.bottom() - 1);
        }
    }
    if let Some(edge) = reservation.right {
        if others
            .iter()
            .any(|other| down(other) && other.x >= full.right())
        {
            left_over.right = Some(edge);
        } else {
            strut[1] = clamp(desktop_width - edge);
            strut[6] = clamp(full.y);
            strut[7] = clamp(full.bottom() - 1);
        }
    }
    let strut = (strut[..4].iter().any(|side| *side > 0)).then_some(strut);
    (strut, left_over)
}

fn scale_reservation(reservation: Reservation, scale: f64) -> Reservation {
    let px = |value: i32| (f64::from(value) * scale).round() as i32;
    Reservation {
        top: reservation.top.map(px),
        left: reservation.left.map(px),
        right: reservation.right.map(px),
    }
}

struct Measured {
    outputs: Vec<(String, Bounds, bool)>,
    struts: Vec<[u32; 12]>,
    fullscreen: Vec<Bounds>,
    desktop: (i32, i32),
}

impl std::fmt::Debug for Measured {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:?}{:?}{:?}",
            self.outputs, self.fullscreen, self.desktop
        )
    }
}

fn read_x11() -> Option<Measured> {
    with_connection(|x| {
        let conn = &x.conn;
        let root_geometry = conn.get_geometry(x.root).ok()?.reply().ok()?;
        let desktop = (
            i32::from(root_geometry.width),
            i32::from(root_geometry.height),
        );
        let resources = conn
            .randr_get_screen_resources_current(x.root)
            .ok()?
            .reply()
            .ok()?;
        let primary = conn
            .randr_get_output_primary(x.root)
            .ok()?
            .reply()
            .ok()?
            .output;
        let mut outputs = Vec::new();
        for output in resources.outputs {
            let Some(info) = conn
                .randr_get_output_info(output, CURRENT_TIME)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
            else {
                continue;
            };
            if info.crtc == 0 {
                continue;
            }
            let Some(crtc) = conn
                .randr_get_crtc_info(info.crtc, CURRENT_TIME)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
            else {
                continue;
            };
            if crtc.width == 0 || crtc.height == 0 {
                continue;
            }
            outputs.push((
                String::from_utf8_lossy(&info.name).into_owned(),
                Bounds {
                    x: i32::from(crtc.x),
                    y: i32::from(crtc.y),
                    width: i32::from(crtc.width),
                    height: i32::from(crtc.height),
                },
                output == primary,
            ));
        }
        if !outputs.iter().any(|(_, _, primary)| *primary)
            && let Some(first) = outputs.first_mut()
        {
            first.2 = true;
        }
        #[cfg(feature = "desktop-tests")]
        split_for_tests(&mut outputs);
        outputs.sort_by_key(|(_, _, primary)| !primary);
        let own = std::process::id();
        let mut struts = Vec::new();
        if let Ok(tree) = conn.query_tree(x.root).map(|cookie| cookie.reply()) {
            for child in tree.map(|tree| tree.children).unwrap_or_default() {
                let pid = conn
                    .get_property(false, child, x.atoms._NET_WM_PID, AtomEnum::CARDINAL, 0, 1)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .and_then(|reply| reply.value32().and_then(|mut values| values.next()));
                if pid == Some(own) {
                    continue;
                }
                let strut = conn
                    .get_property(
                        false,
                        child,
                        x.atoms._NET_WM_STRUT_PARTIAL,
                        AtomEnum::CARDINAL,
                        0,
                        12,
                    )
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .and_then(|reply| reply.value32().map(Iterator::collect::<Vec<u32>>));
                if let Some(values) = strut
                    && let Ok(values) = <[u32; 12]>::try_from(values)
                {
                    struts.push(values);
                }
            }
        }
        let fullscreen = fullscreen_windows(x);
        Some(Measured {
            outputs,
            struts,
            fullscreen,
            desktop,
        })
    })
}

fn current_front_app() -> Option<FrontApp> {
    with_connection(|x| {
        let conn = &x.conn;
        let active = conn
            .get_property(
                false,
                x.root,
                x.atoms._NET_ACTIVE_WINDOW,
                AtomEnum::WINDOW,
                0,
                1,
            )
            .ok()?
            .reply()
            .ok()?
            .value32()?
            .next();
        Some(active.filter(|window| *window != 0).and_then(|window| {
            let pid = conn
                .get_property(false, window, x.atoms._NET_WM_PID, AtomEnum::CARDINAL, 0, 1)
                .ok()?
                .reply()
                .ok()?
                .value32()?
                .next()?;
            let class = conn
                .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
                .ok()?
                .reply()
                .ok()?
                .value;
            Some(FrontApp {
                pid: i32::try_from(pid).ok()?,
                name: app_name(&class)?,
                bundle_id: None,
                icon: None,
            })
        }))
    })
    .flatten()
}

pub(super) fn app_name(class: &[u8]) -> Option<String> {
    let mut parts = class
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned());
    let instance = parts.next()?;
    Some(parts.next().unwrap_or(instance))
}

fn is_running(pid: i32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn update_front_app(app: &AppHandle) {
    let mut current = current_front_app();
    let state = app.state::<State>();
    let known = state.registry.lock().unwrap().front_app.clone();
    if let Some(front) = current.as_mut() {
        front.icon = match known {
            Some(known) if known.pid == front.pid => known.icon,
            _ => u32::try_from(front.pid)
                .ok()
                .and_then(crate::workspace::icon_of_pid),
        };
    }
    let snapshots = {
        let mut registry = state.registry.lock().unwrap();
        let next = front_app::shown_after(
            &registry.front_app,
            current,
            std::process::id() as i32,
            is_running,
        );
        if registry.front_app == next {
            return;
        }
        registry.set_front_app(next)
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

#[cfg(feature = "desktop-tests")]
fn split_for_tests(outputs: &mut Vec<(String, Bounds, bool)>) {
    if std::env::var_os("NIMBLE_TEST_X11_SPLIT").is_none() {
        return;
    }
    let Some((_, bounds, _)) = outputs.first().cloned() else {
        return;
    };
    let half = bounds.height / 2;
    *outputs = vec![
        (
            "TEST-TOP".into(),
            Bounds {
                height: half,
                ..bounds
            },
            true,
        ),
        (
            "TEST-BOTTOM".into(),
            Bounds {
                y: bounds.y + half,
                height: bounds.height - half,
                ..bounds
            },
            false,
        ),
    ];
}

fn fullscreen_windows(x: &Connected) -> Vec<Bounds> {
    use x11rb::protocol::xproto::MapState;
    let conn = &x.conn;
    let clients: Vec<u32> = conn
        .get_property(
            false,
            x.root,
            x.atoms._NET_CLIENT_LIST,
            AtomEnum::WINDOW,
            0,
            4096,
        )
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(Iterator::collect))
        .unwrap_or_default();
    clients
        .into_iter()
        .filter_map(|window| {
            let states: Vec<u32> = conn
                .get_property(false, window, x.atoms._NET_WM_STATE, AtomEnum::ATOM, 0, 32)
                .ok()?
                .reply()
                .ok()?
                .value32()?
                .collect();
            if !states.contains(&x.atoms._NET_WM_STATE_FULLSCREEN)
                || states.contains(&x.atoms._NET_WM_STATE_HIDDEN)
            {
                return None;
            }
            let shown = conn.get_window_attributes(window).ok()?.reply().ok()?;
            if shown.map_state != MapState::VIEWABLE {
                return None;
            }
            window_bounds(x, window)
        })
        .collect()
}

fn window_bounds(x: &Connected, window: u32) -> Option<Bounds> {
    let geometry = x.conn.get_geometry(window).ok()?.reply().ok()?;
    let origin = x
        .conn
        .translate_coordinates(window, x.root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    Some(Bounds {
        x: i32::from(origin.dst_x),
        y: i32::from(origin.dst_y),
        width: i32::from(geometry.width),
        height: i32::from(geometry.height),
    })
}

fn active_display() -> Option<String> {
    let active = active_window()?;
    let window = with_connection(|x| Some(window_bounds(x, active))).flatten()?;
    read_x11()?
        .outputs
        .into_iter()
        .find(|(_, bounds, _)| covers(*bounds, window))
        .map(|(id, _, _)| id)
}

pub(super) fn has_fullscreen(display: Bounds, windows: &[Bounds]) -> bool {
    windows.iter().any(|window| covers(display, *window))
}

pub(super) fn covers(display: Bounds, window: Bounds) -> bool {
    let (cx, cy) = (window.x + window.width / 2, window.y + window.height / 2);
    cx >= display.x && cx < display.right() && cy >= display.y && cy < display.bottom()
}

fn measure(scale: f64) -> Option<(Vec<DisplayArea>, Measured)> {
    let measured = read_x11()?;
    let (_, height) = measured.desktop;
    let areas = measured
        .outputs
        .iter()
        .map(|(id, bounds, primary)| DisplayArea {
            id: id.clone(),
            name: id.clone(),
            full: to_frame(*bounds, height, scale),
            visible: to_frame(
                visible_area(*bounds, measured.desktop, &measured.struts),
                height,
                scale,
            ),
            notch_height: 0.0,
            notch_left: 0.0,
            notch_right: 0.0,
            primary: *primary,
            full_screen: has_fullscreen(*bounds, &measured.fullscreen),
        })
        .collect();
    Some((areas, measured))
}

struct X11<'a> {
    app: &'a AppHandle,
    scale: f64,
    desktop_height: i32,
}

fn xid(window: &WebviewWindow) -> Option<u32> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

fn set_strut(window: &WebviewWindow, strut: Option<[u32; 12]>) {
    let Some(xid) = xid(window) else {
        return;
    };
    with_connection(|x| {
        match strut {
            Some(strut) => {
                x.conn
                    .change_property32(
                        PropMode::REPLACE,
                        xid,
                        x.atoms._NET_WM_STRUT_PARTIAL,
                        x.atoms.CARDINAL,
                        &strut,
                    )
                    .ok()?;
                x.conn
                    .change_property32(
                        PropMode::REPLACE,
                        xid,
                        x.atoms._NET_WM_STRUT,
                        x.atoms.CARDINAL,
                        &strut[..4],
                    )
                    .ok()?;
            }
            None => {
                x.conn
                    .delete_property(xid, x.atoms._NET_WM_STRUT_PARTIAL)
                    .ok()?;
                x.conn.delete_property(xid, x.atoms._NET_WM_STRUT).ok()?;
            }
        }
        x.conn.flush().ok()
    });
}

impl BarWindows for X11<'_> {
    type Window = Bar;

    fn displays(&mut self) -> (Vec<DisplayArea>, f64) {
        match measure(self.scale) {
            Some((areas, measured)) => {
                self.desktop_height = measured.desktop.1;
                (areas, f64::from(measured.desktop.1) / self.scale)
            }
            None => (Vec::new(), 0.0),
        }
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
        .resizable(true)
        .theme(crate::appearance::native_theme(self.app))
        .skip_taskbar(true)
        .focused(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()
        .ok()?;
        if let Ok(gtk_window) = window.gtk_window() {
            use gtk::prelude::GtkWindowExt;
            gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
            gtk_window.set_accept_focus(false);
            gtk_window.set_focus_on_map(false);
        }
        Some(Bar {
            window,
            frame: None,
            shown: false,
            strut: None,
            closed: None,
            visible: None,
            shadow_room: 0.0,
            desktop_height: self.desktop_height,
            scale: self.scale,
            wing_limit: None,
            wing_width: None,
            want: None,
            layout: layout::Layout::Full,
            bench_expanded: false,
            notice_expanded: false,
            tab: None,
        })
    }

    fn place(&mut self, bar: &mut Bar, frame: Frame) {
        bar.desktop_height = self.desktop_height;
        bar.scale = self.scale;
        move_bar(bar, frame);
    }

    fn hide(&mut self, bar: &mut Bar, _animate: bool) {
        if bar.shown {
            let _ = bar.window.hide();
            bar.shown = false;
        }
    }

    fn destroy(&mut self, bar: &Bar) -> bool {
        bar.window.destroy().is_ok()
    }

    fn set_level(&mut self, _bar: &Bar, _level: Level) {}

    fn take_keyboard(&mut self, bar: &Bar) -> bool {
        take_keyboard(bar)
    }

    fn watch_pointer(&mut self, _watch: bool) {}

    fn watch_click_away(&mut self, _label: &str) {}

    fn stop_click_away(&mut self, _label: &str) -> bool {
        false
    }

    fn set_click_through(&mut self, bar: &Bar, through: bool) {
        let _ = bar.window.set_ignore_cursor_events(through);
    }
}

fn move_bar(bar: &mut Bar, frame: Frame) {
    let bounds = clamp_to(
        to_bounds(frame, bar.desktop_height, bar.scale),
        bar.visible
            .map(|visible| to_bounds(visible, bar.desktop_height, bar.scale))
            .and_then(|visible| {
                bar.closed
                    .map(|closed| to_bounds(closed, bar.desktop_height, bar.scale))
                    .map(|closed| union(visible, closed))
            }),
    );
    if bar.frame != Some(frame) {
        let _ = bar.window.set_size(tauri::PhysicalSize::new(
            bounds.width.max(1) as u32,
            bounds.height.max(1) as u32,
        ));
        let _ = bar
            .window
            .set_position(tauri::PhysicalPosition::new(bounds.x, bounds.y));
        bar.frame = Some(frame);
    }
    if !bar.shown {
        let _ = bar.window.show();
        bar.shown = true;
    }
    let hits = hits(bar, frame, bounds);
    bar.want = Some((bounds, hits));
    sync_native(bar);
}

fn resting(bar: &Bar) -> Option<Frame> {
    let closed = bar.closed?;
    Some(if bar.bench_expanded || bar.notice_expanded {
        layout::bench_frame(closed, bar.layout, bar.wing_limit)
    } else {
        closed
    })
}

fn hits(bar: &Bar, frame: Frame, bounds: Bounds) -> Vec<Bounds> {
    let Some(closed) = bar.closed.filter(|_| resting(bar) == Some(frame)) else {
        return vec![Bounds {
            x: 0,
            y: 0,
            ..bounds
        }];
    };
    let closed_height = (closed.height * bar.scale).round() as i32;
    let row = clickable_height(closed_height, bar.shadow_room, bar.scale);
    if let Some(tab) = bar.tab.filter(|_| bar.layout == layout::Layout::NotchTab) {
        return tab_hits(bounds, row, tab, bar.bench_expanded, bar.scale);
    }
    resting_hits(bounds, row, bar.bench_expanded, bar.scale)
}

pub(super) fn resting_hits(window: Bounds, row: i32, bench: bool, scale: f64) -> Vec<Bounds> {
    let row = row.clamp(0, window.height);
    let mut hits = vec![Bounds {
        x: 0,
        y: 0,
        width: window.width,
        height: row,
    }];
    if bench && window.height > row {
        let card = layout::BENCH_MIN_WIDTH + 2.0 * super::placement::SHADOW_MARGIN;
        let width = ((card * scale).round() as i32).min(window.width);
        hits.push(Bounds {
            x: (window.width - width) / 2,
            y: row,
            width,
            height: window.height - row,
        });
    }
    hits
}

pub(super) fn tab_hits(
    window: Bounds,
    row: i32,
    (left, width, height): (f64, f64, f64),
    bench: bool,
    scale: f64,
) -> Vec<Bounds> {
    let px = |value: f64| (value * scale).round() as i32;
    let mut hits = resting_hits(window, row, bench, scale);
    let start = px(left).clamp(0, window.width);
    hits[0] = Bounds {
        x: start,
        y: 0,
        width: px(left + width).clamp(start, window.width) - start,
        height: px(height).clamp(0, hits[0].height),
    };
    hits
}

fn union(a: Bounds, b: Bounds) -> Bounds {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Bounds {
        x,
        y,
        width: a.right().max(b.right()) - x,
        height: a.bottom().max(b.bottom()) - y,
    }
}

pub(super) fn clamp_to(bounds: Bounds, area: Option<Bounds>) -> Bounds {
    let Some(area) = area else {
        return bounds;
    };
    let width = bounds.width.min(area.width);
    let height = bounds.height.min(area.height);
    Bounds {
        x: bounds.x.clamp(area.x, area.right() - width),
        y: bounds.y.clamp(area.y, area.bottom() - height),
        width,
        height,
    }
}

fn sync_native(bar: &Bar) {
    use x11rb::protocol::xproto::ConfigureWindowAux;
    if !bar.shown {
        return;
    }
    let (Some(xid), Some((bounds, hits))) = (xid(&bar.window), &bar.want) else {
        return;
    };
    let strut = bar.strut;
    let placed = with_connection(|x| {
        let conn = &x.conn;
        let geometry = conn.get_geometry(xid).ok()?.reply().ok()?;
        let origin = conn
            .translate_coordinates(xid, x.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let actual = Bounds {
            x: i32::from(origin.dst_x),
            y: i32::from(origin.dst_y),
            width: i32::from(geometry.width),
            height: i32::from(geometry.height),
        };
        if actual != *bounds {
            conn.configure_window(
                xid,
                &ConfigureWindowAux::new()
                    .x(bounds.x)
                    .y(bounds.y)
                    .width(bounds.width.max(1) as u32)
                    .height(bounds.height.max(1) as u32),
            )
            .ok()?;
        }
        let current: Vec<u32> = conn
            .get_property(
                false,
                xid,
                x.atoms._NET_WM_STRUT_PARTIAL,
                AtomEnum::CARDINAL,
                0,
                12,
            )
            .ok()?
            .reply()
            .ok()?
            .value32()
            .map(Iterator::collect)
            .unwrap_or_default();
        let strut_holds = match strut {
            Some(strut) => current == strut,
            None => current.is_empty(),
        };
        conn.flush().ok()?;
        Some(strut_holds)
    });
    if placed == Some(false) {
        set_strut(&bar.window, strut);
    }
    set_input_region(&bar.window, hits);
}

pub(super) fn clickable_height(height: i32, room: f64, scale: f64) -> i32 {
    (height - (room * scale).round() as i32).clamp(0, height.max(0))
}

fn set_input_region(window: &WebviewWindow, hits: &[Bounds]) {
    use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
    use x11rb::protocol::xproto::{ClipOrdering, Rectangle};
    let Some(xid) = xid(window) else {
        return;
    };
    let size = |value: i32| u16::try_from(value.max(0)).unwrap_or(u16::MAX);
    let place = |value: i32| i16::try_from(value).unwrap_or(i16::MAX);
    let rectangles: Vec<Rectangle> = hits
        .iter()
        .map(|hit| Rectangle {
            x: place(hit.x),
            y: place(hit.y),
            width: size(hit.width),
            height: size(hit.height),
        })
        .collect();
    with_connection(|x| {
        x.conn
            .shape_rectangles(
                SO::SET,
                SK::INPUT,
                ClipOrdering::UNSORTED,
                xid,
                0,
                0,
                &rectangles,
            )
            .ok()?;
        x.conn.flush().ok()
    });
}

fn active_window() -> Option<u32> {
    with_connection(|x| {
        Some(
            x.conn
                .get_property(
                    false,
                    x.root,
                    x.atoms._NET_ACTIVE_WINDOW,
                    AtomEnum::WINDOW,
                    0,
                    1,
                )
                .ok()?
                .reply()
                .ok()?
                .value32()?
                .next(),
        )
    })
    .flatten()
    .filter(|window| *window != 0)
}

fn take_keyboard(bar: &Bar) -> bool {
    if let Ok(gtk_window) = bar.window.gtk_window() {
        use gtk::prelude::GtkWindowExt;
        gtk_window.set_accept_focus(true);
    }
    let _ = bar.window.set_focus();
    let Some(xid) = xid(&bar.window) else {
        return false;
    };
    with_connection(|x| {
        use x11rb::protocol::xproto::InputFocus;
        x.conn
            .set_input_focus(InputFocus::PARENT, xid, CURRENT_TIME)
            .ok()?;
        x.conn.flush().ok()
    })
    .is_some()
}

fn stop_accepting_focus(window: &WebviewWindow) {
    if let Ok(gtk_window) = window.gtk_window() {
        use gtk::prelude::GtkWindowExt;
        gtk_window.set_accept_focus(false);
    }
}

fn return_focus(window: &WebviewWindow, to: Option<u32>) {
    stop_accepting_focus(window);
    let Some(to) = to else {
        return;
    };
    with_connection(|x| {
        use x11rb::protocol::xproto::{ClientMessageEvent, EventMask, InputFocus};
        let event = ClientMessageEvent::new(
            32,
            to,
            x.atoms._NET_ACTIVE_WINDOW,
            [2, CURRENT_TIME, 0, 0, 0],
        );
        x.conn
            .send_event(
                false,
                x.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .ok()?;
        x.conn
            .set_input_focus(InputFocus::PARENT, to, CURRENT_TIME)
            .ok()?;
        x.conn.flush().ok()
    });
}

fn reconcile(app: &AppHandle) {
    let (enabled, saved, ai_configured, closed, mut previous) = desktop(|desktop| {
        (
            desktop.enabled,
            desktop.settings.clone(),
            desktop.ai_configured,
            desktop.closed.clone(),
            std::mem::take(&mut desktop.bars),
        )
    });
    let scale = scale(app);
    let mut backend = X11 {
        app,
        scale,
        desktop_height: 0,
    };
    let mut next = BTreeMap::new();
    let mut left_over = BTreeMap::new();
    if enabled {
        let screens = screens::bars(&mut backend, &saved, ai_configured, |_, _, _| None);
        let desktop_height = backend.desktop_height;
        let full_bounds: Vec<(String, Bounds)> = screens
            .iter()
            .map(|screen| {
                (
                    screen.display.id.clone(),
                    to_bounds(screen.full, desktop_height, scale),
                )
            })
            .collect();
        let desktop_width = full_bounds
            .iter()
            .map(|(_, bounds)| bounds.right())
            .max()
            .unwrap_or(0);
        for Screen {
            display,
            full,
            frame,
            visible,
            wing_limit,
            reservation,
            full_screen,
            ..
        } in screens
        {
            let label = label_for(&display);
            if closed.contains(&label) {
                continue;
            }
            let shown = !full_screen;
            let full = to_bounds(full, desktop_height, scale);
            let others: Vec<Bounds> = full_bounds
                .iter()
                .filter(|(id, _)| *id != display.id)
                .map(|(_, bounds)| *bounds)
                .collect();
            let (strut, rest) = strut_for(
                full,
                &others,
                (desktop_width, desktop_height),
                scale_reservation(reservation, scale),
            );
            let entry: &mut Reservation = left_over.entry(display.id.clone()).or_default();
            *entry = combine(*entry, rest);
            let wing = wing_limit.and_then(|_| {
                let registry = app.state::<State>();
                let registry = registry.registry.lock().unwrap();
                let prior = registry.panels.get(&label);
                let existing = prior.and_then(|panel| panel.wing);
                if !shown || prior.is_some_and(|panel| panel.shown) && existing.is_some() {
                    existing
                } else {
                    Some(Presentation {
                        id: WING_PRESENTATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                            + 1,
                        appeared: false,
                    })
                }
            });
            let panel_state = PanelState {
                display,
                shown,
                reservation,
                wing,
            };
            let previous_state = app
                .state::<State>()
                .registry
                .lock()
                .unwrap()
                .panels
                .insert(label.clone(), panel_state.clone());
            let bar = previous.remove(&label).or_else(|| backend.create(&label));
            let Some(mut bar) = bar else {
                remove_panel_state(app, &label);
                continue;
            };
            let strut = strut.filter(|_| shown);
            if bar.strut != strut {
                bar.strut = strut;
                if bar.shown {
                    set_strut(&bar.window, strut);
                }
            }
            if wing_limit.is_none() {
                bar.wing_width = None;
            }
            bar.wing_limit = wing_limit;
            bar.layout = layout::Layout::from_name(panel_state.display.layout)
                .unwrap_or(layout::Layout::Full);
            let frame = wing_limit.map_or(frame, |limit| {
                layout::fit_wing(limit, bar.wing_width.unwrap_or(1.0))
            });
            let geometry_changed = bar.closed != Some(frame) || bar.visible != Some(visible);
            bar.closed = Some(frame);
            bar.visible = Some(visible);
            bar.shadow_room = if bar.layout == layout::Layout::Capsules {
                layout::SHADOW_BELOW
            } else {
                0.0
            };
            let open = app
                .state::<State>()
                .registry
                .lock()
                .unwrap()
                .details
                .get(&label)
                .is_some();
            if open && (geometry_changed || !shown) {
                forget_detail(app, &label);
                end_keyboard(app, &bar, &label);
                emit_snapshot(app, &label);
            } else if open {
                next.insert(label, bar);
                continue;
            }
            let frame = resting(&bar).unwrap_or(frame);
            super::window::show_or_hide(&mut backend, &mut bar, shown, frame, false);
            panel_state.notify_after_reconcile(
                previous_state.as_ref(),
                false,
                false,
                false,
                || emit_snapshot(app, &label),
                || {
                    system::send_current(app, &label);
                    ai_usage::send_current(app, &label);
                },
            );
            next.insert(label, bar);
        }
    }
    for (label, mut bar) in previous {
        if forget_detail(app, &label) {
            end_keyboard(app, &bar, &label);
        }
        remove_panel_state(app, &label);
        set_strut(&bar.window, None);
        backend.hide(&mut bar, false);
        let _ = app.emit_to(&label, PARKED, ());
        backend.destroy(&bar);
    }
    desktop(|desktop| desktop.bars = next);
    update_reservations(app, left_over);
}

static RETURN_TO: Mutex<BTreeMap<String, Option<u32>>> = Mutex::new(BTreeMap::new());
static FITTED: Mutex<BTreeMap<PanelId, f64>> = Mutex::new(BTreeMap::new());

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    run: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(run());
    })
    .map_err(|error| error.to_string())?;
    receiver
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "The Workspace bar did not answer.".to_owned())
}

fn hold_keyboard(bar: &Bar, label: &str, carried: Option<Option<u32>>) -> bool {
    let active = active_window();
    let ours = active.is_some_and(is_nimble_window);
    let before = return_target(carried, active, ours);
    let mut held = lock(&RETURN_TO);
    if !take_keyboard(bar) {
        return false;
    }
    held.entry(label.to_owned()).or_insert(before);
    true
}

pub(super) fn return_target(
    carried: Option<Option<u32>>,
    active: Option<u32>,
    active_is_nimble: bool,
) -> Option<u32> {
    carried.unwrap_or_else(|| active.filter(|_| !active_is_nimble))
}

fn is_nimble_window(window: u32) -> bool {
    with_connection(|x| {
        Some(
            x.conn
                .get_property(false, window, x.atoms._NET_WM_PID, AtomEnum::CARDINAL, 0, 1)
                .ok()?
                .reply()
                .ok()?
                .value32()
                .and_then(|mut values| values.next())
                == Some(std::process::id()),
        )
    })
    .unwrap_or(false)
}

fn end_keyboard(app: &AppHandle, bar: &Bar, label: &str) {
    let held = lock(&RETURN_TO).remove(label);
    if let Some(to) = held {
        return_focus(&bar.window, to);
    }
    let _ = app.emit_to(label, super::RESIGNED_EVENT, ());
}

fn workspace_rows(registry: &super::registry::Registry) -> usize {
    registry
        .workspaces
        .rows
        .iter()
        .map(|row| row.display_id.as_deref())
        .collect::<BTreeSet<_>>()
        .len()
}

pub(super) fn open_detail(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || show_detail(&handle, &label, id, hover))?
}

fn show_detail(app: &AppHandle, label: &str, id: PanelId, hover: bool) -> Result<(), String> {
    let state = app.state::<State>();
    let (layout, session, rows) = {
        let registry = state.registry.lock().unwrap();
        let panel = registry
            .panels
            .get(label)
            .filter(|panel| panel.interactive())
            .ok_or("This window has no visible Workspace bar.")?;
        if id == PanelId::Overview && !registry.workspaces.managing {
            return Err("Window management is off.".into());
        }
        if id == PanelId::AiUsage && !ai_usage::shows_widget(&panel.display) {
            return Err("Turn on the AI usage widget on the Bar page first.".into());
        }
        (
            layout::Layout::from_name(panel.display.layout).unwrap_or(layout::Layout::Full),
            registry.revision + 1,
            workspace_rows(&registry),
        )
    };
    let others: Vec<String> = lock(&RETURN_TO)
        .keys()
        .filter(|owner| *owner != label)
        .cloned()
        .collect();
    let mut carried = None;
    for other in others {
        if let Some(to) = lock(&RETURN_TO).remove(&other) {
            carried = carried.or(Some(to));
            desktop(|desktop| {
                if let Some(bar) = desktop.bars.get(&other) {
                    stop_accepting_focus(&bar.window);
                }
            });
        }
        close_detail(app, &other);
    }
    let fitted = lock(&FITTED).get(&id).copied();
    let detail = desktop(|desktop| {
        let bar = desktop.bars.get_mut(label)?;
        let (frame, detail) = super::placement::detail_frame(
            bar.closed?,
            bar.visible?,
            layout,
            id,
            session,
            rows,
            fitted,
        );
        if !hover && !hold_keyboard(bar, label, carried) {
            return None;
        }
        move_bar(bar, frame);
        Some(detail)
    })
    .ok_or("The Workspace bar could not take the keyboard.")?;
    commit_detail(&state.registry, label, detail, |_| {});
    refresh_system_detail(app);
    if id.is_system() {
        system::catch_up_panel(app, label);
    }
    if id == PanelId::AiUsage {
        ai_usage::catch_up_panel(app, label);
    }
    emit_snapshot(app, label);
    crate::manager::bar_changed();
    Ok(())
}

pub(super) fn pin_detail(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let open = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .details
            .get(&label)
            .is_some();
        if !open || lock(&RETURN_TO).contains_key(&label) {
            return;
        }
        desktop(|desktop| {
            if let Some(bar) = desktop.bars.get(&label) {
                hold_keyboard(bar, &label, None);
            }
        });
    })
}

pub(super) fn expand(
    app: &AppHandle,
    label: &str,
    expansion: Expansion,
    expanded: bool,
) -> Result<(), String> {
    change_resting(app, label, move |bar| match expansion {
        Expansion::Bench => bar.bench_expanded = expanded,
        Expansion::Notice => bar.notice_expanded = expanded,
    })
}

pub(super) fn place_tab(app: &AppHandle, label: &str, tab: (f64, f64, f64)) -> Result<(), String> {
    let (left, width, height) = tab;
    if ![left, width, height].iter().all(|value| value.is_finite()) || width <= 0.0 {
        return Err("The tab must have a size.".into());
    }
    change_resting(app, label, move |bar| bar.tab = Some(tab))
}

fn change_resting(
    app: &AppHandle,
    label: &str,
    change: impl FnOnce(&mut Bar) + Send + 'static,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let detail_open = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .details
            .get(&label)
            .is_some();
        desktop(|desktop| {
            let Some(bar) = desktop.bars.get_mut(&label) else {
                return;
            };
            change(bar);
            if !detail_open
                && bar.shown
                && let Some(frame) = resting(bar)
            {
                move_bar(bar, frame);
            }
        });
    })
}

pub(super) fn announce_layout(app: &AppHandle, change: crate::tiling::LayoutChange) {
    let labels = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .layout_notice_targets(&change.display);
    let notice = desktop(|desktop| LayoutNotice::new(change, &desktop.settings.layout_notice));
    let Some(notice) = notice else {
        return;
    };
    for label in labels {
        let _ = app.emit_to(label, LAYOUT_CHANGED, notice.clone());
    }
}

pub(super) fn fit_detail(
    app: &AppHandle,
    label: &str,
    session: u64,
    height: f64,
) -> Result<(), String> {
    if !height.is_finite() {
        return Err("The panel height must be a number.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let state = handle.state::<State>();
        let (layout, open, rows) = {
            let registry = state.registry.lock().unwrap();
            let (Some(open), Some(panel)) = (
                registry.details.get_session(&label, session).cloned(),
                registry.panels.get(&label),
            ) else {
                return;
            };
            (
                layout::Layout::from_name(panel.display.layout).unwrap_or(layout::Layout::Full),
                open,
                workspace_rows(&registry),
            )
        };
        if open.id == PanelId::Overview {
            return;
        }
        lock(&FITTED).insert(open.id, height);
        let detail = desktop(|desktop| {
            let bar = desktop.bars.get_mut(&label)?;
            let (frame, detail) = super::placement::detail_frame(
                bar.closed?,
                bar.visible?,
                layout,
                open.id,
                open.session,
                rows,
                Some(height),
            );
            if detail == open {
                return None;
            }
            move_bar(bar, frame);
            Some(detail)
        });
        if let Some(detail) = detail {
            commit_detail(&state.registry, &label, detail, |_| {});
            emit_snapshot(&handle, &label);
        }
    })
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

fn forget_detail(app: &AppHandle, label: &str) -> bool {
    let closed = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .close(label);
    if closed {
        refresh_system_detail(app);
    }
    closed
}

fn close_detail(app: &AppHandle, label: &str) {
    let closed = forget_detail(app, label);
    desktop(|desktop| {
        if let Some(bar) = desktop.bars.get_mut(label) {
            if closed
                && bar.shown
                && let Some(frame) = resting(bar)
            {
                move_bar(bar, frame);
            }
            end_keyboard(app, bar, label);
        }
    });
    if closed {
        emit_snapshot(app, label);
    }
}

pub(super) fn close_detail_command(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        if super::session::snapshot(&handle, &label).is_none() {
            return Err("This window has no Workspace bar.".to_owned());
        }
        close_detail(&handle, &label);
        Ok(())
    })?
}

pub(super) fn release(app: &AppHandle, label: &str) {
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || close_detail(&handle, &label));
}

fn watch_clicks(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("bar-x11-clicks".into())
        .spawn(move || {
            use x11rb::protocol::Event;
            use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
            let Ok(display) = std::env::var("DISPLAY") else {
                return;
            };
            let Ok((conn, screen)) = RustConnection::connect(Some(&display)) else {
                return;
            };
            let Some(root) = conn.setup().roots.get(screen).map(|screen| screen.root) else {
                return;
            };
            let supported = conn
                .xinput_xi_query_version(2, 1)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .is_some_and(|version| (version.major_version, version.minor_version) >= (2, 1));
            let selected = supported
                && conn
                    .xinput_xi_select_events(
                        root,
                        &[EventMask {
                            deviceid: u16::from(Device::ALL_MASTER),
                            mask: vec![XIEventMask::RAW_BUTTON_PRESS],
                        }],
                    )
                    .ok()
                    .and_then(|cookie| cookie.check().ok())
                    .is_some();
            if !selected {
                return;
            }
            while let Ok(event) = conn.wait_for_event() {
                if !matches!(event, Event::XinputRawButtonPress(_)) || lock(&RETURN_TO).is_empty() {
                    continue;
                }
                let Some(pointer) = conn
                    .query_pointer(root)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                else {
                    continue;
                };
                let point = (i32::from(pointer.root_x), i32::from(pointer.root_y));
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || close_if_outside(&handle, point));
            }
        });
}

fn close_if_outside(app: &AppHandle, point: (i32, i32)) {
    let held: Vec<String> = lock(&RETURN_TO).keys().cloned().collect();
    let outside: Vec<String> = desktop(|desktop| {
        held.into_iter()
            .filter(|label| {
                desktop
                    .bars
                    .get(label)
                    .and_then(|bar| bar.want.as_ref())
                    .is_none_or(|(bounds, _)| !contains(*bounds, point))
            })
            .collect()
    });
    for label in outside {
        lock(&RETURN_TO).insert(label.clone(), None);
        close_detail(app, &label);
    }
}

pub(super) fn contains(bounds: Bounds, (x, y): (i32, i32)) -> bool {
    x >= bounds.x && x < bounds.right() && y >= bounds.y && y < bounds.bottom()
}

pub(super) fn on_blur(app: &AppHandle, label: &str) {
    let Some(saved) = lock(&RETURN_TO).get(label).copied() else {
        return;
    };
    let active = active_window();
    if active.is_none() || active == saved || active.is_some_and(is_nimble_window) {
        return;
    }
    lock(&RETURN_TO).insert(label.to_owned(), None);
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || close_detail(&handle, &label));
}

pub(super) fn wing_update(
    app: &AppHandle,
    label: &str,
    id: u64,
    width: Option<f64>,
) -> Result<(), String> {
    let Some(width) = width else {
        return Ok(());
    };
    if !width.is_finite() || width <= 0.0 {
        return Err("The Workspace bar width must be positive.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let state = handle.state::<State>();
        let detail_open = {
            let registry = state.registry.lock().unwrap();
            let current = registry
                .panels
                .get(&label)
                .is_some_and(|panel| panel.shown && panel.wing.is_some_and(|wing| wing.id == id));
            if !current {
                return;
            }
            registry.details.get(&label).is_some()
        };
        desktop(|desktop| {
            let Some(bar) = desktop.bars.get_mut(&label) else {
                return;
            };
            let Some(limit) = bar.wing_limit else {
                return;
            };
            let frame = layout::fit_wing(limit, width);
            bar.wing_width = Some(frame.width);
            bar.closed = Some(frame);
            if !detail_open && let Some(frame) = resting(bar) {
                move_bar(bar, frame);
            }
        });
        let appeared = state
            .registry
            .lock()
            .unwrap()
            .panels
            .get_mut(&label)
            .and_then(|panel| panel.wing.as_mut())
            .is_some_and(|wing| !std::mem::replace(&mut wing.appeared, true));
        if appeared {
            emit_snapshot(&handle, &label);
        }
    })
}

pub(super) fn focus(app: &AppHandle, choose_layout: bool) -> Result<(), String> {
    let handle = app.clone();
    let wanted = active_display();
    let target = on_main(app, move || {
        let target = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .keyboard_target(wanted.as_deref())?;
        desktop(|desktop| {
            let bar = desktop.bars.get(&target)?;
            hold_keyboard(bar, &target, None).then_some(target)
        })
    })?;
    let label = target.ok_or("No Workspace bar is showing.")?;
    app.emit_to(label, super::FOCUS_EVENT, choose_layout.then_some("layout"))
        .map_err(|error| error.to_string())
}

#[cfg(feature = "desktop-tests")]
pub(super) fn probe_panels(app: &AppHandle) -> serde_json::Value {
    type Native = (Option<[u32; 12]>, Option<(Bounds, Vec<Bounds>)>);
    let native: BTreeMap<String, Native> = desktop(|desktop| {
        desktop
            .bars
            .iter()
            .map(|(label, bar)| (label.clone(), (bar.strut, bar.want.clone())))
            .collect()
    });
    let edges = |bounds: Bounds| [bounds.x, bounds.y, bounds.right(), bounds.bottom()];
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panels: Vec<_> = registry
        .panels
        .iter()
        .map(|(label, panel)| {
            let (strut, want) = native.get(label).cloned().unwrap_or_default();
            let hits: Vec<_> = want
                .iter()
                .flat_map(|(window, hits)| {
                    hits.iter().map(|hit| {
                        edges(Bounds {
                            x: window.x + hit.x,
                            y: window.y + hit.y,
                            ..*hit
                        })
                    })
                })
                .collect();
            serde_json::json!({
                "label": label,
                "displayId": panel.display.id,
                "primary": panel.display.primary,
                "layout": panel.display.layout,
                "shown": panel.shown,
                "panel": registry.details.get(label).map(|detail| detail.id),
                "window": want.as_ref().map(|(window, _)| edges(*window)),
                "hits": hits,
                "overview": registry
                    .details
                    .get(label)
                    .and_then(|detail| detail.overview.as_ref())
                    .map(|overview| overview.displays.len()),
                "strut": strut,
                "tilingTop": reservation(&panel.display.id).and_then(|rest| rest.top),
            })
        })
        .collect();
    serde_json::json!({
        "visible": super::registry::has_visible_panels(),
        "workspaces": registry.workspaces.rows,
        "panels": panels,
    })
}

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

pub(super) fn emit_snapshot(app: &AppHandle, label: &str) {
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

fn remove_panel_state(app: &AppHandle, label: &str) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .panels
        .remove(label)
        .is_some()
}

fn update_reservations(app: &AppHandle, left_over: BTreeMap<String, Reservation>) {
    let state = app.state::<State>();
    let ((_, visible), ai_widget_visible) = {
        let registry = state.registry.lock().unwrap();
        (
            reservations(&registry.panels),
            registry.has_visible_ai_widget(),
        )
    };
    {
        let mut current = RESERVATIONS.write().unwrap();
        if *current != left_over {
            *current = left_over;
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

pub(crate) fn showing_bench_progress(app: &AppHandle) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .showing_bench_progress()
}

pub(crate) fn publish_bench(app: &AppHandle, progress: super::bench::BenchProgress) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let snapshots = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .set_bench(progress);
        for (label, snapshot) in snapshots {
            let _ = handle.emit_to(label, STATE_CHANGED, snapshot);
        }
    });
}

pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    if !available() {
        return Vec::new();
    }
    measure(scale(app))
        .map(|(areas, _)| {
            areas
                .into_iter()
                .map(|area| (area.id, area.name, false))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn on_close(app: &AppHandle, label: &str) {
    if !label.starts_with("bar-") {
        return;
    }
    if remove_panel_state(app, label) {
        desktop(|desktop| {
            desktop.bars.remove(label);
            desktop.closed.insert(label.to_owned());
        });
    }
}

pub(super) fn close(app: &AppHandle, label: &str) {
    if !label.starts_with("bar-") {
        return;
    }
    let bar = desktop(|desktop| {
        desktop.closed.insert(label.to_owned());
        desktop.bars.remove(label)
    });
    remove_panel_state(app, label);
    if let Some(bar) = bar {
        set_strut(&bar.window, None);
        let _ = bar.window.destroy();
    }
    redraw(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Bounds = Bounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    const RIGHT: Bounds = Bounds {
        x: 1920,
        y: 0,
        width: 1280,
        height: 1024,
    };
    const BELOW: Bounds = Bounds {
        x: 0,
        y: 1080,
        width: 1920,
        height: 1080,
    };

    fn top(edge: i32) -> Reservation {
        Reservation {
            top: Some(edge),
            ..Reservation::default()
        }
    }

    #[test]
    fn frames_round_trip_between_x11_and_shared_coordinates() {
        let bar = Bounds {
            x: 1920,
            y: 0,
            width: 1280,
            height: 38,
        };
        let frame = to_frame(bar, 1080, 1.0);
        assert_eq!(frame.y, 1042.0);
        assert_eq!(to_bounds(frame, 1080, 1.0), bar);
        let scaled = to_frame(bar, 1080, 2.0);
        assert_eq!(scaled.height, 19.0);
        assert_eq!(to_bounds(scaled, 1080, 2.0), bar);
    }

    #[test]
    fn a_bar_on_the_top_edge_of_the_desktop_sets_a_strut_for_its_own_display() {
        let (strut, rest) = strut_for(RIGHT, &[LEFT], (3200, 1080), top(38));
        let strut = strut.expect("a top edge strut");
        assert_eq!(strut[2], 38);
        assert_eq!((strut[8], strut[9]), (1920, 3199));
        assert_eq!(rest, Reservation::default());
    }

    #[test]
    fn a_bar_under_another_display_leaves_the_space_to_tiling() {
        let (strut, rest) = strut_for(BELOW, &[LEFT], (1920, 2160), top(1118));
        assert!(strut.is_none());
        assert_eq!(rest, top(1118));
    }

    #[test]
    fn side_bars_reserve_only_outer_edges() {
        let left = Reservation {
            left: Some(1920 + 48),
            ..Reservation::default()
        };
        let (strut, rest) = strut_for(RIGHT, &[LEFT], (3200, 1080), left);
        assert!(strut.is_none());
        assert_eq!(rest, left);
        let right = Reservation {
            right: Some(3200 - 48),
            ..Reservation::default()
        };
        let (strut, rest) = strut_for(RIGHT, &[LEFT], (3200, 1080), right);
        assert_eq!(strut.expect("a right edge strut")[1], 48);
        assert_eq!(rest, Reservation::default());
    }

    #[test]
    fn another_panels_strut_shrinks_only_the_display_it_covers() {
        let mut panel = [0u32; 12];
        panel[3] = 40;
        panel[10] = 0;
        panel[11] = 1919;
        let left = visible_area(LEFT, (3200, 1080), &[panel]);
        assert_eq!(left.height, 1040);
        assert_eq!(visible_area(RIGHT, (3200, 1080), &[panel]), RIGHT);
    }

    #[test]
    fn clicks_pass_through_the_shadow_room_under_a_capsule_row() {
        assert_eq!(clickable_height(62, 24.0, 1.0), 38);
        assert_eq!(clickable_height(124, 24.0, 2.0), 76);
        assert_eq!(clickable_height(38, 0.0, 1.0), 38);
        assert_eq!(clickable_height(10, 24.0, 1.0), 0);
    }

    #[test]
    fn bench_progress_takes_clicks_only_on_its_card() {
        let window = Bounds {
            width: 1920,
            height: 400,
            ..LEFT
        };
        let row = Bounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 38,
        };
        assert_eq!(resting_hits(window, 38, false, 1.0), [row]);
        let hits = resting_hits(window, 38, true, 1.0);
        assert_eq!(hits[0], row);
        let card = hits[1];
        assert_eq!((card.y, card.bottom()), (38, 400));
        assert!(card.x > 0 && card.right() < 1920);
        assert_eq!(card.x, 1920 - card.right());
    }

    #[test]
    fn a_rails_workspace_tab_takes_clicks_only_where_it_is_drawn() {
        let window = Bounds {
            width: 800,
            height: 62,
            ..LEFT
        };
        let tab = |left, width| tab_hits(window, 38, (left, width, 30.0), false, 1.0);
        assert_eq!(
            tab(300.0, 200.0),
            [Bounds {
                x: 300,
                y: 0,
                width: 200,
                height: 30,
            }]
        );
        assert_eq!(tab(700.0, 400.0)[0].right(), 800);
    }

    #[test]
    fn the_front_app_is_named_by_its_window_class() {
        assert_eq!(app_name(b"firefox\0Firefox\0").as_deref(), Some("Firefox"));
        assert_eq!(app_name(b"xterm\0").as_deref(), Some("xterm"));
        assert_eq!(app_name(b""), None);
    }

    #[test]
    fn a_fullscreen_window_hides_the_bar_only_on_its_display() {
        assert!(covers(LEFT, LEFT));
        assert!(!covers(RIGHT, LEFT));
        assert!(covers(RIGHT, RIGHT));
    }

    #[test]
    fn a_fullscreen_app_keeps_its_bar_hidden_while_another_display_has_focus() {
        let fullscreen = [LEFT];
        assert!(has_fullscreen(LEFT, &fullscreen));
        assert!(!has_fullscreen(RIGHT, &fullscreen));
        assert!(has_fullscreen(RIGHT, &[LEFT, RIGHT]));
        assert!(!has_fullscreen(LEFT, &[]));
    }

    #[test]
    fn a_click_closes_a_panel_only_outside_its_bar() {
        assert!(contains(LEFT, (0, 0)));
        assert!(contains(LEFT, (1919, 1079)));
        assert!(!contains(LEFT, (1920, 10)));
        assert!(!contains(LEFT, (10, 1080)));
    }

    #[test]
    fn a_right_rail_panel_stays_on_its_display() {
        let display = Bounds {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let wide = Bounds {
            x: 822,
            y: 0,
            width: 800,
            height: 800,
        };
        let kept = clamp_to(wide, Some(display));
        assert_eq!(kept.right(), 1280);
        assert_eq!(kept.width, 800);
        let rail = Bounds {
            x: 1232,
            y: 0,
            width: 48,
            height: 800,
        };
        assert_eq!(clamp_to(rail, Some(display)), rail);
        assert_eq!(clamp_to(wide, None), wide);
    }

    #[test]
    fn a_bar_never_hands_the_keyboard_back_to_nimble() {
        assert_eq!(return_target(Some(Some(7)), Some(9), false), Some(7));
        assert_eq!(return_target(None, Some(9), false), Some(9));
        assert_eq!(return_target(None, Some(9), true), None);
        assert_eq!(return_target(Some(None), Some(9), false), None);
    }
}
