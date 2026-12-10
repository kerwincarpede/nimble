//! Wakes the window manager when X11 reports a window opening, closing,
//! moving, resizing, minimising or taking focus, or a display change. The
//! manager's one-second check still runs if an event is missed.

use std::sync::Once;

use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        randr::{ConnectionExt as _, NotifyMask},
        xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask},
    },
};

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
    while let Ok(event) = conn.wait_for_event() {
        let wakes = match event {
            Event::MapNotify(_)
            | Event::UnmapNotify(_)
            | Event::DestroyNotify(_)
            | Event::ConfigureNotify(_)
            | Event::RandrScreenChangeNotify(_)
            | Event::RandrNotify(_) => true,
            Event::PropertyNotify(change) => [
                atoms._NET_CLIENT_LIST,
                atoms._NET_ACTIVE_WINDOW,
                atoms._NET_CURRENT_DESKTOP,
            ]
            .contains(&change.atom),
            _ => false,
        };
        if wakes {
            crate::manager::window_settled();
        }
    }
}
