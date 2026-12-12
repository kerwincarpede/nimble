use std::{
    collections::BTreeSet,
    env, io,
    os::fd::{AsRawFd, RawFd},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use gtk::prelude::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::{AppHandle, Runtime};
use x11rb::{
    NONE,
    connection::Connection,
    cookie::Cookie,
    protocol::xproto::{GetGeometryReply, GetPropertyReply, TranslateCoordinatesReply},
    protocol::{
        Event,
        shape::{ConnectionExt as _, SK, SO},
        xproto::{
            Atom, AtomEnum, ChangeWindowAttributesAux, ClipOrdering, ConnectionExt as _, EventMask,
            Rectangle, Window,
        },
    },
    rust_connection::RustConnection,
};

use super::{Focused, HighlightSettings, HighlightState, Mark, Placement, Rect};

x11rb::atom_manager! {
    Atoms: AtomCookies {
        _NET_ACTIVE_WINDOW,
        _NET_FRAME_EXTENTS,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DIALOG,
        UTF8_STRING,
    }
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static SHAPE: Mutex<Option<RustConnection>> = Mutex::new(None);
static COMPOSITE: Mutex<Composite> = Mutex::new(Composite { known: None });

static OVERLAYS: Mutex<Overlays> = Mutex::new(Overlays {
    loaded: BTreeSet::new(),
    cut: BTreeSet::new(),
});

#[derive(Default)]
struct Overlays {
    loaded: BTreeSet<String>,
    cut: BTreeSet<String>,
}

impl Overlays {
    fn reveal(&mut self, label: &str) -> bool {
        self.loaded.contains(label) && self.cut.remove(label)
    }
}

const IDLE_WAIT: Duration = Duration::from_millis(50);
const COMPOSITE_REFRESH: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct Composite {
    known: Option<(bool, Instant)>,
}

impl Composite {
    const STALE: Duration = Duration::from_secs(5);

    fn fresh(&self, now: Instant) -> Option<bool> {
        self.known
            .filter(|(_, checked)| now.saturating_duration_since(*checked) < Self::STALE)
            .map(|(composited, _)| composited)
    }

    fn store(&mut self, composited: bool, now: Instant) {
        self.known = Some((composited, now));
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn display() -> Option<String> {
    let wayland = env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
        || env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind.eq_ignore_ascii_case("wayland"));
    let display = env::var("DISPLAY").unwrap_or_default();
    (!wayland && display.starts_with(':')).then_some(display)
}

pub(super) fn supported() -> bool {
    display().is_some()
}

pub(crate) fn composited() -> bool {
    cached_composite(&COMPOSITE, Instant::now(), query_composited)
}

fn cached_composite(cache: &Mutex<Composite>, now: Instant, query: impl FnOnce() -> bool) -> bool {
    if let Some(composited) = lock(cache).fresh(now) {
        return composited;
    }
    let composited = query();
    lock(cache).store(composited, now);
    composited
}

fn query_composited() -> bool {
    let Some(display) = display() else {
        return false;
    };
    let Ok((conn, screen)) = RustConnection::connect(Some(&display)) else {
        return false;
    };
    compositor_atom(&conn, screen)
        .is_some_and(|atom| compositor_running(&conn, atom).unwrap_or(false))
}

fn compositor_atom(conn: &RustConnection, screen: usize) -> Option<Atom> {
    let name = format!("_NET_WM_CM_S{screen}");
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|reply| reply.atom)
}

fn compositor_running(conn: &RustConnection, atom: Atom) -> Option<bool> {
    conn.get_selection_owner(atom)
        .ok()?
        .reply()
        .ok()
        .map(|reply| reply.owner != NONE)
}

pub(super) fn start<R: Runtime>(app: AppHandle<R>) {
    let Some(display) = display() else {
        return;
    };
    let mut running = lock(&RUNNING);
    if running.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *running = Some(stop.clone());
    drop(running);
    thread::spawn(move || {
        if let Err(error) = track(&app, &display, &stop) {
            eprintln!("The focus highlight stopped following X11 focus: {error}");
        }
        let replaced = {
            let mut running = lock(&RUNNING);
            match running.as_ref() {
                Some(flag) if Arc::ptr_eq(flag, &stop) => {
                    *running = None;
                    false
                }
                Some(_) => true,
                None => false,
            }
        };
        if !replaced {
            super::report(&app, None);
        }
    });
}

pub(super) fn stop() {
    if let Some(flag) = lock(&RUNNING).take() {
        flag.store(true, Ordering::SeqCst);
    }
}

pub(super) fn conceal<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    {
        let mut overlays = lock(&OVERLAYS);
        overlays.loaded.remove(window.label());
        overlays.cut.insert(window.label().to_owned());
    }
    let overlay = window.clone();
    let hide = move || {
        if let Ok(gtk) = overlay.gtk_window() {
            gtk.realize();
            sync();
            cut(&overlay, Some(&[]));
        }
    };
    if gtk::is_initialized_main_thread() {
        hide();
    } else {
        let _ = window.run_on_main_thread(hide);
    }
}

pub(super) fn loaded<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    lock(&OVERLAYS).loaded.insert(window.label().to_owned());
    if composited() {
        reveal(window);
    }
}

