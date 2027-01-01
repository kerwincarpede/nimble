//! Window management on Linux X11 through EWMH and ICCCM requests to the
//! running window manager.
//!
//! Windows are identified by their client window ID. Each ID is checked
//! against its process and the process start time, so a reused ID is never
//! taken for the old window. Other Workspaces are hidden by minimising, so a
//! killed Nimble leaves every window on the taskbar.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use x11rb::{
    CURRENT_TIME,
    connection::Connection,
    cookie::Cookie,
    protocol::{
        Event,
        randr::ConnectionExt as _,
        res::{self, ClientIdMask, ClientIdSpec, ConnectionExt as _},
        shape::{ConnectionExt as _, SK},
        xinput::{self, ConnectionExt as _, Device, XIEventMask},
        xproto::{
            Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, GetPropertyReply,
            MapState,
        },
    },
    rust_connection::RustConnection,
};

use super::{
    Desktop, FocusedWindowApp, Hiding, Move, Observed, Support, WindowHandle, WindowTraits,
    animation::AnimationConfig,
    glide::Glides,
    isolation::{Identity, IdentityError, Topology},
    tree::{Rect, WindowId},
    x11::{self, Candidate},
    x11_glide::{Flying, Landed, X11Glider, reduced_motion},
};
use crate::{
    backoff::{self, Rest, SystemClock},
    runtime::action::AppId,
};

pub(crate) use crate::x11_client::Atoms;

const ICONIC_STATE: u32 = 3;
const STATE_REMOVE: u32 = 0;
const MOVERESIZE_CANCEL: u32 = 11;

#[derive(Clone)]
struct Known {
    pid: u32,
    started: (u64, u64),
    app: Option<AppId>,
    name: String,
    class: String,
    /// The window's title for title rules, read when Nimble first sees the
    /// window and again on each scan in its first 2 seconds, then kept.
    /// Held in memory only.
    title: String,
    seen: std::time::Instant,
    normal: bool,
}

impl Known {
    fn settled_normal(&self) -> bool {
        self.normal && self.seen.elapsed() >= super::title_latch::SETTLE
    }

    fn belongs_to(&self, owner: x11::Process, same_class: impl FnOnce(&str) -> bool) -> bool {
        (self.pid, self.started) == owner
            && (self.pid != x11::NO_PROCESS || same_class(&self.class))
    }

    /// Watches the title of a window that just appeared: reads it again only
    /// in the window's first [`SETTLE`](super::title_latch::SETTLE), so a
    /// retile or focus move of an older window reads no title.
    fn watch_title(&mut self, now: std::time::Instant, read: impl FnOnce() -> String) {
        if now.saturating_duration_since(self.seen) < super::title_latch::SETTLE {
            self.title = read();
        }
    }
}

pub(super) struct Connected {
    conn: RustConnection,
    root: u32,
    atoms: Atoms,
    names_processes: bool,
    manager_selection: Atom,
    /// The way of restoring that last worked with this window manager,
    /// tried first next time.
    restore_first: std::cell::Cell<Restore>,
    support: Support,
}

/// Ways to ask the window manager to bring back a minimised window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Restore {
    /// Map the window, the ICCCM way most window managers follow.
    Map,
    /// Remove `_NET_WM_STATE_HIDDEN`, which some window managers, such as
    /// openbox, accept from other clients.
    State,
}

struct OwnerCookies<'a> {
    server: Option<Cookie<'a, RustConnection, res::QueryClientIdsReply>>,
    property: Option<Cookie<'a, RustConnection, GetPropertyReply>>,
}

impl OwnerCookies<'_> {
    fn read(self) -> Option<x11::Process> {
        let server = self
            .server
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.ids.iter().find_map(|id| id.value.first().copied()));
        let property = self.property?.reply().ok()?;
        let property = property.value32().and_then(|mut values| values.next());
        Some(x11::owner(server, property, process_start))
    }
}

impl Connected {
    pub(super) fn new((conn, root, atoms): (RustConnection, u32, Atoms)) -> Self {
        let ewmh = supports_windows(&conn, root, &atoms);
        let screen = conn
            .setup()
            .roots
            .iter()
            .position(|screen| screen.root == root)
            .unwrap_or_default();
        let manager_selection = conn
            .intern_atom(false, format!("WM_S{screen}").as_bytes())
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map_or(x11rb::NONE, |reply| reply.atom);
        let names_processes = conn
            .res_query_version(1, 2)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|version| (version.server_major, version.server_minor) >= (1, 2));
        Self {
            conn,
            root,
            atoms,
            names_processes,
            manager_selection,
            restore_first: std::cell::Cell::new(Restore::Map),
            support: Support {
                management: ewmh,
                layout: ewmh,
                drag: ewmh,
                animation: ewmh,
                automation: ewmh,
            },
        }
    }
}

pub(crate) struct X11Desktop {
    x: Option<Connected>,
    known: BTreeMap<WindowId, Known>,
    /// Windows Nimble minimised to hide another Workspace. They stay in the
    /// window list while minimised; windows the user minimised do not.
    hidden: BTreeSet<WindowId>,
    asked_back: BTreeSet<WindowId>,
    unclaimed_since: Option<Instant>,
    /// When Nimble last asked to minimise each hidden window, since the
    /// window manager handles the request in its own time.
    requested: BTreeMap<WindowId, Instant>,
    homes: BTreeMap<WindowId, Rect>,
    /// The frame Nimble last asked each window to take.
    requested_frames: BTreeMap<WindowId, Rect>,
    /// Listed windows that were fullscreen, or maximised after Nimble placed
    /// them, at the last scan.
    covering: BTreeSet<WindowId>,
    glides: Glides<X11Glider>,
    app: Option<tauri::AppHandle>,
    /// Dialogs no rule brought in, held so their titles are read only while
    /// they are new.
    dialogs: BTreeMap<WindowId, Known>,
    dialog_rules: super::DialogRules,
}

/// Shared with the window watcher, which sees each change of active window
/// as it happens.
pub(super) static ASKED_FOCUS: x11::AskedFocus = x11::AskedFocus::new();

/// How long Nimble waits for the window manager to restore or
/// move a window.
const SETTLE: Duration = Duration::from_millis(600);
const MINIMISE_LIMIT: Duration = Duration::from_secs(2);
const START_LIMIT: Duration = Duration::from_secs(30);
const SUPPORT_LIMIT: Duration = Duration::from_secs(2);
const UNCLAIMED_LIMIT: Duration = Duration::from_secs(5);
const STEP: Duration = Duration::from_millis(250);
const POLL: Duration = Duration::from_millis(15);
const SETTLE_HOLD: Duration = Duration::from_millis(60);
const ASTRAY_HOLD: Duration = Duration::from_millis(200);
const HOME_HOLD: Duration = Duration::from_millis(12);
const REST: Rest = Rest {
    hold: SETTLE_HOLD,
    limit: SETTLE,
    poll: POLL,
};

/// Whether this session is X11 with a local display, and not Wayland even
/// with XWayland running.
pub(crate) fn x11_session() -> bool {
    crate::x11_client::local_display().is_some()
}

/// Connects quietly: tiling shows nothing when X11 cannot be reached.
pub(crate) fn connect() -> Option<(RustConnection, u32, Atoms)> {
    if !x11_session() {
        return None;
    }
    let (conn, root) = crate::x11_client::connect(None).ok()?;
    let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
    Some((conn, root, atoms))
}

fn supports_windows(conn: &RustConnection, root: u32, atoms: &Atoms) -> bool {
    let supported = crate::x11_client::values(conn, root, atoms._NET_SUPPORTED, AtomEnum::ATOM)
        .unwrap_or_default();
    [
        atoms._NET_CLIENT_LIST,
        atoms._NET_MOVERESIZE_WINDOW,
        atoms._NET_ACTIVE_WINDOW,
    ]
    .iter()
    .all(|atom| supported.contains(atom))
}

