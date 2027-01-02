//! The X11 connection, atoms and property reads that tiling and Benches
//! share. Each caller still decides when to send its requests, so batched
//! and pipelined reads stay batched.

use x11rb::{
    connection::Connection,
    protocol::xproto::{Atom, AtomEnum, ConnectionExt as _},
    rust_connection::RustConnection,
};

x11rb::atom_manager! {
    /// Every atom tiling and Benches ask about. Interning them is one
    /// pipelined batch, so a few more names cost no extra round trip.
    pub(crate) Atoms: AtomCookies {
        _NET_SUPPORTED,
        _NET_SUPPORTING_WM_CHECK,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CURRENT_DESKTOP,
        _NET_WORKAREA,
        _NET_WM_DESKTOP,
        _NET_WM_PID,
        _NET_WM_NAME,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
        _NET_WM_WINDOW_TYPE_DIALOG,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_FRAME_EXTENTS,
        _GTK_FRAME_EXTENTS,
        _GTK_APPLICATION_ID,
        _MOTIF_WM_HINTS,
        _NET_MOVERESIZE_WINDOW,
        _NET_WM_MOVERESIZE,
        _NET_ACTIVE_WINDOW,
        _NET_CLOSE_WINDOW,
        _NET_RESTACK_WINDOW,
        UTF8_STRING,
        EDID,
        WM_CHANGE_STATE,
        WM_STATE,
    }
}

/// The local X11 display, such as `:0`, when the session is X11 and not
/// Wayland, even with XWayland running.
pub(crate) fn local_display() -> Option<String> {
    local_display_from(
        std::env::var("DISPLAY").ok(),
        crate::wayland::wayland_session(),
    )
}

fn local_display_from(display: Option<String>, wayland_session: bool) -> Option<String> {
    display.filter(|display| !wayland_session && display.starts_with(':'))
}

/// Opens a connection to `display` and finds its root window. Atoms are
/// interned by the caller, which may batch them with its own requests.
pub(crate) fn connect(display: Option<&str>) -> Result<(RustConnection, u32), String> {
    let (conn, screen) = RustConnection::connect(display).map_err(|error| error.to_string())?;
    let root = conn
        .setup()
        .roots
        .get(screen)
        .ok_or("The X11 display has no such screen.")?
        .root;
    Ok((conn, root))
}

/// A window's 32-bit property values, such as a window list or state atoms.
pub(crate) fn values(
    conn: &impl Connection,
    window: u32,
    property: Atom,
    kind: AtomEnum,
) -> Result<Vec<u32>, String> {
    let reply = conn
        .get_property(false, window, property, kind, 0, 65_536)
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?;
    Ok(reply.value32().into_iter().flatten().collect())
}

/// True while a window of Nimble's is the active one. Unlike the window's own
/// focus, this doesn't change while something holds the whole keyboard.
pub(crate) fn nimble_is_active() -> bool {
    let active = || {
        let (conn, root) = connect(local_display().as_deref()).ok()?;
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
        let first = |window, property, kind| values(&conn, window, property, kind).ok()?.pop();
        let window = first(root, atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)?;
        first(window, atoms._NET_WM_PID, AtomEnum::CARDINAL)
    };
    local_display().is_some() && active() == Some(std::process::id())
}

/// A window's text property, up to 4 KiB, or nothing when it cannot be read.
pub(crate) fn bytes(conn: &impl Connection, window: u32, property: Atom, kind: Atom) -> Vec<u8> {
    conn.get_property(false, window, property, kind, 0, 1024)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map_or_else(Vec::new, |reply| reply.value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_display_outside_wayland_is_used() {
        let local =
            |display: Option<&str>, wayland| local_display_from(display.map(Into::into), wayland);
        assert_eq!(local(Some(":0"), false).as_deref(), Some(":0"));
        assert_eq!(local(Some(":1.0"), false).as_deref(), Some(":1.0"));
        assert_eq!(local(Some(":0"), true), None);
        assert_eq!(local(Some("remote:0"), false), None);
        assert_eq!(local(Some(""), false), None);
        assert_eq!(local(None, false), None);
    }
}