pub(super) fn reveal<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    if lock(&OVERLAYS).reveal(window.label()) {
        cut(window, None);
    }
}

/// Windows open on GTK's connection and are cut and stacked on others, which
/// the server ignores for a window it has yet to hear of. One that misses its
/// first cut covers the display with a blank sheet.
pub(crate) fn sync() {
    if let Some(display) = gtk::gdk::Display::default() {
        display.sync();
    }
}

pub(super) fn shape_overlay<R: Runtime>(window: &tauri::WebviewWindow<R>, state: &HighlightState) {
    lock(&OVERLAYS).cut.insert(window.label().to_owned());
    let scale = window.scale_factor().unwrap_or(1.0);
    let rectangles = state
        .rect
        .filter(|_| state.visible)
        .map(|rect| mark_rectangles(rect, &state.settings, scale))
        .unwrap_or_default();
    cut(window, Some(&rectangles));
}

pub(crate) fn xid<R: Runtime>(window: &tauri::WebviewWindow<R>) -> Option<Window> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as Window),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

/// Lets clicks through the window and leaves only `rectangles` of it
/// visible, or all of it.
pub(crate) fn cut<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
    rectangles: Option<&[(i32, i32, u32, u32)]>,
) {
    let (Some(xid), Some(display)) = (xid(window), display()) else {
        return;
    };
    let mut shared = lock(&SHAPE);
    if shared.is_none() {
        *shared = RustConnection::connect(Some(&display))
            .ok()
            .map(|(conn, _)| conn);
    }
    let Some(conn) = shared.as_ref() else {
        return;
    };
    let visible = match rectangles {
        Some(rectangles) => {
            let rectangles: Vec<Rectangle> = rectangles
                .iter()
                .map(|&(x, y, width, height)| Rectangle {
                    x: clamp_i16(x),
                    y: clamp_i16(y),
                    width: clamp_u16(width),
                    height: clamp_u16(height),
                })
                .collect();
            conn.shape_rectangles(
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                xid,
                0,
                0,
                &rectangles,
            )
        }
        None => conn.shape_mask(SO::SET, SK::BOUNDING, xid, 0, 0, NONE),
    };
    let sent = visible
        .and_then(|_| {
            conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, xid, 0, 0, &[])
        })
        .and_then(|_| conn.flush());
    if sent.is_err() {
        *shared = None;
    }
}