pub(crate) fn wait_for_window_manager() {
    let Some(x) = connect().map(Connected::new) else {
        return;
    };
    if x.support.management || !backoff::wait_until(|| x.managed(), START_LIMIT, STEP) {
        return;
    }
    let ready = || supports_windows(&x.conn, x.root, &x.atoms);
    backoff::wait_until(ready, SUPPORT_LIMIT, POLL);
}

fn wait_for_each(windows: &[u32], limit: Duration, mut done: impl FnMut(u32) -> bool) -> Vec<u32> {
    let mut left = windows.to_vec();
    while !left.is_empty() {
        let waiting = left.len();
        let progressed = || {
            left.retain(|&window| !done(window));
            left.len() < waiting
        };
        if !backoff::wait_until(progressed, limit, POLL) {
            break;
        }
    }
    left
}

impl Connected {
    fn values(&self, window: u32, property: Atom, kind: AtomEnum) -> Vec<u32> {
        crate::x11_client::values(&self.conn, window, property, kind).unwrap_or_default()
    }

    fn bytes(&self, window: u32, property: Atom, kind: Atom) -> Vec<u8> {
        crate::x11_client::bytes(&self.conn, window, property, kind)
    }

    fn first(&self, window: u32, property: Atom, kind: AtomEnum) -> Option<u32> {
        self.values(window, property, kind).first().copied()
    }

