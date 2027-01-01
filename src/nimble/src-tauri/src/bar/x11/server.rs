use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

use x11rb::CURRENT_TIME;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ClipOrdering, ConfigureWindowAux, ConnectionExt as _,
    EventMask, InputFocus, MapState, PropMode, Rectangle,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::geometry::has_fullscreen;
use crate::bar::front_app::FrontApp;
use crate::tiling::Rect;
use crate::tiling::x11_desktop::top_level;
use crate::x11_displays::{self, Output, Strut};

x11rb::atom_manager! {
    pub(super) Atoms: AtomCookies {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CURRENT_DESKTOP,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STRUT,
        _NET_WM_STRUT_PARTIAL,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WORKAREA,
    }
}

const PAGER: u32 = 2;

pub(in crate::bar) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Area {
    pub id: String,
    pub bounds: Rect,
    pub clear: Rect,
    pub primary: bool,
    pub fullscreen: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct View {
    pub areas: Vec<Area>,
    pub width: i32,
    pub height: i32,
}

pub(super) struct Connected {
    pub conn: RustConnection,
    pub root: u32,
    pub atoms: Atoms,
    displays: x11_displays::Atoms,
}

static SHARED: Mutex<Option<Connected>> = Mutex::new(None);

pub(super) fn with_connection<T>(run: impl FnOnce(&Connected) -> Option<T>) -> Option<T> {
    let mut shared = lock(&SHARED);
    if shared.is_none() {
        *shared = Connected::open();
    }
    let connected = shared.as_ref()?;
    let result = run(connected);
    if result.is_none() && !connected.alive() {
        *shared = None;
    }
    result
}

impl Connected {
    pub(super) fn open() -> Option<Self> {
        let display = std::env::var("DISPLAY").ok()?;
        let (conn, screen) = RustConnection::connect(Some(&display)).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let atoms = Atoms::new(&conn).ok()?;
        let displays = x11_displays::Atoms::new(&conn).ok()?;
        let (atoms, displays) = (atoms.reply().ok()?, displays.reply().ok()?);
        Some(Self {
            conn,
            root,
            atoms,
            displays,
        })
    }

    fn alive(&self) -> bool {
        self.input().is_some()
    }

    fn values(&self, window: u32, name: Atom, kind: AtomEnum) -> Vec<u32> {
        self.conn
            .get_property(false, window, name, kind, 0, 65_536)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    pub(super) fn clients(&self) -> Vec<u32> {
        self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)
    }

    pub(super) fn active(&self) -> Option<u32> {
        self.values(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
            .first()
            .copied()
            .filter(|window| *window != 0)
    }

    fn input(&self) -> Option<u32> {
        Some(self.conn.get_input_focus().ok()?.reply().ok()?.focus)
    }

    pub(super) fn typing_in(&self, windows: &[u32]) -> bool {
        let mut window = self.input().unwrap_or(0);
        while window > 1 && window != self.root {
            if windows.contains(&window) {
                return true;
            }
            let parent = self.conn.query_tree(window).ok();
            let Some(tree) = parent.and_then(|cookie| cookie.reply().ok()) else {
                return false;
            };
            window = tree.parent;
        }
        false
    }

    pub(super) fn ask_to_activate(&self, window: u32) -> Option<()> {
        let event = ClientMessageEvent::new(
            32,
            window,
            self.atoms._NET_ACTIVE_WINDOW,
            [PAGER, CURRENT_TIME, 0, 0, 0],
        );
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.conn.send_event(false, self.root, mask, event).ok()?;
        Some(())
    }

    pub(super) fn type_in(&self, window: u32) -> Option<()> {
        self.conn
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
            .ok()?;
        self.conn.sync().ok()
    }

    pub(super) fn type_where_the_pointer_is(&self) -> Option<()> {
        self.type_in(u32::from(InputFocus::POINTER_ROOT))
    }

    pub(super) fn pointer(&self) -> Option<(i32, i32)> {
        let pointer = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some((i32::from(pointer.root_x), i32::from(pointer.root_y)))
    }

    pub(super) fn focusable_client_under_pointer(&self) -> Option<u32> {
        let clients = self.clients();
        let top = self.child_under_pointer(self.root)?;
        let mut window = Some(top);
        while let Some(inner) = window.filter(|window| !clients.contains(window)) {
            window = self.child_under_pointer(inner);
        }
        // Over a title bar or border the pointer is in the window manager's
        // frame, which holds the client beside it.
        window
            .or_else(|| {
                clients
                    .into_iter()
                    .find(|client| top_level(&self.conn, self.root, *client) == top)
            })
            .filter(|client| self.takes_focus(*client))
    }

    fn child_under_pointer(&self, window: u32) -> Option<u32> {
        let child = self.conn.query_pointer(window).ok()?.reply().ok()?.child;
        (child != x11rb::NONE).then_some(child)
    }

    fn takes_focus(&self, window: u32) -> bool {
        let kinds = self.values(window, self.atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM);
        let fixture = [
            self.atoms._NET_WM_WINDOW_TYPE_DOCK,
            self.atoms._NET_WM_WINDOW_TYPE_DESKTOP,
        ];
        !kinds.iter().any(|kind| fixture.contains(kind))
    }

    fn bounds(&self, window: u32) -> Option<Rect> {
        let size = self.conn.get_geometry(window).ok()?;
        let origin = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .ok()?;
        let (size, origin) = (size.reply().ok()?, origin.reply().ok()?);
        Some(Rect {
            x: i32::from(origin.dst_x),
            y: i32::from(origin.dst_y),
            width: i32::from(size.width),
            height: i32::from(size.height),
        })
    }

    pub(super) fn active_bounds(&self) -> Option<Rect> {
        self.bounds(self.active()?)
    }

    fn fullscreen(&self) -> Vec<(u32, Rect)> {
        let states: Vec<_> = self
            .clients()
            .into_iter()
            .filter_map(|window| {
                let name = self.atoms._NET_WM_STATE;
                let states = self
                    .conn
                    .get_property(false, window, name, AtomEnum::ATOM, 0, 64);
                Some((window, states.ok()?))
            })
            .collect();
        let covering: Vec<u32> = states
            .into_iter()
            .filter_map(|(window, states)| {
                let states: Vec<u32> = states.reply().ok()?.value32()?.collect();
                (states.contains(&self.atoms._NET_WM_STATE_FULLSCREEN)
                    && !states.contains(&self.atoms._NET_WM_STATE_HIDDEN))
                .then_some(window)
            })
            .collect();
        covering
            .into_iter()
            .filter(|window| {
                self.conn
                    .get_window_attributes(*window)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .is_some_and(|shown| shown.map_state == MapState::VIEWABLE)
            })
            .filter(|window| {
                self.values(*window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL)
                    .first()
                    != Some(&std::process::id())
            })
            .filter_map(|window| Some((window, self.bounds(window)?)))
            .collect()
    }

    pub(super) fn measure(&self) -> Option<(View, BTreeSet<u32>)> {
        let found = x11_displays::read(&self.conn, self.root, &self.displays).ok()?;
        let (windows, bounds): (BTreeSet<u32>, Vec<Rect>) = self.fullscreen().into_iter().unzip();
        let areas = distinct(found.outputs.clone())
            .into_iter()
            .map(|output| Area {
                clear: found.beside_other_panels(output.bounds),
                fullscreen: has_fullscreen(output.bounds, &bounds),
                id: output.id,
                bounds: output.bounds,
                primary: output.primary,
            })
            .collect();
        let view = View {
            areas,
            width: found.width,
            height: found.height,
        };
        Some((view, windows))
    }

    pub(super) fn front_app(&self, window: u32) -> Option<FrontApp> {
        let pid = self
            .values(window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL)
            .first()
            .copied()?;
        let class = self
            .conn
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
    }

    pub(super) fn set_strut(&self, window: u32, strut: Option<Strut>) -> Option<()> {
        let (partial, whole) = (self.atoms._NET_WM_STRUT_PARTIAL, self.atoms._NET_WM_STRUT);
        match strut {
            Some(strut) => {
                x11_displays::remember_own_strut(&strut);
                for (name, values) in [(partial, &strut[..]), (whole, &strut[..4])] {
                    self.conn
                        .change_property32(
                            PropMode::REPLACE,
                            window,
                            name,
                            AtomEnum::CARDINAL,
                            values,
                        )
                        .ok()?;
                }
            }
            None => {
                self.conn.delete_property(window, partial).ok()?;
                self.conn.delete_property(window, whole).ok()?;
            }
        }
        self.conn.flush().ok()
    }

    pub(super) fn strut(&self, window: u32) -> Option<Strut> {
        self.values(window, self.atoms._NET_WM_STRUT_PARTIAL, AtomEnum::CARDINAL)
            .try_into()
            .ok()
    }

    pub(super) fn hold_bounds(
        &self,
        window: u32,
        wanted: Rect,
        refused: Option<Rect>,
    ) -> Option<Rect> {
        let actual = self.bounds(window)?;
        if actual == wanted {
            return None;
        }
        if refused != Some(actual) {
            let size = |value: i32| value.max(1) as u32;
            let place = ConfigureWindowAux::new()
                .x(wanted.x)
                .y(wanted.y)
                .width(size(wanted.width))
                .height(size(wanted.height));
            self.conn.configure_window(window, &place).ok()?;
            self.conn.flush().ok()?;
        }
        Some(actual)
    }

    pub(super) fn set_input_region(&self, window: u32, hits: &[Rect]) -> Option<()> {
        self.conn
            .shape_rectangles(
                SO::SET,
                SK::INPUT,
                ClipOrdering::UNSORTED,
                window,
                0,
                0,
                &rectangles(hits),
            )
            .ok()?;
        self.conn.flush().ok()
    }

    pub(super) fn set_painted_region(&self, window: u32, painted: Option<&[Rect]>) -> Option<()> {
        match painted {
            Some(painted) => self.conn.shape_rectangles(
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                window,
                0,
                0,
                &rectangles(painted),
            ),
            None => self
                .conn
                .shape_mask(SO::SET, SK::BOUNDING, window, 0, 0, x11rb::NONE),
        }
        .ok()?;
        self.conn.flush().ok()
    }
}

fn rectangles(areas: &[Rect]) -> Vec<Rectangle> {
    let size = |value: i32| u16::try_from(value.max(0)).unwrap_or(u16::MAX);
    let place = |value: i32| i16::try_from(value).unwrap_or(i16::MAX);
    areas
        .iter()
        .map(|area| Rectangle {
            x: place(area.x),
            y: place(area.y),
            width: size(area.width),
            height: size(area.height),
        })
        .collect()
}

fn distinct(mut outputs: Vec<Output>) -> Vec<Output> {
    outputs.sort_by_key(|output| !output.primary);
    let mut kept: Vec<Output> = Vec::new();
    for output in outputs {
        if !kept.iter().any(|other| other.bounds == output.bounds) {
            kept.push(output);
        }
    }
    kept
}

fn app_name(class: &[u8]) -> Option<String> {
    let mut parts = class
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned());
    let instance = parts.next()?;
    Some(parts.next().unwrap_or(instance))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(id: &str, x: i32, primary: bool) -> Output {
        Output {
            id: id.into(),
            output: 0,
            bounds: Rect {
                x,
                y: 0,
                width: 1920,
                height: 1080,
            },
            primary,
        }
    }

    #[test]
    fn mirrored_displays_share_one_bar() {
        let shown = distinct(vec![
            output("HDMI-1", 0, false),
            output("eDP-1", 0, true),
            output("DP-2", 1920, false),
        ]);
        let ids: Vec<_> = shown.iter().map(|output| output.id.as_str()).collect();
        assert_eq!(ids, ["eDP-1", "DP-2"]);
    }

    #[test]
    fn the_front_app_is_named_by_its_window_class() {
        assert_eq!(app_name(b"firefox\0Firefox\0").as_deref(), Some("Firefox"));
        assert_eq!(app_name(b"xterm\0").as_deref(), Some("xterm"));
        assert_eq!(app_name(b""), None);
    }
}