fn clamp_i16(value: i32) -> i16 {
    value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

fn clamp_u16(value: u32) -> u16 {
    value.min(u32::from(u16::MAX)) as u16
}

pub(crate) fn ring_rectangles(rect: Rect, thickness: f64) -> Vec<(i32, i32, u32, u32)> {
    let x = rect.x.floor() as i32;
    let y = rect.y.floor() as i32;
    let width = rect.width.ceil().max(0.0) as u32;
    let height = rect.height.ceil().max(0.0) as u32;
    let band = thickness.ceil().max(0.0) as u32;
    if width == 0 || height == 0 || band == 0 {
        return Vec::new();
    }
    if band * 2 >= width || band * 2 >= height {
        return vec![(x, y, width, height)];
    }
    let side = height - band * 2;
    let inset = band as i32;
    vec![
        (x, y, width, band),
        (x, y + height as i32 - inset, width, band),
        (x, y + inset, band, side),
        (x + width as i32 - inset, y + inset, band, side),
    ]
}

const TAB_LEFT: f64 = 14.0;
const TAB_WIDTH: f64 = 34.0;
const TAB_HEIGHT: f64 = 6.0;

fn offset(settings: &HighlightSettings) -> f64 {
    let width = f64::from(settings.width);
    match settings.placement {
        Placement::Outside => width,
        Placement::Center => width / 2.0,
        Placement::Inside => 0.0,
    }
}

pub(crate) fn mark_rectangles(
    rect: Rect,
    settings: &HighlightSettings,
    scale: f64,
) -> Vec<(i32, i32, u32, u32)> {
    if settings.mark == Mark::None {
        return Vec::new();
    }
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let out = offset(settings);
    let width = f64::from(settings.width);
    let boxed = Rect {
        x: (rect.x - out) * scale,
        y: (rect.y - out) * scale,
        width: (rect.width + out * 2.0) * scale,
        height: (rect.height + out * 2.0) * scale,
    };
    if settings.mark == Mark::Corners {
        return corner_rectangles(boxed, width * scale, scale);
    }
    let mut rectangles = ring_rectangles(boxed, width * scale);
    if settings.mark == Mark::Tag && !rectangles.is_empty() {
        let x = (rect.x - out + width + TAB_LEFT) * scale;
        let y = (rect.y - out - TAB_HEIGHT) * scale;
        rectangles.push((
            x.floor() as i32,
            y.floor() as i32,
            (TAB_WIDTH * scale).ceil() as u32,
            (TAB_HEIGHT * scale).ceil() as u32,
        ));
    }
    rectangles
}

pub(crate) fn corner_rectangles(
    boxed: Rect,
    thickness: f64,
    scale: f64,
) -> Vec<(i32, i32, u32, u32)> {
    let arm = |side: f64| (side * 0.14).clamp(12.0 * scale, 28.0 * scale).min(side);
    let (across, down) = (arm(boxed.width).ceil(), arm(boxed.height).ceil());
    let band = thickness.ceil().max(0.0);
    if boxed.width <= 0.0 || boxed.height <= 0.0 || band == 0.0 {
        return Vec::new();
    }
    let (left, top) = (boxed.x.floor(), boxed.y.floor());
    let right = (boxed.x + boxed.width).ceil();
    let bottom = (boxed.y + boxed.height).ceil();
    let r = |x: f64, y: f64, w: f64, h: f64| (x as i32, y as i32, w as u32, h as u32);
    vec![
        r(left, top, across, band),
        r(left, top, band, down),
        r(right - across, top, across, band),
        r(right - band, top, band, down),
        r(left, bottom - band, across, band),
        r(left, bottom - down, band, down),
        r(right - across, bottom - band, across, band),
        r(right - band, bottom - down, band, down),
    ]
}

#[derive(Debug, Default)]
pub(crate) struct Drag {
    last: Option<Instant>,
}

impl Drag {
    const QUIET: Duration = Duration::from_millis(250);

    pub(crate) fn moved(&mut self, now: Instant) -> Option<bool> {
        let started = self.last.is_none();
        self.last = Some(now);
        started.then_some(true)
    }

    pub(crate) fn tick(&mut self, now: Instant) -> Option<bool> {
        let last = self.last?;
        (now.duration_since(last) >= Self::QUIET).then(|| {
            self.last = None;
            false
        })
    }

    pub(crate) fn reset(&mut self) -> Option<bool> {
        self.last.take().map(|_| false)
    }

    pub(crate) fn due_in(&self, now: Instant) -> Option<Duration> {
        self.last
            .map(|last| Self::QUIET.saturating_sub(now.saturating_duration_since(last)))
    }
}

fn wait_time(drag: Option<Duration>, composite: Duration) -> Duration {
    [Some(IDLE_WAIT), drag, Some(composite)]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(IDLE_WAIT)
}

fn poll_millis(wait: Duration) -> i32 {
    let micros = wait.as_micros();
    micros.div_ceil(1000).min(i32::MAX as u128) as i32
}

fn wait_readable(fd: RawFd, wait: Duration) -> Result<()> {
    let mut target = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let polled = unsafe { libc::poll(&raw mut target, 1, poll_millis(wait)) };
    if polled < 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error.into());
        }
    }
    Ok(())
}