    fn clients(&self) -> Vec<u32> {
        self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)
    }

    /// The app's window inside a window manager frame, or the window itself.
    pub(super) fn client_in(&self, top_level: u32) -> Option<u32> {
        fn find(x: &Connected, window: u32, clients: &[u32], depth: u8) -> Option<u32> {
            if clients.contains(&window) {
                return Some(window);
            }
            let tree = x.conn.query_tree(window).ok()?.reply().ok()?;
            depth.checked_sub(1).and_then(|depth| {
                tree.children
                    .iter()
                    .find_map(|&child| find(x, child, clients, depth))
            })
        }
        find(self, top_level, &self.clients(), 3)
    }

    fn current_desktop(&self) -> Option<u32> {
        self.first(
            self.root,
            self.atoms._NET_CURRENT_DESKTOP,
            AtomEnum::CARDINAL,
        )
    }

    fn stated_pid(&self, window: u32) -> Option<u32> {
        self.first(window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL)
    }

    fn owner(&self, window: u32) -> Option<x11::Process> {
        self.ask_owner(window).read()
    }

    fn ask_owner(&self, window: u32) -> OwnerCookies<'_> {
        let specs = [ClientIdSpec {
            client: window,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        }];
        OwnerCookies {
            server: self
                .names_processes
                .then(|| self.conn.res_query_client_ids(&specs).ok())
                .flatten(),
            property: self
                .conn
                .get_property(
                    false,
                    window,
                    self.atoms._NET_WM_PID,
                    AtomEnum::CARDINAL,
                    0,
                    1,
                )
                .ok(),
        }
    }

    fn states(&self, window: u32) -> Vec<u32> {
        self.values(window, self.atoms._NET_WM_STATE, AtomEnum::ATOM)
    }

    fn minimised(&self, window: u32) -> bool {
        self.states(window)
            .contains(&self.atoms._NET_WM_STATE_HIDDEN)
    }

    fn managed(&self) -> bool {
        let owned = self
            .conn
            .get_selection_owner(self.manager_selection)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|reply| reply.owner != x11rb::NONE);
        let check = self.atoms._NET_SUPPORTING_WM_CHECK;
        owned
            || self
                .first(self.root, check, AtomEnum::WINDOW)
                .is_some_and(|window| self.first(window, check, AtomEnum::WINDOW) == Some(window))
    }

    fn unlisted(&self, window: u32) -> Option<x11::Unlisted> {
        let attributes = self.conn.get_window_attributes(window).ok()?;
        let state = self.first(window, self.atoms.WM_STATE, AtomEnum::ANY);
        let mapped = attributes.reply().ok()?.map_state != MapState::UNMAPPED;
        Some(x11::unlisted(state, mapped))
    }

    fn out_of_view(&self, window: u32) -> bool {
        self.minimised(window) || self.unlisted(window) == Some(x11::Unlisted::Withdrawn)
    }

    fn class(&self, window: u32) -> String {
        x11::wm_class(&self.bytes(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into()))
    }

    /// The process and candidate facts for every window, with every request
    /// sent before any reply is read, so a scan costs one round trip rather
    /// than several per window.
    fn facts(&self, windows: &[u32]) -> Vec<Facts> {
        let request = |window: u32, property: Atom, kind: AtomEnum| {
            self.conn
                .get_property(false, window, property, kind, 0, 1024)
                .ok()
        };
        let pending: Vec<_> = windows
            .iter()
            .map(|&window| {
                (
                    window,
                    self.ask_owner(window),
                    request(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING),
                    request(window, self.atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM),
                    request(window, self.atoms._NET_WM_STATE, AtomEnum::ATOM),
                    request(window, AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WINDOW),
                    request(window, self.atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL),
                    [
                        request(
                            window,
                            AtomEnum::WM_NORMAL_HINTS.into(),
                            AtomEnum::WM_SIZE_HINTS,
                        ),
                        request(window, self.atoms._MOTIF_WM_HINTS, AtomEnum::ANY),
                        request(window, self.atoms._GTK_FRAME_EXTENTS, AtomEnum::CARDINAL),
                    ],
                )
            })
            .collect();
        let values = |cookie: Option<x11rb::cookie::Cookie<'_, _, GetPropertyReply>>| -> Vec<u32> {
            cookie
                .and_then(|cookie| cookie.reply().ok())
                .and_then(|reply| reply.value32().map(Iterator::collect))
                .unwrap_or_default()
        };
        pending
            .into_iter()
            .filter_map(
                |(window, owner, class, kinds, states, transient, desktop, shape)| {
                    let class = class
                        .and_then(|cookie| cookie.reply().ok())
                        .map_or_else(String::new, |reply| x11::wm_class(&reply.value));
                    let kinds = values(kinds);
                    let states = values(states);
                    let transient = values(transient);
                    let desktop = values(desktop).first().copied();
                    let [hints, motif, shadow] = shape.map(values);
                    let owner = owner.read()?;
                    Some(Facts {
                        window,
                        owner,
                        class,
                        candidate: Candidate {
                            fixed_size: x11::fixed_size(&hints, &motif, &shadow),
                            ..self.candidate_from(owner.0, &kinds, &states, &transient, desktop)
                        },
                    })
                },
            )
            .collect()
    }

    fn candidate_from(
        &self,
        pid: u32,
        kinds: &[u32],
        states: &[u32],
        transient: &[u32],
        desktop: Option<u32>,
    ) -> Candidate {
        Candidate {
            normal_type: kinds.is_empty() || kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_NORMAL),
            dialog_type: kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_DIALOG),
            transient: transient.first().is_some_and(|owner| *owner != 0),
            skip_taskbar: states.contains(&self.atoms._NET_WM_STATE_SKIP_TASKBAR),
            fullscreen: states.contains(&self.atoms._NET_WM_STATE_FULLSCREEN),
            maximised: states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_HORZ)
                && states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_VERT),
            hidden: states.contains(&self.atoms._NET_WM_STATE_HIDDEN),
            desktop,
            fixed_size: false,
            own_process: pid == std::process::id(),
        }
    }

    fn same_window(&self, identity: &Identity) -> bool {
        let window = identity.number;
        let pid = u32::try_from(identity.pid).unwrap_or_default();
        self.owner(window) == Some((pid, identity.started))
            && (pid != x11::NO_PROCESS || self.class(window) == identity.identifier)
            && self.candidate(window, pid).recoverable_or_dialog()
    }

    fn candidate(&self, window: u32, pid: u32) -> Candidate {
        let kinds = self.values(window, self.atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM);
        let states = self.states(window);
        Candidate {
            normal_type: kinds.is_empty() || kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_NORMAL),
            dialog_type: kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_DIALOG),
            transient: self
                .first(window, AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WINDOW)
                .is_some_and(|owner| owner != 0),
            skip_taskbar: states.contains(&self.atoms._NET_WM_STATE_SKIP_TASKBAR),
            fullscreen: states.contains(&self.atoms._NET_WM_STATE_FULLSCREEN),
            maximised: states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_HORZ)
                && states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_VERT),
            hidden: states.contains(&self.atoms._NET_WM_STATE_HIDDEN),
            desktop: self.first(window, self.atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL),
            fixed_size: false,
            own_process: pid == std::process::id(),
        }
    }

    pub(super) fn extents(&self, window: u32) -> [i32; 4] {
        extents_from(self.values(window, self.atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL))
    }

    fn frames(&self, windows: &[u32]) -> Vec<Option<Rect>> {
        let pending: Vec<_> = windows
            .iter()
            .map(|&window| {
                (
                    self.conn
                        .get_property(
                            false,
                            window,
                            self.atoms._NET_FRAME_EXTENTS,
                            AtomEnum::CARDINAL,
                            0,
                            65_536,
                        )
                        .ok(),
                    self.conn.get_geometry(window).ok(),
                    self.conn
                        .translate_coordinates(window, self.root, 0, 0)
                        .ok(),
                )
            })
            .collect();
        pending
            .into_iter()
            .map(|(extents, geometry, position)| {
                let extents: Vec<u32> = extents
                    .and_then(|cookie| cookie.reply().ok())
                    .map(|reply| reply.value32().into_iter().flatten().collect())
                    .unwrap_or_default();
                let geometry = geometry.and_then(|cookie| cookie.reply().ok());
                let position = position.and_then(|cookie| cookie.reply().ok());
                let (geometry, position) = (geometry?, position?);
                Some(x11::outer_frame(
                    Rect {
                        x: i32::from(position.dst_x),
                        y: i32::from(position.dst_y),
                        width: i32::from(geometry.width),
                        height: i32::from(geometry.height),
                    },
                    extents_from(extents),
                ))
            })
            .collect()
    }

    /// The outer frame, decorations included. A minimised window keeps the
    /// frame it will come back to.
    fn frame(&self, window: u32) -> Option<Rect> {
        self.frame_within(window, self.extents(window))
    }

    /// The outer frame of a window whose decorations are already known, for
    /// reading it many times a second.
    pub(super) fn frame_within(&self, window: u32, extents: [i32; 4]) -> Option<Rect> {
        let geometry = self.conn.get_geometry(window).ok()?;
        let position = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .ok()?;
        let (geometry, position) = (geometry.reply().ok()?, position.reply().ok()?);
        Some(x11::outer_frame(
            Rect {
                x: i32::from(position.dst_x),
                y: i32::from(position.dst_y),
                width: i32::from(geometry.width),
                height: i32::from(geometry.height),
            },
            extents,
        ))
    }

    fn send_message(&self, window: u32, kind: Atom, data: [u32; 5]) -> Result<(), String> {
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ClientMessageEvent::new(32, window, kind, data),
            )
            .map_err(error)?;
        Ok(())
    }

    fn message(&self, window: u32, kind: Atom, data: [u32; 5]) -> Result<(), String> {
        self.send_message(window, kind, data)?;
        self.conn.flush().map_err(error)
    }

    fn end_drag(&self, window: u32) -> Result<(), String> {
        if self
            .pointer()
            .is_some_and(|(_, state)| x11::button_down(state))
        {
            self.message(
                window,
                self.atoms._NET_WM_MOVERESIZE,
                [0, 0, MOVERESIZE_CANCEL, 0, 0],
            )?;
        }
        Ok(())
    }

    /// The frame to report for a window asked to take `asked`. The steps the
    /// app resizes in are read each time, as a terminal's follow its font,
    /// and only for a window that is short of its size.
    pub(super) fn reported(&self, window: u32, frame: Rect, asked: Rect) -> Rect {
        let size = (asked.width, asked.height);
        if (frame.width, frame.height) == size {
            return frame;
        }
        let hints = self.values(
            window,
            AtomEnum::WM_NORMAL_HINTS.into(),
            AtomEnum::WM_SIZE_HINTS,
        );
        x11::rounded_up(frame, Some(size), x11::resize_steps(&hints))
    }

    pub(super) fn size_limits(&self, window: u32) -> x11::SizeLimits {
        let hints = self.values(
            window,
            AtomEnum::WM_NORMAL_HINTS.into(),
            AtomEnum::WM_SIZE_HINTS,
        );
        let extents = self.extents(window);
        x11::SizeLimits {
            smallest: x11::smallest_frame(&hints, extents),
            largest: x11::largest_frame(&hints, extents),
        }
    }

    pub(super) fn move_to(&self, window: u32, frame: Rect, extents: [i32; 4]) {
        // The window manager clamps the size to the app's size hints; the
        // manager reads the frame back on its next check.
        let _ = self.message(
            window,
            self.atoms._NET_MOVERESIZE_WINDOW,
            x11::move_resize(frame, extents),
        );
    }

    fn queue_move_to(&self, window: u32, frame: Rect, extents: [i32; 4]) {
        let _ = self.send_message(
            window,
            self.atoms._NET_MOVERESIZE_WINDOW,
            x11::move_resize(frame, extents),
        );
    }

    fn flush(&self) {
        let _ = self.conn.flush();
    }

    /// A maximised window ignores moves, so it goes back to its own size
    /// first.
    fn unmaximise(&self, window: u32) {
        let states = self.states(window);
        let (across, down) = (
            self.atoms._NET_WM_STATE_MAXIMIZED_HORZ,
            self.atoms._NET_WM_STATE_MAXIMIZED_VERT,
        );
        if states.contains(&across) || states.contains(&down) {
            let _ = self.message(
                window,
                self.atoms._NET_WM_STATE,
                [STATE_REMOVE, across, down, 2, 0],
            );
        }
    }

    /// The pointer's position and the buttons and modifier keys held, even
    /// while the window manager holds the pointer for a drag.
    pub(super) fn pointer(&self) -> Option<((i32, i32), u16)> {
        let pointer = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some((
            (i32::from(pointer.root_x), i32::from(pointer.root_y)),
            u16::from(pointer.mask),
        ))
    }

    pub(super) fn hover_input(&self) -> (bool, Option<(i32, i32)>, Option<bool>) {
        let keymap = self.conn.query_keymap().ok();
        let pointer = self.conn.query_pointer(self.root).ok();
        let key_down = keymap
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|keymap| keymap.keys.iter().any(|byte| *byte != 0));
        let (at, button) = match pointer.and_then(|cookie| cookie.reply().ok()) {
            Some(pointer) => (
                Some((i32::from(pointer.root_x), i32::from(pointer.root_y))),
                Some(x11::button_down(u16::from(pointer.mask))),
            ),
            None => (None, None),
        };
        (key_down, at, button)
    }

    /// A keyboard key is down.
    pub(super) fn key_down(&self) -> bool {
        self.conn
            .query_keymap()
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|keymap| keymap.keys.iter().any(|byte| *byte != 0))
    }

    /// The top-level window under the pointer is a menu or popup: those are
    /// override-redirect, as are Nimble's own panels.
    pub(super) fn pointer_holds(&self) -> super::pointer::Holds {
        let surface = self
            .conn
            .query_pointer(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .filter(|pointer| pointer.child != x11rb::NONE)
            .and_then(|pointer| self.conn.get_window_attributes(pointer.child).ok())
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|attributes| attributes.override_redirect);
        super::pointer::Holds {
            surface,
            ..Default::default()
        }
    }

    fn takes_clicks(&self, window: u32) -> bool {
        self.conn
            .shape_get_rectangles(window, SK::INPUT)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_none_or(|input| !input.rectangles.is_empty())
    }

    fn shown_front_to_back(&self) -> Vec<(u32, Rect)> {
        let current = self.current_desktop();
        let stacking = self.values(
            self.root,
            self.atoms._NET_CLIENT_LIST_STACKING,
            AtomEnum::WINDOW,
        );
        let shown: Vec<u32> = self
            .facts(&stacking)
            .into_iter()
            .rev()
            .filter(|Facts { candidate, .. }| {
                !candidate.hidden
                    && (candidate.desktop == Some(x11::ALL_DESKTOPS)
                        || candidate.on_desktop(current))
            })
            .map(|facts| facts.window)
            .collect();
        let frames = self.frames(&shown);
        shown
            .into_iter()
            .zip(frames)
            .filter_map(|(window, frame)| Some((window, frame?)))
            .collect()
    }

    pub(super) fn move_pointer(&self, (x, y): (i32, i32)) -> Result<(), String> {
        let coordinate = |value: i32| {
            i16::try_from(value).map_err(|_| "The pointer can't go there.".to_string())
        };
        let error = |error: x11rb::errors::ConnectionError| {
            format!("The X server didn't move the pointer. {error}")
        };
        self.conn
            .warp_pointer(
                x11rb::NONE,
                self.root,
                0,
                0,
                0,
                0,
                coordinate(x)?,
                coordinate(y)?,
            )
            .map_err(error)?;
        self.conn.flush().map_err(error)
    }

    /// Listens for `Escape` while a window is dragged. Raw key presses
    /// arrive even while the window manager holds the keyboard.
    pub(super) fn watch_escape(&self, watch: bool) {
        let mask = if watch {
            XIEventMask::RAW_KEY_PRESS
        } else {
            XIEventMask::default()
        };
        let events = xinput::EventMask {
            deviceid: u16::from(Device::ALL_MASTER),
            mask: vec![mask],
        };
        let _ = self
            .conn
            .xinput_xi_query_version(2, 1)
            .and_then(|_| self.conn.xinput_xi_select_events(self.root, &[events]))
            .and_then(|_| self.conn.flush());
    }

    /// Whether `Escape` was pressed since the last look.
    pub(super) fn escape_pressed(&self) -> bool {
        let mut pressed = false;
        while let Ok(Some(event)) = self.conn.poll_for_event() {
            if let Event::XinputRawKeyPress(key) = event {
                pressed |= self.is_escape(key.detail);
            }
        }
        pressed
    }

    fn is_escape(&self, code: u32) -> bool {
        const ESCAPE: u32 = 0xff1b;
        u8::try_from(code)
            .ok()
            .and_then(|code| self.conn.get_keyboard_mapping(code, 1).ok()?.reply().ok())
            .is_some_and(|keys| keys.keysyms.first() == Some(&ESCAPE))
    }

    fn desktop(&self, window: u32) -> Option<u32> {
        self.first(window, self.atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL)
    }

    fn wait_still(&self, windows: &[u32]) {
        self.wait_home(windows, None);
    }

    fn wait_home(&self, windows: &[u32], homes: Option<Vec<Option<Rect>>>) {
        let frames = || -> Result<Vec<_>, std::convert::Infallible> { Ok(self.frames(windows)) };
        let Ok(()) = backoff::wait_home(&SystemClock, &REST, homes.as_ref(), HOME_HOLD, frames);
    }

    fn wait_minimised(&self, windows: &[u32], minimised: bool, limit: Duration) -> Vec<u32> {
        wait_for_each(windows, limit, |window| {
            self.out_of_view(window) == minimised
        })
    }

    fn show_after_late_minimise(&self, late: &[u32], active: Option<u32>) -> Result<(), String> {
        let current = self.current_desktop();
        let (last, others): (Vec<u32>, Vec<u32>) =
            late.iter().partition(|&&window| Some(window) == active);
        for window in others.into_iter().chain(last) {
            let desktop = self.desktop(window);
            if desktop.is_none() || desktop == current {
                self.message(
                    window,
                    self.atoms._NET_ACTIVE_WINDOW,
                    [2, CURRENT_TIME, 0, 0, 0],
                )?;
            } else {
                self.message(
                    window,
                    self.atoms._NET_WM_STATE,
                    [STATE_REMOVE, self.atoms._NET_WM_STATE_HIDDEN, 0, 2, 0],
                )?;
            }
        }
        Ok(())
    }

    /// Brings back minimised windows without moving them to another virtual
    /// desktop or switching the user's desktop. Window managers differ, so
    /// it asks the EWMH way first, then the ICCCM way, then activates them.
    /// Returns the windows that did not come back.
    fn restore(&self, windows: &[u32]) -> Result<Vec<u32>, String> {
        let current = self.current_desktop();
        let desktops: Vec<_> = windows
            .iter()
            .map(|&window| (window, self.desktop(window)))
            .collect();
        let methods = match self.restore_first.get() {
            Restore::Map => [Restore::Map, Restore::State],
            Restore::State => [Restore::State, Restore::Map],
        };
        let mut left = windows.to_vec();
        for method in methods {
            for &window in &left {
                let withdrawn = self.unlisted(window) == Some(x11::Unlisted::Withdrawn);
                match method {
                    _ if withdrawn => {}
                    Restore::Map => {
                        self.conn.map_window(window).map_err(error)?;
                        self.conn.flush().map_err(error)?;
                    }
                    Restore::State => self.message(
                        window,
                        self.atoms._NET_WM_STATE,
                        [STATE_REMOVE, self.atoms._NET_WM_STATE_HIDDEN, 0, 2, 0],
                    )?,
                }
            }
            let asked = left.len();
            left = self.wait_minimised(&left, false, STEP);
            if asked == windows.len() && left.len() < asked {
                self.restore_first.set(method);
            }
            if left.is_empty() {
                break;
            }
        }
        for &(window, desktop) in &desktops {
            if left.contains(&window) && (desktop.is_none() || desktop == current) {
                self.message(
                    window,
                    self.atoms._NET_ACTIVE_WINDOW,
                    [2, CURRENT_TIME, 0, 0, 0],
                )?;
                if self.wait_minimised(&[window], false, SETTLE).is_empty() {
                    left.retain(|&one| one != window);
                }
            }
        }
        // Some window managers move a restored window to the current
        // desktop or switch to the window's; undo either.
        for (window, desktop) in desktops {
            if let Some(desktop) = desktop
                && self.desktop(window) != Some(desktop)
            {
                let _ = self.message(window, self.atoms._NET_WM_DESKTOP, [desktop, 2, 0, 0, 0]);
            }
        }
        if let Some(current) = current
            && self.current_desktop() != Some(current)
        {
            let _ = self.message(
                self.root,
                self.atoms._NET_CURRENT_DESKTOP,
                [current, CURRENT_TIME, 0, 0, 0],
            );
        }
        Ok(left)
    }

    fn hide_again(&self, hidden: &[u32]) -> Result<bool, String> {
        let states = self.atoms._NET_WM_STATE;
        let pending: Vec<_> = hidden
            .iter()
            .map(|&window| {
                let states = self
                    .conn
                    .get_property(false, window, states, AtomEnum::ATOM, 0, 1024);
                (window, states.ok())
            })
            .collect();
        let hidden_state = self.atoms._NET_WM_STATE_HIDDEN;
        let mut back: Vec<u32> = pending
            .into_iter()
            .filter_map(|(window, states)| {
                let states = states?.reply().ok()?;
                let minimised = states
                    .value32()
                    .is_some_and(|mut states| states.any(|state| state == hidden_state));
                (!minimised).then_some(window)
            })
            .collect();
        back.retain(|&window| !self.out_of_view(window));
        for &window in &back {
            self.message(
                window,
                self.atoms.WM_CHANGE_STATE,
                [ICONIC_STATE, 0, 0, 0, 0],
            )?;
        }
        self.wait_minimised(&back, true, SETTLE);
        Ok(!back.is_empty())
    }

    fn active(&self) -> Option<u32> {
        self.first(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
            .filter(|&window| window != 0)
            .map(crate::bar::x11_app_behind)
    }

    fn describe(&self, window: u32, (pid, started): x11::Process, class: String) -> Known {
        let title = self.title(window);
        let app = crate::workspace::app_of_pid(pid);
        Known {
            pid,
            started,
            name: app_name(app.as_ref(), &class),
            app,
            class,
            title,
            seen: std::time::Instant::now(),
            normal: false,
        }
    }

    /// A window's `_NET_WM_NAME`.
    fn title(&self, window: u32) -> String {
        let name = self.bytes(window, self.atoms._NET_WM_NAME, self.atoms.UTF8_STRING);
        String::from_utf8_lossy(&name).into_owned()
    }

    fn manager_name(&self) -> Option<String> {
        let check = self.first(
            self.root,
            self.atoms._NET_SUPPORTING_WM_CHECK,
            AtomEnum::WINDOW,
        )?;
        let name = self.bytes(check, self.atoms._NET_WM_NAME, self.atoms.UTF8_STRING);
        (!name.is_empty()).then(|| String::from_utf8_lossy(&name).into_owned())
    }
}

