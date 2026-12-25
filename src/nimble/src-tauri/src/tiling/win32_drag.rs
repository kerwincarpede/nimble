//! Follows the window you drag on Windows. The system says when a window
//! starts and stops being moved or resized; in between, the pointer and the
//! keys held are read at intervals.
//!
//! Drags have a thread of their own because recording a drop waits for the
//! manager. The thread that hears window events owns a window, and the
//! manager asks every window for its title, so one waiting for the other
//! would never end.

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LBUTTON, VK_LWIN, VK_MENU,
            VK_RBUTTON, VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::{
            CURSORINFO, GetCursorInfo, GetCursorPos, GetForegroundWindow, GetSystemMetrics,
            HTBOTTOMRIGHT, HTLEFT, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW,
            SM_SWAPBUTTON, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NCHITTEST,
        },
    },
};

use super::{
    WindowHandle, WindowId,
    drag::{self, Host, Reading, Session, Windows},
    tree::Rect,
    win32,
    win32_desktop::{hwnd, id_of, visible_frame},
    zones::Modifiers,
};

/// The manager lays a dropped window out once it has seen it still twice, so
/// it is woken again this long after the drop.
const STILL: Duration = Duration::from_millis(100);
/// Looks without the button before a drag whose end never came is over.
const LOST: u8 = 20;
const SNAP_ASSIST: &[&str] = &["MultitaskingViewFrame", "XamlExplorerHostIslandWindow"];
const SNAP_ASSIST_OPENS: Duration = Duration::from_millis(500);
const SNAP_ASSIST_LOOK: Duration = Duration::from_millis(20);
const SNAP_EDGE: i32 = 16;

fn at_edge(display: Rect, (x, y): (i32, i32)) -> bool {
    let near = |at: i32, start: i32, length: i32| {
        at < start + SNAP_EDGE || at >= start + length - SNAP_EDGE
    };
    near(x, display.x, display.width) || near(y, display.y, display.height)
}

fn dropped_at_edge() -> bool {
    let Some((x, y)) = pointer() else {
        return false;
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &raw mut info).as_bool() {
            return false;
        }
    }
    let area = info.rcMonitor;
    let display = Rect {
        x: area.left,
        y: area.top,
        width: area.right - area.left,
        height: area.bottom - area.top,
    };
    at_edge(display, (x, y))
}

fn snap_assist(class: &str) -> bool {
    SNAP_ASSIST.contains(&class)
}

fn close_snap_assist(window: HWND) {
    let shown = || {
        snap_assist(&crate::win32_window::class_name(unsafe {
            GetForegroundWindow()
        }))
    };
    crate::backoff::wait_until(
        || button_down() || shown(),
        SNAP_ASSIST_OPENS,
        SNAP_ASSIST_LOOK,
    );
    if shown() && !button_down() {
        crate::foreground::activate(window);
    }
}

/// The window last picked up, where it was then. The manager looks about once
/// a second, so a window can be picked up before the manager has seen it on
/// its tile, and its new size would be taken for a tile it missed.
static PICKED_UP: Mutex<Option<(WindowId, Rect)>> = Mutex::new(None);

pub(super) fn picked_up() -> Option<(WindowId, Rect)> {
    PICKED_UP.lock().ok()?.take()
}

const HAND_LIFE: Duration = Duration::from_secs(3);

static BY_HAND: Mutex<BTreeMap<WindowId, Option<Instant>>> = Mutex::new(BTreeMap::new());

fn note_hand(id: WindowId, ended: Option<Instant>) {
    if let Ok(mut held) = BY_HAND.lock() {
        if ended.is_none() {
            held.retain(|_, ended| ended.is_some());
        }
        held.insert(id, ended);
    }
}

pub(super) fn held_by_hand() -> Option<BTreeSet<WindowId>> {
    let mut held = BY_HAND.lock().ok()?;
    held.retain(|_, ended| ended.is_none_or(|at| at.elapsed() < HAND_LIFE));
    Some(held.keys().copied().collect())
}

static CARRIED: Mutex<Option<Carry>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Carry {
    id: WindowId,
    start: Rect,
    grabbed: (i32, i32),
}

impl Carry {
    fn frame(&self, id: WindowId, live: Rect, pointer: (i32, i32)) -> Rect {
        if id != self.id || live != self.start {
            return live;
        }
        Rect {
            x: live.x + pointer.0 - self.grabbed.0,
            y: live.y + pointer.1 - self.grabbed.1,
            ..live
        }
    }
}

fn carry(carried: Option<Carry>) {
    if let Ok(mut current) = CARRIED.lock() {
        *current = carried;
    }
}