pub(crate) fn dialog(types: &[u32], dialog: u32) -> bool {
    types.contains(&dialog)
}

pub(crate) fn wm_class(value: &[u8]) -> String {
    let mut parts = value
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty());
    let instance = parts.next();
    let class = parts.next().or(instance).unwrap_or_default();
    String::from_utf8_lossy(class).into_owned()
}

#[derive(Debug, Default)]
struct WindowFacts {
    state: Vec<u32>,
    types: Vec<u32>,
    size: Option<(u16, u16)>,
    origin: Option<(i16, i16)>,
    extents: Vec<u32>,
    net_name: Vec<u8>,
    name: Vec<u8>,
    class: Vec<u8>,
    pid: Vec<u32>,
}

fn numbers(cookie: Option<Cookie<'_, RustConnection, GetPropertyReply>>) -> Vec<u32> {
    cookie
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(Iterator::collect))
        .unwrap_or_default()
}

fn bytes(cookie: Option<Cookie<'_, RustConnection, GetPropertyReply>>) -> Vec<u8> {
    cookie
        .and_then(|cookie| cookie.reply().ok())
        .map_or_else(Vec::new, |reply| reply.value)
}

fn describe(client: Window, facts: WindowFacts, atoms: &Atoms) -> Option<Focused> {
    if facts.state.contains(&atoms._NET_WM_STATE_HIDDEN)
        || dialog(&facts.types, atoms._NET_WM_WINDOW_TYPE_DIALOG)
    {
        return None;
    }
    let (width, height) = facts.size?;
    let (x, y) = facts.origin?;
    let [left, right, top, bottom] = <[u32; 4]>::try_from(facts.extents)
        .map(|values| values.map(|value| value.min(4096) as i32))
        .unwrap_or_default();
    let name = if facts.net_name.is_empty() {
        facts.name
    } else {
        facts.net_name
    };
    Some(Focused {
        rect: Rect {
            x: f64::from(i32::from(x) - left),
            y: f64::from(i32::from(y) - top),
            width: f64::from(i32::from(width) + left + right),
            height: f64::from(i32::from(height) + top + bottom),
        },
        app: wm_class(&facts.class),
        title: String::from_utf8_lossy(&name).into_owned(),
        full_screen: facts.state.contains(&atoms._NET_WM_STATE_FULLSCREEN),
        pid: facts.pid.first().copied().unwrap_or_default(),
        window: u64::from(client),
    })
}

struct Tracker {
    conn: RustConnection,
    root: Window,
    atoms: Atoms,
    compositor: Option<Atom>,
    composite_checked: Instant,
    active: Option<(Window, Window)>,
    last: Option<Option<Focused>>,
    drag: Drag,
}