fn error(error: impl std::fmt::Display) -> String {
    format!("The X11 window manager did not take the request. {error}")
}

fn extents_from(values: Vec<u32>) -> [i32; 4] {
    <[u32; 4]>::try_from(values)
        .map(|values| values.map(|value| value.min(4096) as i32))
        .unwrap_or_default()
}

fn app_name(app: Option<&AppId>, class: &str) -> String {
    let entry = match app {
        Some(AppId::DesktopId { id }) => Some(id.as_str()),
        _ => None,
    };
    x11::app_name(entry, class)
}

fn process_start(pid: u32) -> Option<(u64, u64)> {
    x11::start_time(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

struct Facts {
    window: u32,
    owner: x11::Process,
    class: String,
    candidate: Candidate,
}

/// A window one scan lists: its handle, what Nimble knows about it, and
/// whether it is fixed-size and a dialog.
type Listed = (u32, Known, bool, bool);

fn window(id: WindowId) -> Option<u32> {
    u32::try_from(id).ok()
}

impl X11Desktop {
    pub(crate) fn new() -> Self {
        Self {
            x: connect().map(Connected::new),
            known: BTreeMap::new(),
            hidden: BTreeSet::new(),
            asked_back: BTreeSet::new(),
            unclaimed_since: None,
            requested: BTreeMap::new(),
            homes: BTreeMap::new(),
            requested_frames: BTreeMap::new(),
            covering: BTreeSet::new(),
            glides: Glides::new(X11Glider::default()),
            app: None,
            dialogs: BTreeMap::new(),
            dialog_rules: super::DialogRules::default(),
        }
    }

    fn listed(&self, number: u32) -> bool {
        self.x.as_ref().is_some_and(|x| {
            x.clients().contains(&number)
                || match x.unlisted(number) {
                    Some(x11::Unlisted::Unclaimed) => true,
                    Some(x11::Unlisted::Withdrawn) => self.hidden.contains(&WindowId::from(number)),
                    None => false,
                }
        })
    }

    pub(crate) fn with_app(app: tauri::AppHandle) -> Self {
        Self {
            app: Some(app),
            ..Self::new()
        }
    }

    fn x(&self) -> Result<&Connected, String> {
        self.x
            .as_ref()
            .ok_or_else(|| "Nimble could not reach the X11 display.".into())
    }

    fn learn(&mut self, window: u32, owner: x11::Process, class: String) -> Option<Known> {
        let id = WindowId::from(window);
        if let Some(known) = self.known.get_mut(&id)
            && known.belongs_to(owner, |known| known == class)
        {
            if let Some(x) = self.x.as_ref() {
                known.watch_title(std::time::Instant::now(), || x.title(window));
            }
            if known.class != class {
                known.name = app_name(known.app.as_ref(), &class);
                known.class = class;
            }
            return Some(known.clone());
        }
        let known = self.x.as_ref()?.describe(window, owner, class);
        self.known.insert(id, known.clone());
        Some(known)
    }

    fn unclaimed(&self, clients: &[u32]) -> Vec<u32> {
        let Some(x) = self.x.as_ref() else {
            return Vec::new();
        };
        self.known
            .keys()
            .filter_map(|&id| window(id))
            .filter(|window| !clients.contains(window))
            .filter(|&window| x.unlisted(window) == Some(x11::Unlisted::Unclaimed))
            .collect()
    }

    /// One pass over the client list: the windows to tile on the current
    /// virtual desktop, and every window recovery can find on any desktop.
    /// A dialog is listed only when a float rule brings it in, or while
    /// Nimble has it hidden.
    fn scan(&mut self) -> (Vec<Listed>, BTreeSet<WindowId>) {
        let Some(clients) = self.x.as_ref().map(Connected::clients) else {
            return (Vec::new(), BTreeSet::new());
        };
        let unclaimed = self.unclaimed(&clients);
        let Some(x) = self.x.as_ref() else {
            return (Vec::new(), BTreeSet::new());
        };
        let current = x.current_desktop();
        let mut found = x.facts(&clients);
        let unclaimed_hidden: Vec<u32> = unclaimed
            .iter()
            .copied()
            .filter(|&window| self.hidden.contains(&WindowId::from(window)))
            .collect();
        found.extend(x.facts(&unclaimed_hidden).into_iter().map(|mut facts| {
            facts.candidate.hidden = true;
            facts
        }));
        let mut listed = Vec::new();
        let mut live = BTreeSet::from_iter(unclaimed.into_iter().map(WindowId::from));
        let mut dialogs = BTreeSet::new();
        self.covering.clear();
        for Facts {
            window,
            owner,
            class,
            mut candidate,
        } in found
        {
            let id = WindowId::from(window);
            if self.known.get(&id).is_some_and(Known::settled_normal) {
                candidate.transient = false;
            }
            let mut hidden = self.hidden.contains(&id);
            let requested = self.requested.get(&id).map(Instant::elapsed);
            if candidate.hidden {
                self.requested.remove(&id);
            }
            if hidden && !x11::still_hidden(candidate.hidden, requested) {
                self.hidden.remove(&id);
                self.requested.remove(&id);
                hidden = false;
            }
            let dialog = candidate.dialog() && !candidate.recoverable();
            if !candidate.recoverable() && !(dialog && (hidden || !self.dialog_rules.is_empty())) {
                continue;
            }
            if dialog && let Some(held) = self.dialogs.remove(&id) {
                self.known.entry(id).or_insert(held);
            }
            let Some(known) = self.learn(window, owner, class) else {
                continue;
            };
            if let Some(known) = self.known.get_mut(&id) {
                known.normal = !dialog;
            }
            let fixed_size = candidate.fixed_size && !candidate.fullscreen;
            if dialog
                && !hidden
                && !self
                    .dialog_rules
                    .floats(Self::observed(id, &known, fixed_size, true, Rect::default()).app())
            {
                if let Some(held) = self.known.remove(&id) {
                    self.dialogs.insert(id, held);
                }
                dialogs.insert(id);
                continue;
            }
            live.insert(id);
            if candidate.listed(current, hidden)
                || (dialog && candidate.listed_dialog(current, hidden))
            {
                if candidate.fullscreen
                    || (candidate.maximised && self.requested_frames.contains_key(&id))
                {
                    self.covering.insert(id);
                }
                listed.push((window, known, fixed_size, dialog));
            }
        }
        self.dialogs.retain(|id, _| dialogs.contains(id));
        (listed, live)
    }

    fn handle(&self, id: WindowId) -> Result<u32, String> {
        let known = self
            .known
            .get(&id)
            .ok_or("The window is no longer known.")?;
        let window = window(id).ok_or("The window is no longer known.")?;
        let x = self.x()?;
        let same = x
            .owner(window)
            .is_some_and(|owner| known.belongs_to(owner, |class| x.class(window) == class));
        if !same {
            return Err("The window closed.".into());
        }
        Ok(window)
    }

    fn reported(&self, id: WindowId, frame: Rect) -> Rect {
        match (&self.x, window(id), self.requested_frames.get(&id)) {
            (Some(x), Some(window), Some(asked)) => x.reported(window, frame, *asked),
            _ => frame,
        }
    }

    fn observed(
        id: WindowId,
        known: &Known,
        fixed_size: bool,
        dialog: bool,
        frame: Rect,
    ) -> Observed {
        Observed {
            id,
            bundle_id: None,
            app_ids: x11::app_ids(known.app.clone(), &known.class),
            app_name: known.name.as_str().into(),
            traits: WindowTraits {
                class: known.class.clone(),
                title: known.title.clone(),
                fixed_size,
                dialog,
            },
            frame,
        }
    }
}

impl Desktop for X11Desktop {
    fn support(&self) -> Support {
        self.x.as_ref().map_or(Support::NONE, |x| x.support)
    }

    fn covering(&self) -> BTreeSet<WindowId> {
        self.covering.clone()
    }

    fn resized_by_hand(&self) -> Option<BTreeSet<WindowId>> {
        super::x11_watch::held_by_hand()
    }

    fn set_dialog_rules(&mut self, rules: super::DialogRules) {
        self.dialog_rules = rules;
    }

    fn hiding(&self) -> Hiding {
        Hiding::Minimise
    }

    fn minimised(&self, id: WindowId) -> Result<bool, String> {
        let window = self.handle(id)?;
        Ok(self.x()?.out_of_view(window))
    }

    fn set_minimised(&mut self, id: WindowId, minimise: bool) -> Result<(), String> {
        self.set_all_minimised(&[id], minimise)
    }

    fn set_all_minimised(&mut self, ids: &[WindowId], minimise: bool) -> Result<(), String> {
        let windows = ids
            .iter()
            .map(|&id| self.handle(id))
            .collect::<Result<Vec<_>, _>>()?;
        drop(self.glides.stop(ids.iter().copied()));
        let x = self
            .x
            .as_ref()
            .ok_or("Nimble could not reach the X11 display.")?;
        if minimise {
            // ICCCM asks the window manager to iconify the windows, which it
            // does in its own time.
            let active = x.active();
            let frames = x.frames(&windows);
            for (&id, &window) in ids.iter().zip(&windows) {
                self.hidden.insert(id);
                self.asked_back.remove(&id);
                self.requested.insert(id, Instant::now());
                x.end_drag(window)?;
                x.message(window, x.atoms.WM_CHANGE_STATE, [ICONIC_STATE, 0, 0, 0, 0])?;
            }
            let late = x.wait_minimised(&windows, true, MINIMISE_LIMIT);
            if !late.is_empty() {
                self.asked_back.extend(ids);
                x.show_after_late_minimise(&late, active)?;
                return Err("The X11 window manager did not minimise the window.".into());
            }
            for (id, frame) in ids.iter().zip(frames) {
                self.requested.remove(id);
                match frame {
                    Some(frame) => self.homes.insert(*id, frame),
                    None => self.homes.remove(id),
                };
            }
            return Ok(());
        }
        let bar_hold = crate::bar::x11_hold_for_restore();
        let homes: Option<Vec<_>> = ids
            .iter()
            .map(|id| self.homes.get(id).copied().map(Some))
            .collect();
        self.asked_back.extend(ids);
        let mut left = x.restore(&windows)?;
        x.wait_home(&windows, homes.filter(|_| !bar_hold.bar_has_keyboard()));
        let along: Vec<u32> = self
            .hidden
            .iter()
            .filter(|id| !self.asked_back.contains(id))
            .filter_map(|&id| window(id))
            .collect();
        if x.hide_again(&along)? {
            left = x.restore(&windows)?;
            x.wait_still(&windows);
        }
        drop(bar_hold);
        for (id, window) in ids.iter().zip(&windows) {
            if !left.contains(window) {
                self.hidden.remove(id);
                self.asked_back.remove(id);
                self.requested.remove(id);
            }
        }
        if left.is_empty() {
            Ok(())
        } else {
            Err("The X11 window manager did not bring the window back.".into())
        }
    }

    fn complete_windows(&mut self) -> Result<Vec<Observed>, String> {
        self.glides.land(SETTLE);
        self.windows()
    }

    fn settle(&mut self) -> Result<bool, String> {
        self.glides.land(SETTLE);
        let shown: Vec<u32> = self
            .scan()
            .0
            .into_iter()
            .map(|(window, ..)| window)
            .collect();
        let Some(x) = self.x.as_ref() else {
            return Ok(false);
        };
        x.wait_still(&shown);
        Ok(true)
    }

    fn away(&mut self) -> bool {
        let Some(x) = self.x.as_ref().filter(|x| x.support.management) else {
            return false;
        };
        if !x.managed() {
            return true;
        }
        if self.unclaimed(&x.clients()).is_empty() {
            self.unclaimed_since = None;
            return false;
        }
        let since = *self.unclaimed_since.get_or_insert_with(Instant::now);
        since.elapsed() < UNCLAIMED_LIMIT
    }

    fn still_open(&self, id: WindowId) -> bool {
        let Some((x, window)) = self.x.as_ref().zip(window(id)) else {
            return false;
        };
        !x.clients().contains(&window) && x.unlisted(window) == Some(x11::Unlisted::Unclaimed)
    }

    fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        self.known
            .keys()
            .map(|&id| (id, WindowHandle::new(id)))
            .collect()
    }

    fn identify(&mut self, pid: i32, handle: &WindowHandle) -> Result<WindowId, String> {
        let id = *handle
            .native::<WindowId>()
            .ok_or("Window identity is unavailable.")?;
        let pid = u32::try_from(pid).map_err(|_| "Window identity is unavailable.")?;
        let window = window(id).ok_or("Window identity is unavailable.")?;
        let x = self.x()?;
        let owner = x
            .owner(window)
            .filter(|owner| owner.0 == pid || x.stated_pid(window) == Some(pid))
            .ok_or("Window identity is unavailable.")?;
        let class = x.class(window);
        self.learn(window, owner, class)
            .ok_or("Window identity is unavailable.")?;
        Ok(id)
    }

    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        self.x()?;
        let (windows, live) = self.scan();
        self.known.retain(|id, _| live.contains(id));
        self.hidden.retain(|id| live.contains(id));
        self.asked_back.retain(|id| live.contains(id));
        self.homes.retain(|id, _| live.contains(id));
        self.requested.retain(|id, _| live.contains(id));
        self.requested_frames.retain(|id, _| live.contains(id));
        let x = self.x()?;
        let listed: Vec<u32> = windows.iter().map(|(window, ..)| *window).collect();
        let frames = x.frames(&listed);
        Ok(windows
            .into_iter()
            .zip(frames)
            .filter_map(|((window, known, fixed_size, dialog), frame)| {
                let id = WindowId::from(window);
                let frame = self.reported(id, frame?);
                Some(Self::observed(id, &known, fixed_size, dialog, frame))
            })
            .collect())
    }

    fn focused(&self) -> Result<WindowId, String> {
        let active = self.x()?.active().map(WindowId::from);
        ASKED_FOCUS
            .focused(active, Instant::now())
            .filter(|id| self.known.contains_key(id))
            .ok_or_else(|| "No eligible focused window.".into())
    }

    fn focused_unlisted(&self) -> Option<Observed> {
        let x = self.x.as_ref()?;
        let window = x.active()?;
        let id = WindowId::from(window);
        let owner = x.owner(window)?;
        if self.known.contains_key(&id) || !x.candidate(window, owner.0).dialog() {
            return None;
        }
        let known = x.describe(window, owner, x.class(window));
        Some(Self::observed(id, &known, false, true, Rect::default()))
    }

    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        let x = self.x.as_ref()?;
        let window = x.active()?;
        let id = WindowId::from(window);
        let known = self.known.get(&id);
        let app = known.map_or_else(
            || crate::workspace::app_of_pid(x.owner(window)?.0),
            |known| known.app.clone(),
        );
        let class = known.map_or_else(|| x.class(window), |known| known.class.clone());
        let name = known.map_or_else(
            || app_name(app.as_ref(), &class),
            |known| known.name.clone(),
        );
        Some(FocusedWindowApp {
            window: known.map(|_| id),
            name: Some(name),
            bundle_id: None,
            app_ids: x11::app_ids(app, &class),
        })
    }

    fn reports_no_active_window(&self) -> bool {
        self.x.as_ref().is_some_and(|x| x.active().is_none())
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        self.x.as_ref()?.pointer().map(|(position, _)| position)
    }

    fn pointer_moves(&self) -> Result<(), String> {
        self.x
            .as_ref()
            .map(|_| ())
            .ok_or_else(|| super::pointer::STUCK.into())
    }

    fn focus_follows_pointer(&self) -> bool {
        self.x.is_some()
    }

    fn key_down(&self) -> bool {
        self.x.as_ref().is_some_and(Connected::key_down)
    }

    fn hover_input(&self) -> (bool, Option<(i32, i32)>, Option<bool>) {
        self.x
            .as_ref()
            .map_or((false, None, None), Connected::hover_input)
    }

    fn pointer_holds(&self, _: (i32, i32)) -> super::pointer::Holds {
        self.x
            .as_ref()
            .map(Connected::pointer_holds)
            .unwrap_or_default()
    }

    fn covered(&self, at: (i32, i32), _: WindowId) -> bool {
        self.x.as_ref().is_some_and(|x| {
            x11::covered(
                x.shown_front_to_back(),
                at,
                |window| x.takes_clicks(window),
                |window| self.known.contains_key(&WindowId::from(window)),
            )
        })
    }

    fn move_pointer(&self, at: (i32, i32)) -> Result<(), String> {
        self.x
            .as_ref()
            .ok_or(super::pointer::STUCK)?
            .move_pointer(at)
    }

    /// While a button is held the user may be dragging a window, so it is
    /// not laid out under them.
    fn button_down(&self) -> bool {
        self.x
            .as_ref()
            .and_then(Connected::pointer)
            .is_some_and(|(_, state)| x11::button_down(state))
    }

    fn window_number(&self, id: WindowId) -> Option<u32> {
        self.known.get(&id).and_then(|_| window(id))
    }

    fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
        let x = self.x.as_ref()?;
        let stacking = x.values(x.root, x.atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW);
        x11::front(&stacking, candidates)
    }

    fn front_to_back(&self, ids: &[WindowId]) -> Vec<WindowId> {
        let Some(x) = self.x.as_ref() else {
            return Vec::new();
        };
        x.values(x.root, x.atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW)
            .into_iter()
            .rev()
            .map(u64::from)
            .filter(|id| ids.contains(id))
            .collect()
    }

    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        let window = self.handle(id)?;
        self.x()?
            .frame(window)
            .map(|frame| self.reported(id, frame))
            .ok_or_else(|| "Window frame is unavailable.".into())
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        let window = self.handle(id)?;
        let x = self.x()?;
        if crate::bar::x11_focus_behind(window) {
            return Ok(());
        }
        // Before the request, so the watcher cannot see the answer first.
        ASKED_FOCUS.ask(id, Instant::now());
        // Source 2 says a pager-like tool asked, so the window manager does
        // not apply focus-stealing prevention.
        x.message(
            window,
            x.atoms._NET_ACTIVE_WINDOW,
            [2, CURRENT_TIME, 0, 0, 0],
        )
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        let window = self.handle(id)?;
        let x = self.x()?;
        // Above, with no sibling.
        x.message(window, x.atoms._NET_RESTACK_WINDOW, [2, 0, 0, 0, 0])
    }

    fn raises_arrive_late(&self) -> bool {
        true
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        let window = self.handle(id)?;
        let x = self.x()?;
        x.message(
            window,
            x.atoms._NET_CLOSE_WINDOW,
            [CURRENT_TIME, 2, 0, 0, 0],
        )
    }

    fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        Some(self.known.keys().copied().collect())
    }

    fn isolation_topology(&self) -> Result<Topology, String> {
        display_topology(self.x()?)
    }

    fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
        let known = self.known.get(&id).ok_or(IdentityError::Window {
            number: None,
            reason: "This window has no recoverable identity.",
        })?;
        let number = window(id).ok_or(IdentityError::Window {
            number: None,
            reason: "This window has no recoverable identity.",
        })?;
        self.handle(id).map_err(|_| IdentityError::Window {
            number: Some(number),
            reason: "The window closed.",
        })?;
        Ok(Identity {
            pid: known.pid as i32,
            started: known.started,
            bundle_id: x11::recovery_key(
                known.app.as_ref().map(crate::workspace::app_key),
                &known.class,
                &std::fs::read_to_string(format!("/proc/{}/comm", known.pid)).unwrap_or_default(),
                known.pid,
            ),
            identifier: known.class.clone(),
            number,
        })
    }

    fn resolve_isolation(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        let id = WindowId::from(identity.number);
        let pid = u32::try_from(identity.pid).unwrap_or_default();
        let listed = self.listed(identity.number);
        let Some(x) = self.x.as_ref() else {
            return Err(IdentityError::Read(
                "Nimble could not reach the X11 display.".into(),
            ));
        };
        let window = identity.number;
        if !listed || !x.same_window(identity) {
            return Ok(None);
        }
        // A window recovery recorded and still minimised is one Nimble hid,
        // including after a restart and on another virtual desktop.
        let hidden = x.out_of_view(window);
        let class = x.class(window);
        if self.learn(window, (pid, identity.started), class).is_none() {
            return Ok(None);
        }
        if hidden {
            self.hidden.insert(id);
        }
        let frame =
            self.x().ok().and_then(|x| x.frame(window)).ok_or_else(|| {
                IdentityError::Read("Could not read a hidden window's frame.".into())
            })?;
        Ok(Some((id, frame)))
    }

    fn isolation_window_open(&mut self, identity: &Identity) -> bool {
        self.x
            .as_ref()
            .is_none_or(|x| self.listed(identity.number) && x.same_window(identity))
    }

    fn isolation_window_visible(&self, identity: &Identity, _: &Topology) -> bool {
        self.x.as_ref().is_some_and(|x| {
            x.clients().contains(&identity.number) && !x.minimised(identity.number)
        })
    }

    /// Moves the windows, then waits for the window manager to finish so
    /// frames read back right away are the new ones. A window whose size
    /// hints keep it from the exact frame stops changing instead.
    fn place(&mut self, moves: &[Move]) -> Result<(), String> {
        let windows: Vec<(u32, Rect)> = moves
            .iter()
            .filter_map(|change| Some((self.handle(change.id).ok()?, change.frame)))
            .collect();
        let handles: Vec<u32> = windows.iter().map(|(window, _)| *window).collect();
        let frames = |x: &Connected| -> Vec<Option<Rect>> { x.frames(&handles) };
        // A glide still moving a window would read as the window settling.
        drop(self.glides.stop(moves.iter().map(|change| change.id)));
        let before = frames(self.x()?);
        // A window manager still settling a restored window can drop the
        // first request, so it is sent once more if the windows never move.
        for _ in 0..2 {
            self.apply(moves);
            let x = self.x()?;
            let settled = backoff::wait_settled(
                &SystemClock,
                &REST,
                &before,
                |now| x11::all_reached(&windows, now),
                ASTRAY_HOLD,
                || frames(x),
            );
            if settled {
                return Ok(());
            }
        }
        Ok(())
    }

    fn gliding(&self) -> BTreeSet<WindowId> {
        self.glides.gliding()
    }

    fn land_glides(&mut self, _: &[Move]) {
        self.glides.land(SETTLE);
    }

    fn finished_glides(&mut self) -> Vec<(WindowId, Rect)> {
        self.glides.finished_glides()
    }

    fn apply_animated(&mut self, moves: &[Move], animation: &AnimationConfig) {
        if moves.is_empty() {
            return;
        }
        if !animation.enabled() || reduced_motion() {
            self.apply(moves);
            return;
        }
        let Some(x) = self.x.as_ref() else {
            return;
        };
        let now = Instant::now();
        let mut instant = Vec::new();
        for change in moves {
            let Ok(window) = self.handle(change.id) else {
                continue;
            };
            x.unmaximise(window);
            let extents = x.extents(window);
            let Some(live) = x.frame_within(window, extents) else {
                continue;
            };
            let flying = Flying::new(window, extents);
            if self
                .glides
                .begin(change.id, flying, (live, change.frame), animation, now)
            {
                self.requested_frames.insert(change.id, change.frame);
            } else {
                instant.push(*change);
            }
        }
        if !instant.is_empty() {
            self.apply(&instant);
        }
        self.glides.run(Landed);
    }

    fn layout_change(&self) -> Option<crate::highlight::LayoutChange> {
        self.app.as_ref().map(crate::highlight::begin_layout_change)
    }

    fn apply(&mut self, moves: &[Move]) {
        drop(self.glides.stop(moves.iter().map(|change| change.id)));
        let Some(x) = self.x.as_ref() else {
            return;
        };
        let mut queued = false;
        for change in moves {
            let Ok(window) = self.handle(change.id) else {
                continue;
            };
            x.unmaximise(window);
            let extents = x.extents(window);
            // Openbox ignores a request it thinks it has already met, as it
            // does after Escape puts a dragged window back a little off.
            let repeated =
                self.requested_frames.insert(change.id, change.frame) == Some(change.frame);
            if repeated
                && x.frame_within(window, extents).is_some_and(|live| {
                    !x.reported(window, live, change.frame)
                        .near(change.frame, super::TOLERANCE)
                })
            {
                let beside = Rect {
                    y: change.frame.y + 1,
                    ..change.frame
                };
                x.queue_move_to(window, beside, extents);
            }
            x.queue_move_to(window, change.frame, extents);
            queued = true;
        }
        if queued {
            x.flush();
        }
    }
}

