use std::{
    env, io,
    os::fd::{AsRawFd, RawFd},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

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

#[cfg(test)]
use super::Mark;
use super::{Focused, HighlightSettings, Placement, Rect};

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
static WAKE_WRITE: Mutex<Option<RawFd>> = Mutex::new(None);
static SHAPE: Mutex<Option<RustConnection>> = Mutex::new(None);
static COMPOSITE: Mutex<Composite> = Mutex::new(Composite { known: None });

struct WakePipe {
    read: RawFd,
    write: RawFd,
}

impl WakePipe {
    fn open() -> Option<Self> {
        let mut fds = [0; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
            return None;
        }
        *lock(&WAKE_WRITE) = Some(fds[1]);
        Some(Self {
            read: fds[0],
            write: fds[1],
        })
    }

    fn drain(&self) {
        let mut buf = [0u8; 64];
        while unsafe { libc::read(self.read, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
    }
}

impl Drop for WakePipe {
    fn drop(&mut self) {
        let mut slot = lock(&WAKE_WRITE);
        if *slot == Some(self.write) {
            *slot = None;
        }
        drop(slot);
        unsafe {
            libc::close(self.read);
            libc::close(self.write);
        }
    }
}

pub(super) fn wake() {
    if let Some(fd) = *lock(&WAKE_WRITE) {
        let byte = 1u8;
        let _ = unsafe { libc::write(fd, (&raw const byte).cast(), 1) };
    }
}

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
    let wayland = crate::wayland::wayland_session();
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
        wake();
    }
}

pub(crate) fn sync() {
    if let Some(display) = gtk::gdk::Display::default() {
        display.sync();
    }
}

pub(crate) fn xid<R: Runtime>(window: &tauri::WebviewWindow<R>) -> Option<Window> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as Window),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

pub(crate) fn cut<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
    rectangles: Option<&[(i32, i32, u32, u32)]>,
) {
    let Some(xid) = xid(window) else {
        return;
    };
    cut_xid(xid, rectangles);
}

pub(super) fn cut_xid(xid: Window, rectangles: Option<&[(i32, i32, u32, u32)]>) {
    shape(|conn| {
        match rectangles {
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
                )?;
            }
            None => {
                conn.shape_mask(SO::SET, SK::BOUNDING, xid, 0, 0, NONE)?;
            }
        }
        take_no_clicks(conn, xid)
    });
}

pub(super) fn take_no_clicks_once_managed(xid: Window) {
    shape(|conn| take_no_clicks(conn, xid));
}

fn take_no_clicks(conn: &RustConnection, xid: Window) -> Result<()> {
    conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, xid, 0, 0, &[])?;
    Ok(())
}

fn shape(change: impl FnOnce(&RustConnection) -> Result<()>) {
    let Some(display) = display() else {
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
    if change(conn).is_err() || conn.flush().is_err() {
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
    ring_rectangles(boxed, width * scale)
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
    drag.map_or(composite, |drag| drag.min(composite))
}

fn poll_millis(wait: Duration) -> i32 {
    let micros = wait.as_micros();
    micros.div_ceil(1000).min(i32::MAX as u128) as i32
}

fn wait_readable(fd: RawFd, wake_pipe: Option<&WakePipe>, wait: Duration) -> Result<()> {
    let mut targets = [
        libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: wake_pipe.map_or(-1, |pipe| pipe.read),
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    let count = if wake_pipe.is_some() { 2 } else { 1 };
    let polled = unsafe { libc::poll(targets.as_mut_ptr(), count, poll_millis(wait)) };
    if polled < 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error.into());
        }
    }
    if let Some(pipe) = wake_pipe
        && targets[1].revents & libc::POLLIN != 0
    {
        pipe.drain();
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
        app_name: String::new(),
        title: String::from_utf8_lossy(&name).into_owned(),
        full_screen: facts.state.contains(&atoms._NET_WM_STATE_FULLSCREEN),
        pid: facts.pid.first().copied().unwrap_or_default(),
        window: u64::from(client),
        corner_radius: None,
    })
}

const FRAME_CACHE_LIMIT: usize = 32;

#[derive(Debug, Default)]
struct FrameCache {
    entries: Vec<(Window, u32, Window)>,
}

impl FrameCache {
    fn get(&mut self, window: Window, pid: u32) -> Option<Window> {
        let index = self
            .entries
            .iter()
            .position(|&(id, owner, _)| id == window && owner == pid)?;
        let entry = self.entries.remove(index);
        let frame = entry.2;
        self.entries.push(entry);
        Some(frame)
    }

    fn put(&mut self, window: Window, pid: u32, frame: Window) {
        self.entries.retain(|&(id, _, _)| id != window);
        self.entries.push((window, pid, frame));
        while self.entries.len() > FRAME_CACHE_LIMIT {
            self.entries.remove(0);
        }
    }