fn track<R: Runtime>(app: &AppHandle<R>, display: &str, stop: &AtomicBool) -> Result<()> {
    let (conn, screen) = RustConnection::connect(Some(display))?;
    let root = conn.setup().roots[screen].root;
    let atoms = Atoms::new(&conn)?;
    let compositor = conn
        .intern_atom(false, format!("_NET_WM_CM_S{screen}").as_bytes())
        .ok();
    let atoms = atoms.reply()?;
    let compositor = compositor
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| reply.atom);
    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?
    .check()?;
    let mut tracker = Tracker {
        conn,
        root,
        atoms,
        compositor,
        composite_checked: Instant::now(),
        active: None,
        last: None,
        drag: Drag::default(),
    };
    tracker.refresh_composite(Instant::now());
    tracker.follow_active(app)?;
    let fd = tracker.conn.stream().as_raw_fd();
    while !stop.load(Ordering::SeqCst) {
        let now = Instant::now();
        if now.saturating_duration_since(tracker.composite_checked) >= COMPOSITE_REFRESH {
            tracker.refresh_composite(now);
        }
        if let Some(dragging) = tracker.drag.tick(now) {
            super::report_drag(app, dragging);
        }
        let mut changed = false;
        let mut refocus = false;
        let mut heard = false;
        while let Some(event) = tracker.conn.poll_for_event()? {
            heard = true;
            match event {
                Event::PropertyNotify(event)
                    if event.window == tracker.root
                        && event.atom == tracker.atoms._NET_ACTIVE_WINDOW =>
                {
                    refocus = true;
                }
                Event::PropertyNotify(event)
                    if tracker
                        .active
                        .is_some_and(|(client, _)| client == event.window)
                        && event.atom == tracker.atoms._NET_WM_STATE =>
                {
                    changed = true;
                }
                Event::ConfigureNotify(_) | Event::MapNotify(_) => changed = true,
                Event::UnmapNotify(_) | Event::DestroyNotify(_) | Event::ReparentNotify(_) => {
                    refocus = true;
                }
                _ => {}
            }
        }
        if refocus {
            tracker.follow_active(app)?;
        } else if changed {
            tracker.send(app);
        }
        if heard {
            continue;
        }
        tracker.conn.flush()?;
        let now = Instant::now();
        let composite = COMPOSITE_REFRESH
            .saturating_sub(now.saturating_duration_since(tracker.composite_checked));
        wait_readable(fd, wait_time(tracker.drag.due_in(now), composite))?;
    }
    if tracker.drag.reset().is_some() {
        super::report_drag(app, false);
    }
    tracker.unwatch();
    Ok(())
}

impl Tracker {
    fn refresh_composite(&mut self, now: Instant) {
        self.composite_checked = now;
        let composited = self
            .compositor
            .and_then(|atom| compositor_running(&self.conn, atom))
            .unwrap_or(false);
        lock(&COMPOSITE).store(composited, now);
    }