/// The window on the root that holds `window`: its window manager frame, or
/// the window itself.
pub(crate) fn top_level(conn: &RustConnection, root: u32, window: u32) -> u32 {
    let mut current = window;
    for _ in 0..16 {
        let parent = conn
            .query_tree(current)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|tree| tree.parent);
        match parent {
            Some(parent) if parent != root && parent != x11rb::NONE => current = parent,
            _ => break,
        }
    }
    current
}

/// The normal windows on the zone editor's display, so the editor can draw
/// them as a reference.
pub(super) fn zone_reference_windows(area: Rect) -> Vec<super::zone_overlay::ZoneReferenceWindow> {
    let mut desktop = X11Desktop::new();
    let (windows, _) = desktop.scan();
    let Some(x) = desktop.x.as_ref() else {
        return Vec::new();
    };
    windows
        .into_iter()
        .filter(|(window, ..)| !x.minimised(*window))
        .filter_map(|(window, known, ..)| {
            let frame = x.frame(window)?;
            x11::overlaps(frame, area).then_some(super::zone_overlay::ZoneReferenceWindow {
                app: known.name,
                frame,
            })
        })
        .take(128)
        .collect()
}

fn display_topology(x: &Connected) -> Result<Topology, String> {
    let resources = x
        .conn
        .randr_get_screen_resources_current(x.root)
        .map_err(error)?
        .reply()
        .map_err(error)?;
    let pending = resources
        .crtcs
        .into_iter()
        .map(|crtc| {
            x.conn
                .randr_get_crtc_info(crtc, CURRENT_TIME)
                .map(|info| (crtc, info))
                .map_err(error)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut topology = Vec::new();
    for (crtc, info) in pending {
        let info = info.reply().map_err(error)?;
        if info.mode == 0 || info.outputs.is_empty() {
            continue;
        }
        topology.push((
            crtc,
            Rect {
                x: i32::from(info.x),
                y: i32::from(info.y),
                width: i32::from(info.width),
                height: i32::from(info.height),
            },
        ));
    }
    if topology.is_empty() {
        return Err("No display is available for Workspace recovery.".into());
    }
    topology.sort_unstable_by_key(|&(id, _)| id);
    Ok(x11::without_mirrors(topology))
}

/// The tiling window manager running in this X11 session, if any, from the
/// window manager's EWMH name and the user's process names. dwm sets no
/// EWMH name, so the processes cover it.
pub(crate) fn window_manager_conflict() -> Option<String> {
    let name = connect().and_then(|connection| Connected::new(connection).manager_name());
    if let Some(found) = x11::conflict(name.as_deref()) {
        return Some(found);
    }
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let names: Vec<String> = std::fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        })
        .filter(|entry| entry.metadata().is_ok_and(|meta| meta.uid() == uid))
        .filter_map(|entry| std::fs::read_to_string(entry.path().join("comm")).ok())
        .collect();
    x11::conflict(names.iter().map(String::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    fn known(seen: Instant) -> Known {
        Known {
            pid: 1,
            started: (0, 0),
            app: None,
            name: "Browser".into(),
            class: "browser".into(),
            title: "New tab".into(),
            seen,
            normal: false,
        }
    }

    #[test]
    fn windows_are_waited_for_together_and_slow_ones_are_named() {
        let started = Instant::now();
        let after = |ms: u64| started + Duration::from_millis(ms);
        let finishes = |window: u32| after(u64::from(window) * 20);
        let limit = Duration::from_millis(200);
        let left = wait_for_each(&[3, 1, 2], limit, |window| {
            Instant::now() >= finishes(window)
        });
        assert!(left.is_empty(), "{left:?}");
        assert!(Instant::now() >= after(60));
        let left = wait_for_each(&[7, 1, 8], Duration::from_millis(10), |window| window == 1);
        assert_eq!(left, [7, 8]);
    }

    #[test]
    fn a_new_window_title_is_watched_for_two_seconds_then_never_read_again() {
        let seen = Instant::now();
        let mut window = known(seen);
        let reads = Cell::new(0);
        let read = |title: &'static str| {
            reads.set(reads.get() + 1);
            title.to_string()
        };

        window.watch_title(seen + Duration::from_millis(500), || read("Settings"));
        assert_eq!(window.title, "Settings");
        assert_eq!(reads.get(), 1);

        // Retiles and focus moves after the first 2 seconds rescan the window
        // but read no title.
        for after in [2, 3, 60] {
            window.watch_title(seen + Duration::from_secs(after), || read("Later"));
        }
        assert_eq!(window.title, "Settings");
        assert_eq!(reads.get(), 1);
    }
}
