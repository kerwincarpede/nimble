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
    sync::{
        Mutex,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::Duration,
};

use windows::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON,
            VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON},
    },
};

use super::{
    WindowHandle, WindowId,
    drag::{self, Reading, Session, Windows},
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

/// The window last picked up, where it was then. The manager looks about once
/// a second, so a window can be picked up before the manager has seen it on
/// its tile, and its new size would be taken for a tile it missed.
static PICKED_UP: Mutex<Option<(WindowId, Rect)>> = Mutex::new(None);

pub(super) fn picked_up() -> Option<(WindowId, Rect)> {
    PICKED_UP.lock().ok()?.take()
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
        // The keyboard can move a window too, and drops it nowhere.
        if !button_down() {
            return;
        }
        let start = visible_frame(window);
        self.start.set(Some(start));
        if let Ok(mut picked_up) = PICKED_UP.lock() {
            *picked_up = start.map(|frame| (id_of(window), frame));
        }
        let _ = self.events.send(Event::Started(id_of(window), start));
    }

    /// Returns whether a drag was followed, which wakes the manager itself
    /// once the drop is recorded.
    pub(super) fn ended(&self, window: HWND) -> bool {
        let Some(start) = self.start.take() else {
            return false;
        };
        let cancelled = win32::drag_cancelled(button_down(), start, visible_frame(window));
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
        self.held = None;
        crate::manager::window_settled();
        std::thread::sleep(STILL);
        crate::manager::window_settled();
    }

    fn forget(&mut self) {
        if self.held.take().is_some() {
            self.session.cancel(&Windows);
        }
    }
}

impl Held {
    fn reading(&self, down: bool) -> Reading {
        Reading {
            down,
            moved: visible_frame(hwnd(self.id)) != self.start,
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