    fn values(&self, window: Window, property: Atom, kind: AtomEnum) -> Vec<u32> {
        self.conn
            .get_property(false, window, property, kind, 0, 1024)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.value32().into_iter().flatten().collect())
            .unwrap_or_default()
    }

    fn frame_of(&self, window: Window) -> Window {
        let mut current = window;
        for _ in 0..16 {
            let Some(tree) = self
                .conn
                .query_tree(current)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
            else {
                break;
            };
            if tree.parent == self.root || tree.parent == NONE {
                return current;
            }
            current = tree.parent;
        }
        current
    }

    fn unwatch(&self) {
        if let Some((client, frame)) = self.active {
            let none = ChangeWindowAttributesAux::new().event_mask(EventMask::NO_EVENT);
            let _ = self.conn.change_window_attributes(client, &none);
            if frame != client {
                let _ = self.conn.change_window_attributes(frame, &none);
            }
            let _ = self.conn.flush();
        }
    }

    fn follow_active<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<()> {
        let client = self
            .values(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
            .first()
            .copied()
            .filter(|window| *window != NONE);
        let next = client.map(|client| (client, self.frame_of(client)));
        if next != self.active {
            self.unwatch();
            if let Some((client, frame)) = next {
                let _ = self.conn.change_window_attributes(
                    client,
                    &ChangeWindowAttributesAux::new()
                        .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
                );
                if frame != client {
                    let _ = self.conn.change_window_attributes(
                        frame,
                        &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
                    );
                }
                self.conn.flush()?;
            }
            self.active = next;
            if let Some(dragging) = self.drag.reset() {
                super::report_drag(app, dragging);
            }
        }
        self.send(app);
        Ok(())
    }

    fn focused(&self) -> Option<Focused> {
        let (client, _) = self.active?;
        describe(client, self.facts(client), &self.atoms)
    }

    fn facts(&self, client: Window) -> WindowFacts {
        let conn = &self.conn;
        let property = |property: Atom, kind: Atom| {
            conn.get_property(false, client, property, kind, 0, 1024)
                .ok()
        };
        let atoms = &self.atoms;
        let state = property(atoms._NET_WM_STATE, AtomEnum::ATOM.into());
        let types = property(atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM.into());
        let size = conn.get_geometry(client).ok();
        let origin = conn.translate_coordinates(client, self.root, 0, 0).ok();
        let extents = property(atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL.into());
        let net_name = property(atoms._NET_WM_NAME, atoms.UTF8_STRING);
        let name = property(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into());
        let class = property(AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into());
        let pid = property(atoms._NET_WM_PID, AtomEnum::CARDINAL.into());
        WindowFacts {
            state: numbers(state),
            types: numbers(types),
            size: size
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply: GetGeometryReply| (reply.width, reply.height)),
            origin: origin
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply: TranslateCoordinatesReply| (reply.dst_x, reply.dst_y)),
            extents: numbers(extents),
            net_name: bytes(net_name),
            name: bytes(name),
            class: bytes(class),
            pid: numbers(pid),
        }
    }

    fn send<R: Runtime>(&mut self, app: &AppHandle<R>) {
        let focused = self.focused();
        if let (Some(Some(before)), Some(now)) = (self.last.as_ref(), focused.as_ref())
            && before.window == now.window
            && before.rect != now.rect
            && let Some(dragging) = self.drag.moved(Instant::now())
        {
            super::report_drag(app, dragging);
        }
        if self.last.as_ref() != Some(&focused) {
            self.last = Some(focused.clone());
            super::report(app, focused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn an_overlay_is_revealed_once_its_page_has_loaded() {
        let mut overlays = Overlays::default();
        overlays.cut.insert("highlight-0".into());
        assert!(!overlays.reveal("highlight-0"));
        overlays.loaded.insert("highlight-0".into());
        assert!(overlays.reveal("highlight-0"));
        assert!(!overlays.reveal("highlight-0"));
        overlays.cut.insert("highlight-0".into());
        assert!(overlays.reveal("highlight-0"));
    }

    #[test]
    fn a_ring_is_four_bands_inside_its_rectangle() {
        assert_eq!(
            ring_rectangles(rect(10.0, 20.0, 100.0, 50.0), 4.0),
            vec![
                (10, 20, 100, 4),
                (10, 66, 100, 4),
                (10, 24, 4, 42),
                (106, 24, 4, 42),
            ]
        );
    }

    #[test]
    fn a_ring_that_fills_or_has_no_width_is_one_or_no_rectangle() {
        assert_eq!(
            ring_rectangles(rect(0.0, 0.0, 6.0, 40.0), 3.0),
            vec![(0, 0, 6, 40)]
        );
        assert!(ring_rectangles(rect(0.0, 0.0, 6.0, 40.0), 0.0).is_empty());
        assert!(ring_rectangles(rect(0.0, 0.0, 0.0, 40.0), 2.0).is_empty());
    }

    fn frame(placement: Placement, mark: Mark) -> HighlightSettings {
        HighlightSettings {
            enabled: true,
            mark,
            width: 4,
            placement,
            ..HighlightSettings::default()
        }
    }

    #[test]
    fn an_outside_frame_is_cut_around_the_window_at_its_scale() {
        let window = rect(100.0, 50.0, 400.0, 300.0);
        assert_eq!(
            mark_rectangles(window, &frame(Placement::Outside, Mark::Frame), 2.0),
            vec![
                (192, 92, 816, 8),
                (192, 700, 816, 8),
                (192, 100, 8, 600),
                (1000, 100, 8, 600),
            ]
        );
        assert_eq!(
            mark_rectangles(window, &frame(Placement::Inside, Mark::Frame), 1.0)[0],
            (100, 50, 400, 4)
        );
        assert_eq!(
            mark_rectangles(window, &frame(Placement::Center, Mark::Frame), 1.0)[0],
            (98, 48, 404, 4)
        );
    }

    #[test]
    fn a_tag_adds_its_tab_and_none_cuts_everything() {
        let window = rect(100.0, 50.0, 400.0, 300.0);
        let tag = mark_rectangles(window, &frame(Placement::Outside, Mark::Tag), 1.0);
        assert_eq!(tag.len(), 5);
        assert_eq!(tag[4], (114, 40, 34, 6));
        assert!(mark_rectangles(window, &frame(Placement::Outside, Mark::None), 1.0).is_empty());
        let corners = mark_rectangles(window, &frame(Placement::Outside, Mark::Corners), 1.0);
        assert_eq!(corners.len(), 8);
        let ring = mark_rectangles(window, &frame(Placement::Outside, Mark::Frame), 1.0);
        let area = |rects: &[(i32, i32, u32, u32)]| -> u64 {
            rects.iter().map(|r| u64::from(r.2) * u64::from(r.3)).sum()
        };
        assert!(area(&corners) < area(&ring) / 4);
        assert!(corners.iter().all(|r| r.2 <= 28 && r.3 <= 28));
        assert_eq!(
            mark_rectangles(window, &frame(Placement::Outside, Mark::Aura), 1.0).len(),
            4
        );
    }

    #[test]
    fn dialogs_get_no_mark() {
        assert!(dialog(&[5, 9], 9));
        assert!(!dialog(&[5], 9));
        assert!(!dialog(&[], 9));
    }

    #[test]
    fn a_drag_starts_on_the_first_move_and_ends_after_a_quiet_spell() {
        let start = Instant::now();
        let mut drag = Drag::default();
        assert_eq!(drag.tick(start), None);
        assert_eq!(drag.moved(start), Some(true));
        assert_eq!(drag.moved(start + Duration::from_millis(100)), None);
        assert_eq!(drag.tick(start + Duration::from_millis(300)), None);
        assert_eq!(drag.tick(start + Duration::from_millis(350)), Some(false));
        assert_eq!(drag.tick(start + Duration::from_millis(900)), None);
        assert_eq!(drag.moved(start + Duration::from_secs(1)), Some(true));
        assert_eq!(drag.reset(), Some(false));
        assert_eq!(drag.reset(), None);
    }

    #[test]
    fn publishing_reads_the_compositor_once_until_it_goes_stale() {
        let cache = Mutex::new(Composite { known: None });
        let queries = std::cell::Cell::new(0);
        let query = || {
            queries.set(queries.get() + 1);
            true
        };
        let start = Instant::now();
        for frame in 0..120 {
            let now = start + Duration::from_millis(frame * 16);
            assert!(cached_composite(&cache, now, query));
        }
        assert_eq!(queries.get(), 1);
        assert!(cached_composite(&cache, start + Composite::STALE, query));
        assert_eq!(queries.get(), 2);
    }

    #[test]
    fn the_tracker_s_compositor_reading_keeps_publishing_off_the_network() {
        let cache = Mutex::new(Composite { known: None });
        let start = Instant::now();
        for tick in 0..10 {
            let now = start + COMPOSITE_REFRESH * tick;
            lock(&cache).store(tick % 2 == 0, now);
            assert_eq!(
                cached_composite(&cache, now + Duration::from_millis(500), || {
                    panic!("publish opened a connection")
                }),
                tick % 2 == 0
            );
        }
    }

    #[test]
    fn the_event_wait_wakes_for_a_drag_s_quiet_spell_or_the_stop_check() {
        let start = Instant::now();
        let mut drag = Drag::default();
        assert_eq!(drag.due_in(start), None);
        assert_eq!(wait_time(None, COMPOSITE_REFRESH), IDLE_WAIT);
        drag.moved(start);
        let due = drag.due_in(start + Duration::from_millis(230));
        assert_eq!(due, Some(Duration::from_millis(20)));
        assert_eq!(wait_time(due, COMPOSITE_REFRESH), Duration::from_millis(20));
        assert_eq!(
            drag.due_in(start + Duration::from_secs(1)),
            Some(Duration::ZERO)
        );
        assert_eq!(
            wait_time(None, Duration::from_millis(3)),
            Duration::from_millis(3)
        );
    }

    #[test]
    fn a_wait_shorter_than_a_millisecond_still_sleeps_instead_of_spinning() {
        assert_eq!(poll_millis(Duration::ZERO), 0);
        assert_eq!(poll_millis(Duration::from_micros(300)), 1);
        assert_eq!(poll_millis(Duration::from_millis(50)), 50);
        assert_eq!(poll_millis(Duration::from_secs(u64::MAX)), i32::MAX);
    }

    fn atoms() -> Atoms {
        Atoms {
            _NET_ACTIVE_WINDOW: 1,
            _NET_FRAME_EXTENTS: 2,
            _NET_WM_NAME: 3,
            _NET_WM_PID: 4,
            _NET_WM_STATE: 5,
            _NET_WM_STATE_FULLSCREEN: 6,
            _NET_WM_STATE_HIDDEN: 7,
            _NET_WM_WINDOW_TYPE: 8,
            _NET_WM_WINDOW_TYPE_DIALOG: 9,
            UTF8_STRING: 10,
        }
    }

    fn facts() -> WindowFacts {
        WindowFacts {
            state: vec![6],
            types: vec![],
            size: Some((800, 600)),
            origin: Some((100, 50)),
            extents: vec![2, 3, 30, 4],
            net_name: b"Notes \xe2\x80\x94 Editor".to_vec(),
            name: b"legacy".to_vec(),
            class: b"editor\0Editor\0".to_vec(),
            pid: vec![4242],
        }
    }

    #[test]
    fn one_round_of_replies_describes_the_focused_window_with_its_frame() {
        assert_eq!(
            describe(77, facts(), &atoms()),
            Some(Focused {
                rect: rect(98.0, 20.0, 805.0, 634.0),
                app: "Editor".into(),
                title: "Notes \u{2014} Editor".into(),
                full_screen: true,
                pid: 4242,
                window: 77,
            })
        );
        let legacy = WindowFacts {
            net_name: Vec::new(),
            extents: vec![1, 2],
            ..facts()
        };
        let described = describe(77, legacy, &atoms()).unwrap();
        assert_eq!(described.title, "legacy");
        assert_eq!(described.rect, rect(100.0, 50.0, 800.0, 600.0));
    }

    #[test]
    fn hidden_dialog_or_vanished_windows_are_not_described() {
        let atoms = atoms();
        let hidden = WindowFacts {
            state: vec![7],
            ..facts()
        };
        assert_eq!(describe(1, hidden, &atoms), None);
        let dialog = WindowFacts {
            types: vec![9],
            ..facts()
        };
        assert_eq!(describe(1, dialog, &atoms), None);
        let gone = WindowFacts {
            size: None,
            ..facts()
        };
        assert_eq!(describe(1, gone, &atoms), None);
        let unplaced = WindowFacts {
            origin: None,
            ..facts()
        };
        assert_eq!(describe(1, unplaced, &atoms), None);
    }

    #[test]
    fn the_app_is_the_class_half_of_wm_class() {
        assert_eq!(wm_class(b"navigator\0firefox\0"), "firefox");
        assert_eq!(wm_class(b"xterm\0"), "xterm");
        assert_eq!(wm_class(b""), "");
    }
}
