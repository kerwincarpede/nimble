//! Wakes the window manager when X11 reports a window opening, closing,
//! moving, resizing, minimising or taking focus, or a display change, and
//! follows the windows you drag. The manager's one-second check still runs
//! if an event is missed.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{Mutex, Once, mpsc},
    time::{Duration, Instant},
};

use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        randr::{ConnectionExt as _, NotifyMask},
        xproto::{AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask},
    },
    rust_connection::RustConnection,
};

use super::{
    Rect, WindowHandle, WindowId,
    drag::{self, Reading, Session, Windows},
    x11::{self, Quiet},
    x11_desktop::{Atoms, Connected, connect},
};

const HAND_LIFE: Duration = Duration::from_secs(3);

static BY_HAND: Mutex<BTreeMap<WindowId, Instant>> = Mutex::new(BTreeMap::new());

fn note_hand(client: u32) {
    if let Ok(mut held) = BY_HAND.lock() {
        held.insert(WindowId::from(client), Instant::now());
    }
}

pub(super) fn held_by_hand() -> Option<BTreeSet<WindowId>> {
    let mut held = BY_HAND.lock().ok()?;
    held.retain(|_, at| at.elapsed() < HAND_LIFE);
    Some(held.keys().copied().collect())
}

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nimble-window-watch".into())
            .spawn(run);
    });
}

fn run() {
    let Some((conn, root, atoms)) = connect() else {
        eprintln!("Nimble could not watch window events; it checks windows every second instead.");
        return;
    };
    // Structure changes of the window manager's frames on the root, and
    // root properties such as the client list and the active window.
    let listening = conn
        .change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::SUBSTRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE),
        )
        .is_ok();
    let _ = conn.randr_select_input(root, NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE);
    if !listening || conn.flush().is_err() {
        eprintln!("Nimble could not watch window events; it checks windows every second instead.");
        return;
    }
    let moves = follow_moves();
    let mut own: HashMap<u32, bool> = HashMap::new();
    let mut frames: HashMap<u32, Rect> = HashMap::new();
    while let Ok(event) = conn.wait_for_event() {
        // Nimble's own windows, such as the focus highlight, and
        // override-redirect popups never wake the manager. Moves and resizes
        // wake it once they stop, as a drag ends, rather than at every step.
        let wake = match event {
            Event::MapNotify(map)
                if map.override_redirect || is_own(&mut own, &conn, &atoms, map.window) =>
            {
                Wake::Ignore
            }
            Event::ConfigureNotify(change)
                if change.override_redirect || is_own(&mut own, &conn, &atoms, change.window) =>
            {
                Wake::Ignore
            }
            Event::UnmapNotify(unmap) if is_own(&mut own, &conn, &atoms, unmap.window) => {
                Wake::Ignore
            }
            Event::DestroyNotify(destroy) => {
                frames.remove(&destroy.window);
                if own.remove(&destroy.window) == Some(true) {
                    Wake::Ignore
                } else {
                    Wake::Now
                }
            }
            Event::MapNotify(_) | Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => {
                Wake::Now
            }
            Event::ConfigureNotify(change) => {
                let frame = Rect {
                    x: i32::from(change.x),
                    y: i32::from(change.y),
                    width: i32::from(change.width),
                    height: i32::from(change.height),
                };
                Wake::Quiet(Some(Moved {
                    window: change.window,
                    before: frames.insert(change.window, frame),
                    frame,
                }))
            }
            Event::UnmapNotify(_) => Wake::Quiet(None),
            Event::PropertyNotify(change)
                if [
                    atoms._NET_CLIENT_LIST,
                    atoms._NET_ACTIVE_WINDOW,
                    atoms._NET_CURRENT_DESKTOP,
                ]
                .contains(&change.atom) =>
            {
                if change.atom == atoms._NET_ACTIVE_WINDOW {
                    let since = Instant::now();
                    super::x11_desktop::ASKED_FOCUS
                        .saw_active(active_window(&conn, root, &atoms), since);
                }
                Wake::Now
            }
            _ => Wake::Ignore,
        };
        match wake {
            Wake::Now => crate::manager::window_settled(),
            Wake::Quiet(moved) => {
                let _ = moves.send(moved);
            }
            Wake::Ignore => {}
        }
    }
}

fn active_window(conn: &RustConnection, root: u32, atoms: &Atoms) -> Option<WindowId> {
    conn.get_property(
        false,
        root,
        atoms._NET_ACTIVE_WINDOW,
        AtomEnum::WINDOW,
        0,
        1,
    )
    .ok()?
    .reply()
    .ok()?
    .value32()?
    .next()
    .map(WindowId::from)
}

/// Whether a window is one of Nimble's own, remembered per window.
fn is_own(own: &mut HashMap<u32, bool>, conn: &RustConnection, atoms: &Atoms, window: u32) -> bool {
    *own.entry(window)
        .or_insert_with(|| owned_by(conn, atoms, window, std::process::id(), 2))
}