pub(super) fn carried_frame(id: WindowId, live: Rect) -> Rect {
    let carried = CARRIED.lock().ok().and_then(|carried| *carried);
    match (carried, pointer()) {
        (Some(carried), Some(pointer)) => carried.frame(id, live, pointer),
        _ => live,
    }
}

fn pointer() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&raw mut point) }.ok()?;
    Some((point.x, point.y))
}

const ASK: u32 = 100;

fn resizing(part: Option<u32>, cursor: Option<isize>, edges: &[Option<isize>]) -> bool {
    part.is_some_and(|part| (HTLEFT..=HTBOTTOMRIGHT).contains(&part))
        || cursor.is_some_and(|cursor| edges.contains(&Some(cursor)))
}

fn part_under(window: HWND, (x, y): (i32, i32)) -> Option<u32> {
    let point = (((y as u16) as u32) << 16 | ((x as u16) as u32)) as i32;
    let mut part = 0usize;
    let answered = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NCHITTEST,
            WPARAM(0),
            LPARAM(point as isize),
            SMTO_ABORTIFHUNG,
            ASK,
            Some(&raw mut part),
        )
    };
    (answered.0 != 0).then_some(part as u32)
}

fn cursor_shown() -> Option<isize> {
    let mut shown = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetCursorInfo(&raw mut shown) }.ok()?;
    Some(shown.hCursor.0 as isize).filter(|cursor| *cursor != 0)
}

fn resize_started(window: HWND, pointer: (i32, i32)) -> bool {
    let edges = [IDC_SIZENS, IDC_SIZEWE, IDC_SIZENWSE, IDC_SIZENESW].map(|shape| {
        unsafe { LoadCursorW(None, shape) }
            .ok()
            .map(|cursor| cursor.0 as isize)
    });
    resizing(part_under(window, pointer), cursor_shown(), &edges)
}

#[derive(PartialEq)]
enum Event {
    Started(WindowId, Option<Rect>),
    Ended { cancelled: bool },
}

struct Held {
    id: WindowId,
    start: Option<Rect>,
    cancelled: bool,
    /// How many looks in a row found the button up.
    released: u8,
    tiled: bool,
}

/// Tells the drag thread about window events, from the thread that hears
/// them.
pub(super) struct Drags {
    events: Sender<Event>,
    start: Cell<Option<Option<Rect>>>,
    prepared: Cell<bool>,
}

impl Drags {
    pub(super) fn follow() -> Self {
        let (events, received) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("nimble-window-drag".into())
            .spawn(move || run(&received));
        Self {
            events,
            start: Cell::new(None),
            prepared: Cell::new(false),
        }
    }

    /// Creates the preview once Nimble first arranges windows, before a drag
    /// needs it.
    pub(super) fn prepare(&self) {
        if !self.prepared.get() && crate::manager::tiling() == Some(true) {
            self.prepared.set(true);
            crate::dropzone::prepare();
        }
    }

    pub(super) fn started(&self, window: HWND) {
        note_hand(id_of(window), None);
        // The keyboard can move a window too, and drops it nowhere.
        if !button_down() {
            return;
        }
        let start = visible_frame(window);
        let grabbed = pointer().filter(|pointer| !resize_started(window, *pointer));
        carry(start.zip(grabbed).map(|(start, grabbed)| Carry {
            id: id_of(window),
            start,
            grabbed,
        }));
        self.start.set(Some(start));
        if let Ok(mut picked_up) = PICKED_UP.lock() {
            *picked_up = start.map(|frame| (id_of(window), frame));
        }
        let _ = self.events.send(Event::Started(id_of(window), start));
    }

    /// Returns whether a drag was followed, which wakes the manager itself
    /// once the drop is recorded.
    pub(super) fn ended(&self, window: HWND) -> bool {
        note_hand(id_of(window), Some(Instant::now()));
        let Some(start) = self.start.take() else {
            return false;
        };
        let end = visible_frame(window).map(|live| carried_frame(id_of(window), live));
        let cancelled = win32::drag_cancelled(button_down() || down(VK_ESCAPE), start, end);
        if cancelled {
            carry(None);
        }
        self.events.send(Event::Ended { cancelled }).is_ok()
    }
}

