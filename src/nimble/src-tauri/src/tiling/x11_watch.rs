//! Wakes the window manager when X11 reports a window opening, closing,
//! moving, resizing, minimising or taking focus, or a display change. The
//! manager's one-second check still runs if an event is missed.

use std::{
    collections::HashMap,
    sync::{Once, mpsc},
    time::Instant,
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

use super::x11_desktop::Atoms;

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nimble-window-watch".into())
            .spawn(run);
    });
}

fn run() {
    let Some((conn, root, atoms)) = super::x11_desktop::connect() else {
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
    let quiet = quiet_waker();
    let mut own: HashMap<u32, bool> = HashMap::new();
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
                if own.remove(&destroy.window) == Some(true) {
                    Wake::Ignore
                } else {
                    Wake::Now
                }
            }
            Event::MapNotify(_) | Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => {
                Wake::Now
            }
            Event::ConfigureNotify(_) | Event::UnmapNotify(_) => Wake::Quiet,
            Event::PropertyNotify(change)
                if [
                    atoms._NET_CLIENT_LIST,
                    atoms._NET_ACTIVE_WINDOW,
                    atoms._NET_CURRENT_DESKTOP,
                ]
                .contains(&change.atom) =>
            {
                Wake::Now
            }
            _ => Wake::Ignore,
        };
        match wake {
            Wake::Now => crate::manager::window_settled(),
            Wake::Quiet => {
                let _ = quiet.send(());
            }
            Wake::Ignore => {}
        }
    }
}

/// Whether a window is one of Nimble's own, remembered per window.
fn is_own(own: &mut HashMap<u32, bool>, conn: &RustConnection, atoms: &Atoms, window: u32) -> bool {
    *own.entry(window)
        .or_insert_with(|| owned_by(conn, atoms, window, std::process::id(), 2))
}

enum Wake {
    Now,
    /// After the window has been still for a moment.
    Quiet,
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

/// Wakes the manager once moves and resizes have stopped for a moment.
fn quiet_waker() -> mpsc::Sender<()> {
    let (sender, receiver) = mpsc::channel::<()>();
    let _ = std::thread::Builder::new()
        .name("nimble-window-quiet".into())
        .spawn(move || {
            let mut quiet = super::x11::Quiet::default();
            loop {
                let wait = quiet.wait(Instant::now());
                let received = match wait {
                    Some(wait) => receiver.recv_timeout(wait),
                    None => receiver
                        .recv()
                        .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                };
                match received {
                    Ok(()) => quiet.note(Instant::now()),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
                if quiet.due(Instant::now()) {
                    crate::manager::window_settled();
                }
            }
        });
    sender
}