#[derive(Clone, Copy)]
struct Moved {
    window: u32,
    before: Option<Rect>,
    frame: Rect,
}

enum Wake {
    Now,
    /// After windows have been still for a moment. Names the window on the
    /// root that moved or changed size, if one did.
    Quiet(Option<Moved>),
    Ignore,
}

/// Whether a top-level window, usually a window manager frame, holds one
/// of Nimble's own windows.
fn owned_by(conn: &RustConnection, atoms: &Atoms, window: u32, pid: u32, depth: u8) -> bool {
    let window_pid = conn
        .get_property(false, window, atoms._NET_WM_PID, AtomEnum::CARDINAL, 0, 1)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().and_then(|mut values| values.next()));
    if let Some(window_pid) = window_pid {
        return window_pid == pid;
    }
    depth > 0
        && conn
            .query_tree(window)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|tree| {
                tree.children
                    .iter()
                    .any(|&child| owned_by(conn, atoms, child, pid, depth - 1))
            })
}

/// Follows window moves: shows and drops the window being dragged, and wakes
/// the manager once moves and resizes have stopped for a moment.
fn follow_moves() -> mpsc::Sender<Option<Moved>> {
    let (sender, receiver) = mpsc::channel::<Option<Moved>>();
    let _ = std::thread::Builder::new()
        .name("nimble-window-drag".into())
        .spawn(move || {
            let x = connect().map(Connected::new);
            let mut quiet = Quiet::default();
            let mut session = Session::default();
            let mut held = false;
            let mut prepared = false;
            let mut dragged = None;
            let mut started: HashMap<u32, Rect> = HashMap::new();
            let mut stepped = Instant::now();
            loop {
                let wait = if held {
                    Some(drag::POLL)
                } else {
                    quiet.wait(Instant::now())
                };
                let received = match wait {
                    Some(wait) => receiver.recv_timeout(wait),
                    None => receiver
                        .recv()
                        .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                };
                let mut moved = None;
                match received {
                    Ok(window) => {
                        // A drag moves the window far more often than the
                        // preview needs.
                        if held {
                            std::thread::sleep(drag::POLL.saturating_sub(stepped.elapsed()));
                        }
                        for change in std::iter::once(window).chain(receiver.try_iter()).flatten() {
                            if let Some(before) = change.before {
                                started.entry(change.window).or_insert(before);
                            }
                            moved = Some(change);
                        }
                        if let Some(change) = &mut moved {
                            change.before = started.get(&change.window).copied();
                        }
                        quiet.note(Instant::now());
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
                if !prepared && crate::manager::tiling() == Some(true) {
                    prepared = true;
                    crate::dropzone::prepare();
                }
                if let Some(x) = &x
                    && (held || moved.is_some())
                {
                    stepped = Instant::now();
                    let was_held = std::mem::replace(
                        &mut held,
                        follow_drag(x, &mut session, moved, &mut dragged, &mut quiet),
                    );
                    if was_held != held {
                        x.watch_escape(held);
                    }
                }
                // A window still held is laid out once it is let go.
                if !held && quiet.due(Instant::now()) {
                    started.clear();
                    crate::manager::window_settled();
                }
            }
        });
    sender
}

/// Follows one reading of the pointer. Returns whether a button is down.
/// `dragged` remembers the app's window inside the frame that moved, which
/// takes several round trips to find, until the button is released.
fn follow_drag(
    x: &Connected,
    session: &mut Session,
    moved: Option<Moved>,
    dragged: &mut Option<(u32, u32)>,
    quiet: &mut Quiet,
) -> bool {
    let Some((pointer, state)) = x
        .pointer()
        .filter(|_| crate::manager::tiling() != Some(false))
    else {
        session.cancel(&Windows);
        return false;
    };
    let down = x11::button_down(state);
    if !down {
        *dragged = None;
        if let Some(moved) = moved
            && let Some(before) = moved.before
            && x11::dragged_border(before, moved.frame, pointer)
            && let Some(client) = x.client_in(moved.window)
        {
            note_hand(client);
        }
    } else if let Some(Moved { window: frame, .. }) = moved
        && dragged.is_none_or(|(known, _)| known != frame)
    {
        *dragged = x.client_in(frame).map(|client| (frame, client));
    }
    if let Some((_, client)) = *dragged {
        note_hand(client);
    }
    let reading = Reading {
        down,
        moved: moved.is_some(),
        window: dragged
            .filter(|_| moved.is_some())
            .map(|(_, client)| WindowHandle::new(WindowId::from(client))),
        cancelled: x.escape_pressed(),
    };
    // A move-key drag moves the window with the button down, which looks
    // like a title-bar drag; it runs its own session.
    if !super::pointer::dragging() && session.step(&Windows, &reading, || x11::modifiers(state)) {
        quiet.note(Instant::now());
    }
    down
}