    fn forget(&mut self, window: Window) {
        self.entries.retain(|&(id, _, _)| id != window);
    }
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
    frames: FrameCache,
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
        frames: FrameCache::default(),
    };
    let wake_pipe = WakePipe::open();
    tracker.refresh_composite(Instant::now());
    tracker.follow_active(app, super::layout_refresh())?;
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
                Event::DestroyNotify(event) => {
                    tracker.frames.forget(event.window);
                    refocus = true;
                }
                Event::ReparentNotify(event) => {
                    tracker.frames.forget(event.window);
                    refocus = true;
                }
                Event::UnmapNotify(_) => {
                    refocus = true;
                }
                _ => {}
            }
        }
        let layout = super::layout_refresh();
        if refocus || layout.is_some() {
            tracker.follow_active(app, layout)?;
        } else if changed {
            tracker.send(app);
        }
        if heard || layout.is_some() {
            continue;
        }
        tracker.conn.flush()?;
        let now = Instant::now();
        let composite = COMPOSITE_REFRESH
            .saturating_sub(now.saturating_duration_since(tracker.composite_checked));
        wait_readable(
            fd,
            wake_pipe.as_ref(),
            wait_time(tracker.drag.due_in(now), composite),
        )?;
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

    fn follow_active<R: Runtime>(&mut self, app: &AppHandle<R>, layout: Option<u64>) -> Result<()> {
        let client = self
            .values(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
            .first()
            .copied()
            .filter(|window| *window != NONE);
        let switched = self.active.map(|(active, _)| active) != client;
        if (switched || layout.is_some())
            && let Some(dragging) = self.drag.reset()
        {
            super::report_drag(app, dragging);
        }
        let mut watch_frame = None;
        if switched {
            self.unwatch();
            self.active = client.map(|client| (client, client));
            if let Some(client) = client {
                let _ = self.conn.change_window_attributes(
                    client,
                    &ChangeWindowAttributesAux::new()
                        .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
                );
                let _ = self.conn.flush();
                watch_frame = Some(client);
            }
        }
        if let Some(generation) = layout {
            let focused = self.focused_for(client);
            if !super::resume_layout(app, generation, focused.clone()) {
                return Ok(());
            }
            self.last = Some(focused);
        } else {
            self.send_for(app, client);
        }
        let pid = self
            .last
            .as_ref()
            .and_then(Option::as_ref)
            .map_or(0, |focused| focused.pid);
        let next = client.map(|client| {
            let frame = (pid != 0)
                .then(|| self.frames.get(client, pid))
                .flatten()
                .unwrap_or_else(|| {
                    let frame = self.frame_of(client);
                    if pid != 0 {
                        self.frames.put(client, pid, frame);
                    }
                    frame
                });
            (client, frame)
        });
        if next != self.active {
            if watch_frame.is_none() {
                self.unwatch();
            }
            if let Some((client, frame)) = next {
                if watch_frame != Some(client) {
                    let _ = self.conn.change_window_attributes(
                        client,
                        &ChangeWindowAttributesAux::new()
                            .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
                    );
                }
                if frame != client {
                    let _ = self.conn.change_window_attributes(
                        frame,
                        &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
                    );
                }
                self.conn.flush()?;
            }
            self.active = next;
            if watch_frame.is_none() && next.is_some() {
                self.send_for(app, client);
            }
        }
        Ok(())
    }

    fn focused_for(&self, client: Option<Window>) -> Option<Focused> {
        let client = client?;
        let conn = &self.conn;
        let atoms = &self.atoms;
        let property = |property: Atom, kind: Atom| {
            conn.get_property(false, client, property, kind, 0, 1024)
                .ok()
        };
        let state_cookie = property(atoms._NET_WM_STATE, AtomEnum::ATOM.into());
        let types_cookie = property(atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM.into());
        let size_cookie = conn.get_geometry(client).ok();
        let origin_cookie = conn.translate_coordinates(client, self.root, 0, 0).ok();
        let extents_cookie = property(atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL.into());
        let class_cookie = property(AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into());
        let pid_cookie = property(atoms._NET_WM_PID, AtomEnum::CARDINAL.into());
        let pid = numbers(pid_cookie);
        let (net_name, name) = if pid.first().copied() == Some(std::process::id()) {
            let net_cookie = property(atoms._NET_WM_NAME, atoms.UTF8_STRING);
            let name_cookie = property(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into());
            (bytes(net_cookie), bytes(name_cookie))
        } else {
            (Vec::new(), Vec::new())
        };
        let facts = WindowFacts {
            state: numbers(state_cookie),
            types: numbers(types_cookie),
            size: size_cookie
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply: GetGeometryReply| (reply.width, reply.height)),
            origin: origin_cookie
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply: TranslateCoordinatesReply| (reply.dst_x, reply.dst_y)),
            extents: numbers(extents_cookie),
            net_name,
            name,
            class: bytes(class_cookie),
            pid,
        };
        describe(client, facts, atoms)
    }

    fn send<R: Runtime>(&mut self, app: &AppHandle<R>) {
        let client = self.active.map(|(client, _)| client);
        self.send_for(app, client);
    }

    fn send_for<R: Runtime>(&mut self, app: &AppHandle<R>, client: Option<Window>) {
        if super::layout_hidden() {
            return;
        }
        let focused = self.focused_for(client);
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
    fn cached_frames_require_matching_pid_and_evict_old_entries() {
        let mut cache = FrameCache::default();
        for id in 1..=(FRAME_CACHE_LIMIT as u32 + 2) {
            cache.put(id, 100 + id, 1000 + id);
        }
        assert!(cache.get(1, 101).is_none());
        assert!(cache.get(2, 102).is_none());
        assert_eq!(cache.get(3, 103), Some(1003));
        assert!(cache.get(3, 999).is_none());
        cache.forget(3);
        assert!(cache.get(3, 103).is_none());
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
    fn aura_cuts_a_ring() {
        let window = rect(100.0, 50.0, 400.0, 300.0);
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
        assert_eq!(wait_time(None, COMPOSITE_REFRESH), COMPOSITE_REFRESH);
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
                app_name: String::new(),
                title: "Notes \u{2014} Editor".into(),
                full_screen: true,
                pid: 4242,
                window: 77,
                corner_radius: None,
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