fn run(events: &mpsc::Receiver<Event>) {
    let mut follower = Follower::default();
    loop {
        let event = if follower.held.is_some() {
            events.recv_timeout(drag::POLL)
        } else {
            events.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        if event == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        if crate::manager::tiling() == Some(false) {
            follower.forget();
            continue;
        }
        match event {
            Ok(Event::Started(id, start)) => {
                follower.forget();
                follower.held = Some(Held {
                    id,
                    start,
                    cancelled: false,
                    released: 0,
                    tiled: false,
                });
            }
            Ok(Event::Ended { cancelled: false }) => follower.finish(),
            Ok(Event::Ended { cancelled: true }) => follower.cancel(),
            Err(_) => follower.look(),
        }
    }
}

#[derive(Default)]
struct Follower {
    session: Session,
    held: Option<Held>,
}

impl Follower {
    fn look(&mut self) {
        let Some(held) = &mut self.held else {
            return;
        };
        if button_down() {
            held.released = 0;
            held.tiled = held.tiled || Windows.track(Some(&WindowHandle::new(held.id)));
            self.step(true);
        } else {
            held.released += 1;
            if held.cancelled || held.released >= LOST {
                self.finish();
            }
        }
    }

    /// Hides the preview. The rest of the press is followed until the button
    /// is let go, and previews and drops nothing.
    fn cancel(&mut self) {
        if let Some(held) = &mut self.held {
            held.cancelled = true;
            self.step(true);
        }
    }

    fn step(&mut self, down: bool) {
        if let Some(held) = &self.held {
            self.session.step(&Windows, &held.reading(down), modifiers);
        }
    }

    fn finish(&mut self) {
        self.step(false);
        let snapped = self
            .held
            .take()
            .filter(|held| held.tiled && !held.cancelled && dropped_at_edge());
        carry(None);
        crate::manager::window_settled();
        std::thread::sleep(STILL);
        crate::manager::window_settled();
        if let Some(held) = snapped {
            close_snap_assist(hwnd(held.id));
        }
    }

    fn forget(&mut self) {
        if self.held.take().is_some() {
            carry(None);
            self.session.cancel(&Windows);
        }
    }
}

impl Held {
    fn reading(&self, down: bool) -> Reading {
        Reading {
            down,
            moved: visible_frame(hwnd(self.id)).map(|live| carried_frame(self.id, live))
                != self.start,
            window: Some(WindowHandle::new(self.id)),
            cancelled: self.cancelled,
        }
    }
}

fn down(key: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
    state < 0
}

/// Whether the button that drags windows is down, which the Windows setting
/// for the primary button can swap.
pub(super) fn button_down() -> bool {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    down(if swapped { VK_RBUTTON } else { VK_LBUTTON })
}

fn modifiers() -> Modifiers {
    Modifiers {
        shift: down(VK_SHIFT),
        control: down(VK_CONTROL),
        alt: down(VK_MENU),
        command: down(VK_LWIN) || down(VK_RWIN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TILE: Rect = Rect {
        x: 8,
        y: 8,
        width: 500,
        height: 704,
    };
    const HELD: Carry = Carry {
        id: 7,
        start: TILE,
        grabbed: (250, 20),
    };

    #[test]
    fn windows_offers_to_fill_the_other_half_only_after_a_drop_at_a_display_edge() {
        let portrait = Rect {
            x: 2560,
            y: -232,
            width: 1080,
            height: 1920,
        };
        for at in [(2560, 700), (3639, 700), (3100, -232), (3100, 1687)] {
            assert!(at_edge(portrait, at), "{at:?}");
        }
        assert!(!at_edge(portrait, (3100, 700)));
        assert!(snap_assist("MultitaskingViewFrame"));
        assert!(!snap_assist("Progman"));
    }

    #[test]
    fn an_outline_drag_carries_the_window_with_the_pointer() {
        assert_eq!(HELD.frame(7, TILE, (250, 20)), TILE);
        assert_eq!(
            HELD.frame(7, TILE, (890, 360)),
            Rect {
                x: 648,
                y: 348,
                ..TILE
            }
        );
    }

    #[test]
    fn a_window_windows_moves_itself_keeps_its_own_frame() {
        let dragged = Rect {
            x: 300,
            y: 90,
            ..TILE
        };
        assert_eq!(HELD.frame(7, dragged, (890, 360)), dragged);
    }

    #[test]
    fn another_window_is_not_carried() {
        assert_eq!(HELD.frame(8, TILE, (890, 360)), TILE);
    }

    #[test]
    fn a_press_on_an_edge_or_a_resize_cursor_is_a_resize() {
        const CAPTION: u32 = 2;
        const CLIENT: u32 = 1;
        let edges = [Some(11), Some(12), None, Some(14)];
        for edge in HTLEFT..=HTBOTTOMRIGHT {
            assert!(resizing(Some(edge), None, &edges));
        }
        assert!(resizing(Some(CLIENT), Some(12), &edges));
        assert!(resizing(None, Some(14), &edges));
        assert!(!resizing(Some(CAPTION), Some(3), &edges));
        assert!(!resizing(Some(CAPTION), None, &edges));
        assert!(!resizing(None, None, &[None, None]));
    }
}
