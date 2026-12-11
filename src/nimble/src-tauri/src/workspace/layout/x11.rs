use std::{
    collections::{BTreeMap, HashSet},
    env, thread,
    time::Duration,
};

use gio::glib::{KeyFile, KeyFileFlags};
use tauri::AppHandle;
use x11rb::{
    CURRENT_TIME,
    connection::Connection,
    protocol::{
        randr::ConnectionExt as _,
        xproto::{
            Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, GetPropertyReply,
        },
    },
    rust_connection::RustConnection,
};

use crate::runtime::action::AppId;
use crate::tiling::{WindowHandle, WindowId};
use crate::workspace::apps::linux::{desktop_entry_of_pid, entry_ids, launched_entry};

use super::{
    Display, Rect, RunningApp, Window, WindowAccess,
    leader::{LeaderWindow, MinimiseRequest},
    managed, real_display_name,
};

x11rb::atom_manager! {
    Atoms: AtomCookies {
        _NET_SUPPORTED,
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
        _NET_MOVERESIZE_WINDOW,
        _NET_ACTIVE_WINDOW,
        _GTK_APPLICATION_ID,
        UTF8_STRING,
        EDID,
        WM_CHANGE_STATE,
    }
}

const ICONIC_STATE: u32 = 3;
const FOCUS_WAIT: Duration = Duration::from_millis(160);
const FOCUS_SETTLE: Duration = Duration::from_millis(30);
const FOCUS_POLL_CAP: Duration = Duration::from_millis(15);

pub(in crate::workspace) struct Desktop {
    conn: RustConnection,
    root: u32,
    atoms: Atoms,
}

fn error(error: impl std::fmt::Display) -> String {
    format!("Could not query or move an X11 window. {error}")
}

fn edid_name(data: &[u8]) -> Option<&str> {
    let block = data.get(..128)?;
    if !block.starts_with(&[0, 255, 255, 255, 255, 255, 255, 0])
        || block.iter().copied().fold(0u8, u8::wrapping_add) != 0
    {
        return None;
    }
    block[54..126]
        .as_chunks::<18>()
        .0
        .iter()
        .find_map(|record| {
            let label = record.strip_prefix(&[0, 0, 0, 0xfc, 0])?;
            let label = label.split(|byte| matches!(*byte, 0 | b'\n')).next()?;
            if !label.iter().all(|byte| (b' '..=b'~').contains(byte)) {
                return None;
            }
            real_display_name(std::str::from_utf8(label).ok()?)
        })
}

impl Desktop {
    pub(super) fn has_local_display() -> bool {
        env::var("DISPLAY").is_ok_and(|display| display.starts_with(':'))
    }

    pub(in crate::workspace) fn open(_: &AppHandle) -> Result<Self, String> {
        let display = env::var("DISPLAY").unwrap_or_default();
        if super::wayland() || !display.starts_with(':') {
            return Err("Native placement needs a local X11 display.".into());
        }
        let (conn, screen) = RustConnection::connect(Some(&display)).map_err(error)?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).map_err(error)?.reply().map_err(error)?;
        Ok(Self { conn, root, atoms })
    }

    pub(in crate::workspace) fn foreground(&self) -> Option<usize> {
        Some(self.conn.get_input_focus().ok()?.reply().ok()?.focus as usize)
    }

    pub(in crate::workspace) fn cut_key(&self, handle: &(u32, String)) -> usize {
        handle.0 as usize
    }

    pub(in crate::workspace) fn recent_windows(
        &self,
        app: &AppId,
    ) -> Result<Vec<Window<(u32, String)>>, String> {
        let order = self
            .values(
                self.root,
                self.atoms._NET_CLIENT_LIST_STACKING,
                AtomEnum::WINDOW,
            )
            .unwrap_or_default();
        let mut windows = self.windows(app)?;
        windows.sort_by_key(|window| {
            std::cmp::Reverse(order.iter().position(|listed| *listed == window.handle.0))
        });
        Ok(windows)
    }

    pub(in crate::workspace) fn check_access(&self) -> Result<(), String> {
        let supported = self.values(self.root, self.atoms._NET_SUPPORTED, AtomEnum::ATOM)?;
        let required = [
            self.atoms._NET_CLIENT_LIST,
            self.atoms._NET_MOVERESIZE_WINDOW,
            self.atoms._NET_WORKAREA,
        ];
        if required.iter().all(|atom| supported.contains(atom)) {
            Ok(())
        } else {
            Err("This X11 window manager does not expose window placement and work areas.".into())
        }
    }

    fn values(&self, window: u32, property: Atom, kind: AtomEnum) -> Result<Vec<u32>, String> {
        let reply = self
            .conn
            .get_property(false, window, property, kind, 0, 65_536)
            .map_err(error)?
            .reply()
            .map_err(error)?;
        Ok(reply.value32().into_iter().flatten().collect())
    }

    fn text(&self, window: u32, property: u32, kind: Atom) -> Vec<u8> {
        self.conn
            .get_property(false, window, property, kind, 0, 1024)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map_or_else(Vec::new, |reply| reply.value)
    }

    fn desktop_index(&self) -> Result<Option<u32>, String> {
        Ok(self
            .values(
                self.root,
                self.atoms._NET_CURRENT_DESKTOP,
                AtomEnum::CARDINAL,
            )?
            .first()
            .copied())
    }

    pub(in crate::workspace) fn displays(&self) -> Result<Vec<Display>, String> {
        let desktop = self.desktop_index()?.unwrap_or(0) as usize;
        let areas = self.values(self.root, self.atoms._NET_WORKAREA, AtomEnum::CARDINAL)?;
        let (chunks, _) = areas.as_chunks::<4>();
        let area = chunks
            .get(desktop)
            .or_else(|| chunks.first())
            .and_then(|values| xywh(values.as_slice()))
            .ok_or("No X11 work area could be read for the current desktop.")?;
        let resources = self
            .conn
            .randr_get_screen_resources_current(self.root)
            .map_err(error)?
            .reply()
            .map_err(error)?;
        let primary = self
            .conn
            .randr_get_output_primary(self.root)
            .map_err(error)?
            .reply()
            .map_err(error)?
            .output;
        let mut displays = Vec::new();
        for output in resources.outputs {
            let info = self
                .conn
                .randr_get_output_info(output, CURRENT_TIME)
                .map_err(error)?
                .reply()
                .map_err(error)?;
            if info.crtc == 0 {
                continue;
            }
            let crtc = self
                .conn
                .randr_get_crtc_info(info.crtc, CURRENT_TIME)
                .map_err(error)?
                .reply()
                .map_err(error)?;
            let bounds = Rect {
                x: i32::from(crtc.x),
                y: i32::from(crtc.y),
                width: i32::from(crtc.width),
                height: i32::from(crtc.height),
            };
            let Some(work_area) = bounds.intersection(area) else {
                continue;
            };
            let id = String::from_utf8_lossy(&info.name).into_owned();
            let name = self
                .conn
                .randr_get_output_property(
                    output,
                    self.atoms.EDID,
                    AtomEnum::ANY,
                    0,
                    32,
                    false,
                    false,
                )
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .filter(|reply| reply.format == 8)
                .and_then(|reply| edid_name(&reply.data).map(str::to_owned))
                .unwrap_or_else(|| id.clone());
            let built_in = ["eDP", "LVDS", "DSI"]
                .iter()
                .any(|kind| id.starts_with(kind));
            displays.push(Display {
                id,
                name,
                work_area,
                primary: output == primary,
                screen: super::Screen {
                    built_in,
                    resolution: Some((bounds.width, bounds.height)),
                },
            });
        }
        if displays.is_empty() {
            return Err("No active X11 displays with usable work areas were found.".into());
        }
        if !displays.iter().any(|display| display.primary) {
            displays[0].primary = true;
        }
        Ok(displays)
    }

    fn frame_extents(&self, window: u32) -> [i32; 4] {
        self.values(window, self.atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL)
            .ok()
            .and_then(|values| <[u32; 4]>::try_from(values).ok())
            .map(|values| values.map(|value| value.min(4096) as i32))
            .unwrap_or_default()
    }

    fn frame(&self, window: u32) -> Result<Rect, String> {
        let geo = self.conn.get_geometry(window).map_err(error)?;
        let pos = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .map_err(error)?;
        let extents = self
            .conn
            .get_property(
                false,
                window,
                self.atoms._NET_FRAME_EXTENTS,
                AtomEnum::CARDINAL,
                0,
                65_536,
            )
            .ok();
        let geo = geo.reply().map_err(error)?;
        let pos = pos.reply().map_err(error)?;
        let [left, right, top, bottom] = extents
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(Iterator::collect::<Vec<u32>>))
            .and_then(|values| <[u32; 4]>::try_from(values).ok())
            .map(|values| values.map(|value| value.min(4096) as i32))
            .unwrap_or_default();
        Ok(Rect {
            x: i32::from(pos.dst_x) - left,
            y: i32::from(pos.dst_y) - top,
            width: i32::from(geo.width) + left + right,
            height: i32::from(geo.height) + top + bottom,
        })
    }

    pub(super) fn leader_windows(&self, app: &AppId) -> Result<Vec<LeaderWindow>, String> {
        let id = desktop_id(app)?;
        let class = startup_class(id);
        let mut clients = self.values(
            self.root,
            self.atoms._NET_CLIENT_LIST_STACKING,
            AtomEnum::WINDOW,
        )?;
        if clients.is_empty() {
            clients = self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)?;
        }
        clients.reverse();
        let rules = LeaderRules {
            id,
            class: class.as_deref(),
            normal: self.atoms._NET_WM_WINDOW_TYPE_NORMAL,
            dialog: self.atoms._NET_WM_WINDOW_TYPE_DIALOG,
            own_pid: std::process::id(),
        };
        Ok(clients
            .iter()
            .zip(self.leader_facts(&clients))
            .filter_map(|(window, facts)| {
                leader_window_from(*window, facts, &rules, desktop_entry_of_pid)
            })
            .collect())
    }

    fn leader_facts(&self, windows: &[u32]) -> Vec<LeaderFacts> {
        let property = |window: u32, property: Atom, kind: Atom, length: u32| {
            self.conn
                .get_property(false, window, property, kind, 0, length)
                .ok()
        };
        let pending: Vec<_> = windows
            .iter()
            .map(|&window| {
                (
                    property(
                        window,
                        self.atoms._NET_WM_PID,
                        AtomEnum::CARDINAL.into(),
                        65_536,
                    ),
                    property(
                        window,
                        self.atoms._NET_WM_WINDOW_TYPE,
                        AtomEnum::ATOM.into(),
                        65_536,
                    ),
                    property(
                        window,
                        self.atoms._GTK_APPLICATION_ID,
                        self.atoms.UTF8_STRING,
                        1024,
                    ),
                    property(
                        window,
                        AtomEnum::WM_CLASS.into(),
                        AtomEnum::STRING.into(),
                        1024,
                    ),
                )
            })
            .collect();
        pending
            .into_iter()
            .map(|(pid, kinds, gtk, wm_class)| {
                let reply = |cookie: Option<x11rb::cookie::Cookie<'_, _, GetPropertyReply>>| {
                    cookie.and_then(|cookie| cookie.reply().ok())
                };
                LeaderFacts {
                    pid: reply(pid)
                        .and_then(|reply| reply.value32().and_then(|mut values| values.next()))
                        .unwrap_or_default(),
                    kinds: reply(kinds)
                        .map(|reply| reply.value32().into_iter().flatten().collect()),
                    gtk: reply(gtk).map_or_else(Vec::new, |reply| reply.value),
                    wm_class: reply(wm_class).map_or_else(Vec::new, |reply| reply.value),
                }
            })
            .collect()
    }

    fn pid(&self, window: u32) -> Option<u32> {
        self.values(window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL)
            .ok()?
            .first()
            .copied()
    }

    fn active_window(&self) -> Option<u32> {
        self.values(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
            .ok()?
            .first()
            .copied()
            .filter(|window| *window != 0)
    }

    pub(super) fn leader_front(&self) -> Option<u64> {
        self.active_window().map(u64::from)
    }

    pub(super) fn leader_minimised(&self, selected: LeaderWindow) -> bool {
        self.values(selected.id as u32, self.atoms._NET_WM_STATE, AtomEnum::ATOM)
            .is_ok_and(|values| values.contains(&self.atoms._NET_WM_STATE_HIDDEN))
    }

    // set_leader_minimised reports an error instead of leaving a request queued.
    pub(super) fn leader_minimising(&self, _: LeaderWindow) -> bool {
        false
    }

    pub(super) fn set_leader_minimised(
        &self,
        selected: LeaderWindow,
        minimise: bool,
    ) -> Result<MinimiseRequest, String> {
        let window = selected.id as u32;
        if self.pid(window).unwrap_or_default() != selected.pid {
            return Err("The application window closed or changed.".into());
        }
        if minimise {
            self.send_window_message(
                window,
                self.atoms.WM_CHANGE_STATE,
                [ICONIC_STATE, 0, 0, 0, 0],
            )?;
        } else {
            self.activate_window(window)?;
        }
        if crate::backoff::wait_until(
            || {
                self.pid(window).unwrap_or_default() == selected.pid
                    && self.leader_minimised(selected) == minimise
            },
            Duration::from_millis(450),
            Duration::from_millis(15),
        ) {
            Ok(MinimiseRequest { observed: true })
        } else {
            Err("The X11 window manager did not change the application's minimised state.".into())
        }
    }

    fn send_window_message(&self, window: u32, kind: Atom, data: [u32; 5]) -> Result<(), String> {
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ClientMessageEvent::new(32, window, kind, data),
            )
            .map_err(error)?
            .check()
            .map_err(error)
    }

    fn activate_window(&self, window: u32) -> Result<(), String> {
        self.send_window_message(
            window,
            self.atoms._NET_ACTIVE_WINDOW,
            [2, CURRENT_TIME, 0, 0, 0],
        )
    }

    fn transient_for(&self, window: u32) -> Option<u32> {
        self.values(window, AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WINDOW)
            .ok()?
            .first()
            .copied()
    }

    pub(super) fn leader_owner(&self, window: LeaderWindow) -> u64 {
        self.transient_for(window.id as u32)
            .filter(|owner| *owner != 0 && *owner != self.root)
            .map_or(window.id, u64::from)
    }

    pub(super) fn focus_leader_window(&self, selected: LeaderWindow) -> Result<(), String> {
        let window = selected.id as u32;
        if self.pid(window).unwrap_or_default() != selected.pid {
            return Err("The window changed before it could be focused.".into());
        }
        let desktop = self.values(window, self.atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL)?;
        if let Some(&index) = desktop.first()
            && index != u32::MAX
            && self.desktop_index()? != Some(index)
        {
            self.send_window_message(
                self.root,
                self.atoms._NET_CURRENT_DESKTOP,
                [index, CURRENT_TIME, 0, 0, 0],
            )?;
        }
        let focused = || {
            self.active_window().is_some_and(|active| {
                belongs_to(active, window, |dialog| self.transient_for(dialog))
            }) && !self.leader_minimised(selected)
        };
        // A window manager still settling focus from the closed menu or another
        // restored window can drop or undo a request, so check that it holds.
        for _ in 0..4 {
            self.activate_window(window)?;
            if crate::backoff::wait_until(focused, FOCUS_WAIT, FOCUS_POLL_CAP)
                && crate::backoff::holds(focused, FOCUS_SETTLE, FOCUS_POLL_CAP)
            {
                return Ok(());
            }
        }
        Err("The X11 window manager did not focus the application window.".into())
    }

    fn owned_by(&self, window: u32, id: &str, class: Option<&str>) -> bool {
        let pid = self.pid(window);
        if pid == Some(std::process::id()) {
            return false;
        }
        if pid.is_some_and(|pid| super::super::apps::linux::owns_pid(id, pid)) {
            return true;
        }
        let gtk_id = self.text(
            window,
            self.atoms._GTK_APPLICATION_ID,
            self.atoms.UTF8_STRING,
        );
        if !gtk_id.is_empty() && gtk_id.split(|byte| *byte == 0).next() == Some(id.as_bytes()) {
            return true;
        }
        class.is_some_and(|class| {
            let values = self.text(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into());
            values.split(|byte| *byte == 0).nth(1) == Some(class.as_bytes())
        })
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        let Ok(clients) = self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)
        else {
            return Vec::new();
        };
        let installed = entry_ids();
        let names: BTreeMap<String, String> = gio::AppInfo::all()
            .into_iter()
            .filter_map(|info| {
                use gio::prelude::AppInfoExt;
                let id = info.id()?;
                let id = id.strip_suffix(".desktop").unwrap_or(&id).to_owned();
                Some((id, info.display_name().to_string()))
            })
            .collect();
        let mut classes: Option<BTreeMap<String, Vec<String>>> = None;
        let mut found = HashSet::new();
        for window in clients {
            let pid = self
                .values(window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL)
                .ok()
                .and_then(|pids| pids.first().copied());
            if pid == Some(std::process::id()) {
                continue;
            }
            let gtk_id = self.text(
                window,
                self.atoms._GTK_APPLICATION_ID,
                self.atoms.UTF8_STRING,
            );
            let gtk_id = gtk_id.split(|byte| *byte == 0).next().unwrap_or_default();
            if let Ok(id) = std::str::from_utf8(gtk_id)
                && installed.contains(id)
            {
                found.insert(id.to_owned());
            }
            if let Some(id) = pid.and_then(launched_entry)
                && installed.contains(&id)
            {
                found.insert(id);
            }
            let class = self.text(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into());
            let mut parts = class.split(|byte| *byte == 0);
            let instance = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
            let class = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
            if class.is_empty() {
                continue;
            }
            let classes = classes.get_or_insert_with(|| startup_classes(&installed));
            found.extend(classes.get(&class).into_iter().flatten().cloned());
            found.extend(
                installed
                    .iter()
                    .filter(|id| {
                        id.eq_ignore_ascii_case(&class) || id.eq_ignore_ascii_case(&instance)
                    })
                    .cloned(),
            );
        }
        found
            .into_iter()
            .map(|id| RunningApp {
                name: names.get(&id).cloned().unwrap_or_else(|| id.clone()),
                app: AppId::DesktopId { id },
            })
            .collect()
    }

    pub(in crate::workspace) fn window_key(&self, (window, _): &(u32, String)) -> Option<String> {
        let states = self
            .values(*window, self.atoms._NET_WM_STATE, AtomEnum::ATOM)
            .unwrap_or_default();
        let minimised = states.contains(&self.atoms._NET_WM_STATE_HIDDEN);
        if states.contains(&self.atoms._NET_WM_STATE_SKIP_TASKBAR)
            || (minimised && !hidden_by_nimble(*window))
        {
            return None;
        }
        let kinds = self
            .values(*window, self.atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM)
            .unwrap_or_default();
        if !kinds.is_empty() && !kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_NORMAL) {
            return None;
        }
        let transient = self
            .values(*window, AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WINDOW)
            .unwrap_or_default();
        if transient.iter().any(|owner| *owner != 0) {
            return None;
        }
        Some(window.to_string())
    }

    fn title(&self, window: u32) -> String {
        let name = self.text(window, self.atoms._NET_WM_NAME, self.atoms.UTF8_STRING);
        if name.is_empty() {
            self.text(window, AtomEnum::WM_NAME.into(), AtomEnum::STRING.into())
                .into_iter()
                .map(char::from)
                .collect()
        } else {
            String::from_utf8_lossy(&name).into_owned()
        }
    }
}

#[derive(Debug, Default)]
struct LeaderFacts {
    pid: u32,
    kinds: Option<Vec<u32>>,
    gtk: Vec<u8>,
    wm_class: Vec<u8>,
}

struct LeaderRules<'a> {
    id: &'a str,
    class: Option<&'a str>,
    normal: Atom,
    dialog: Atom,
    own_pid: u32,
}

fn leader_window_from(
    window: u32,
    facts: LeaderFacts,
    rules: &LeaderRules<'_>,
    entry_of: impl Fn(u32) -> Option<String>,
) -> Option<LeaderWindow> {
    let kinds = facts.kinds?;
    let focusable =
        kinds.is_empty() || kinds.contains(&rules.normal) || kinds.contains(&rules.dialog);
    if !focusable || facts.pid == rules.own_pid {
        return None;
    }
    let entry = (facts.pid != 0).then(|| entry_of(facts.pid)).flatten();
    matches_leader_identity(
        rules.id,
        rules.class,
        entry.as_deref(),
        &facts.gtk,
        &facts.wm_class,
    )
    .then_some(LeaderWindow {
        id: u64::from(window),
        pid: facts.pid,
    })
}

fn xywh(values: &[u32]) -> Option<Rect> {
    let &[x, y, width, height] = values else {
        return None;
    };
    Some(Rect {
        x: x as i32,
        y: y as i32,
        width: i32::try_from(width).ok()?,
        height: i32::try_from(height).ok()?,
    })
}

pub(super) fn app_identity(app: &AppId) -> super::WindowIdentity {
    super::WindowIdentity {
        wm_class: desktop_id(app).ok().and_then(startup_class),
        ..super::WindowIdentity::default()
    }
}

fn desktop_id(app: &AppId) -> Result<&str, String> {
    let AppId::DesktopId { id } = app else {
        return Err("An X11 window needs a desktop entry ID.".into());
    };
    Ok(id.strip_suffix(".desktop").unwrap_or(id))
}

fn matches_leader_identity(
    id: &str,
    startup_class: Option<&str>,
    entry: Option<&str>,
    gtk_id: &[u8],
    wm_class: &[u8],
) -> bool {
    let mut parts = wm_class.split(|byte| *byte == 0);
    let instance = parts.next().unwrap_or_default();
    let window_class = parts.next().unwrap_or_default();
    if startup_class.is_some_and(|class| window_class == class.as_bytes()) {
        return true;
    }
    if let Some(entry) = entry {
        return entry == id;
    }
    let id = id.as_bytes();
    match gtk_id
        .split(|byte| *byte == 0)
        .next()
        .filter(|id| !id.is_empty())
    {
        Some(gtk_id) => gtk_id == id,
        None => window_class.eq_ignore_ascii_case(id) || instance.eq_ignore_ascii_case(id),
    }
}

fn belongs_to(window: u32, selected: u32, owner: impl Fn(u32) -> Option<u32>) -> bool {
    std::iter::successors(Some(window), |window| owner(*window))
        .take(8)
        .any(|window| window == selected)
}

fn managed_handle(window: u32) -> WindowHandle {
    WindowHandle::new(WindowId::from(window))
}

fn hidden_by_nimble(window: u32) -> bool {
    crate::manager::hidden_windows()
        .minimised
        .contains(&WindowId::from(window))
}

fn startup_class(id: &str) -> Option<String> {
    let entry = KeyFile::new();
    entry
        .load_from_data_dirs(format!("applications/{id}.desktop"), KeyFileFlags::NONE)
        .ok()?;
    entry
        .string("Desktop Entry", "StartupWMClass")
        .ok()
        .map(|class| class.to_string())
        .filter(|class| !class.is_empty())
}

fn startup_classes(installed: &HashSet<String>) -> BTreeMap<String, Vec<String>> {
    let mut classes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in installed {
        if let Some(class) = startup_class(id) {
            classes.entry(class).or_default().push(id.clone());
        }
    }
    classes
}

impl Desktop {
    fn verify_window(&self, window: u32, title: &str, app: &AppId) -> Result<(), String> {
        let id = desktop_id(app)?;
        if !self.owned_by(window, id, startup_class(id).as_deref()) || self.title(window) != title {
            return Err("The window changed before it could be moved.".into());
        }
        Ok(())
    }
}

impl WindowAccess for Desktop {
    type Handle = (u32, String);

    fn capture_assignment(
        &self,
        (window, _): &Self::Handle,
    ) -> (super::CapturedAssignment, Option<Rect>) {
        managed::capture(&managed_handle(*window))
    }

    fn hidden_by_nimble(&self, (window, _): &Self::Handle) -> bool {
        hidden_by_nimble(*window)
    }

    fn send_to_desk(&self, (window, _): &Self::Handle, desk: &str) -> Result<(), String> {
        let pid = self
            .pid(*window)
            .ok_or("The window does not say which app it belongs to.")?;
        managed::send(pid as i32, &managed_handle(*window), desk)
    }

    fn place_bench_frame(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        let place = || self.place(window, app, rect);
        match self.pid(window.0) {
            Some(pid) => managed::place(pid as i32, &managed_handle(window.0), rect, place),
            None => place(),
        }
    }

    fn routes_desks(&self) -> bool {
        true
    }

    fn manages_desks(&self) -> bool {
        managed::available()
    }

    fn desk_note(&self, desk: Option<&str>) -> Option<String> {
        managed::note(desk)
    }

    fn select_desk(&self, desk: &str) -> Result<(), String> {
        managed::select(desk)
    }

    fn set_desk_layout(&self, desk: &str, mode: crate::tiling::tree::Mode) -> Result<(), String> {
        managed::set_layout(desk, mode)
    }

    fn focus_visible(&self) {
        crate::manager::focus_visible_after_bench();
    }

    fn app_identity(&self, app: &AppId) -> super::WindowIdentity {
        app_identity(app)
    }

    fn window_identity(&self, (window, _): &Self::Handle, app: &AppId) -> super::WindowIdentity {
        let values = self.text(*window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into());
        let wm_class = values
            .split(|byte| *byte == 0)
            .nth(1)
            .map(|raw| String::from_utf8_lossy(raw).into_owned())
            .filter(|class| !class.is_empty())
            .or_else(|| desktop_id(app).ok().and_then(startup_class));
        super::WindowIdentity {
            wm_class,
            ..super::WindowIdentity::default()
        }
    }

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        let id = desktop_id(app)?;
        let class = startup_class(id);
        let current = self.desktop_index()?;
        let clients = self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)?;
        let mut windows = Vec::new();
        for window in clients {
            if let Some(current) = current {
                let workspace = self.values(window, self.atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL);
                if !workspace.is_ok_and(|values| {
                    values
                        .first()
                        .is_some_and(|index| *index == current || *index == u32::MAX)
                }) {
                    continue;
                }
            }
            let kinds = self
                .values(window, self.atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM)
                .unwrap_or_default();
            if !kinds.is_empty()
                && !kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_NORMAL)
                && !kinds.contains(&self.atoms._NET_WM_WINDOW_TYPE_DIALOG)
            {
                continue;
            }
            if self.owned_by(window, id, class.as_deref())
                && let Ok(frame) = self.frame(window)
            {
                let title = self.title(window);
                windows.push(Window {
                    handle: (window, title.clone()),
                    title,
                    frame,
                });
            }
        }
        Ok(windows)
    }

    fn place(&self, (window, title): &Self::Handle, app: &AppId, rect: Rect) -> Result<(), String> {
        self.verify_window(*window, title, app)?;
        let states = self
            .values(*window, self.atoms._NET_WM_STATE, AtomEnum::ATOM)
            .unwrap_or_default();
        if states.contains(&self.atoms._NET_WM_STATE_FULLSCREEN)
            || states.contains(&self.atoms._NET_WM_STATE_HIDDEN)
            || states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_HORZ)
            || states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_VERT)
        {
            return Err(
                "Leave full screen or restore the minimised or maximised window, then try again."
                    .into(),
            );
        }
        let [left, right, top, bottom] = self.frame_extents(*window);
        let message = ClientMessageEvent::new(
            32,
            *window,
            self.atoms._NET_MOVERESIZE_WINDOW,
            [
                10 | (0b1111 << 8) | (2 << 12),
                (rect.x + left) as u32,
                (rect.y + top) as u32,
                (rect.width - left - right).max(1) as u32,
                (rect.height - top - bottom).max(1) as u32,
            ],
        );
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .map_err(error)?
            .check()
            .map_err(error)?;
        for _ in 0..5 {
            let frame = self.frame(*window)?;
            if frame.near(rect, 2)
                || (frame.x.abs_diff(rect.x) <= 2
                    && frame.y.abs_diff(rect.y) <= 2
                    && frame.width <= rect.width
                    && frame.height <= rect.height
                    && frame.width.abs_diff(rect.width) <= 24
                    && frame.height.abs_diff(rect.height) <= 24)
            {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(60));
        }
        Err("The X11 window manager or application did not accept the requested placement. Leave full screen and check its minimum window size.".into())
    }

    fn focus(&self, (window, title): &Self::Handle, app: &AppId) -> Result<(), String> {
        self.verify_window(*window, title, app)?;
        self.activate_window(*window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_an_explicit_startup_class_before_other_window_identities() {
        let window_class = b"editor\0AppEditor\0";
        let gtk_id = b"org.example.Editor\0";
        let matches =
            |id, class, entry| matches_leader_identity(id, class, entry, gtk_id, window_class);
        assert!(matches("editor", Some("AppEditor"), None));
        assert!(!matches("editor", None, None));
        assert!(!matches("editor", Some("AnotherEditor"), None));
        assert!(matches("org.example.Editor", None, None));

        assert!(matches("web-app", Some("AppEditor"), Some("browser")));
        assert!(matches("browser", None, Some("browser")));
        assert!(!matches("web-app", Some("AnotherApp"), Some("browser")));
        assert!(!matches("org.example.Editor", None, Some("browser")));
    }

    fn editor_rules(class: Option<&str>) -> LeaderRules<'_> {
        LeaderRules {
            id: "org.example.Editor",
            class,
            normal: 20,
            dialog: 21,
            own_pid: 7,
        }
    }

    fn editor(pid: u32, kinds: Option<Vec<u32>>) -> LeaderFacts {
        LeaderFacts {
            pid,
            kinds,
            gtk: b"org.example.Editor\0".to_vec(),
            wm_class: b"editor\0Editor\0".to_vec(),
        }
    }

    #[test]
    fn a_batch_of_window_replies_picks_the_app_s_focusable_windows() {
        let none = |_| None;
        let rules = editor_rules(None);
        assert_eq!(
            leader_window_from(5, editor(42, Some(vec![])), &rules, none),
            Some(LeaderWindow { id: 5, pid: 42 })
        );
        assert_eq!(
            leader_window_from(5, editor(42, Some(vec![21])), &rules, none),
            Some(LeaderWindow { id: 5, pid: 42 })
        );
        assert_eq!(
            leader_window_from(5, editor(0, Some(vec![20, 99])), &rules, none),
            Some(LeaderWindow { id: 5, pid: 0 })
        );
        assert_eq!(
            leader_window_from(5, editor(42, Some(vec![99])), &rules, none),
            None
        );
        assert_eq!(leader_window_from(5, editor(42, None), &rules, none), None);
        assert_eq!(
            leader_window_from(5, editor(7, Some(vec![])), &rules, none),
            None
        );
    }

    #[test]
    fn a_batched_window_uses_its_process_desktop_entry_before_other_identities() {
        let asked = std::cell::Cell::new(Vec::new());
        let entry = |pid| {
            let mut seen = asked.take();
            seen.push(pid);
            asked.set(seen);
            Some("browser".to_owned())
        };
        let rules = editor_rules(None);
        assert_eq!(
            leader_window_from(5, editor(42, Some(vec![])), &rules, entry),
            None
        );
        assert_eq!(
            leader_window_from(5, editor(0, Some(vec![])), &rules, entry),
            Some(LeaderWindow { id: 5, pid: 0 })
        );
        assert_eq!(
            leader_window_from(5, editor(43, Some(vec![99])), &rules, entry),
            None
        );
        assert_eq!(asked.take(), vec![42]);
        let classed = LeaderRules {
            id: "web-app",
            ..editor_rules(Some("Editor"))
        };
        assert_eq!(
            leader_window_from(5, editor(42, Some(vec![])), &classed, entry),
            Some(LeaderWindow { id: 5, pid: 42 })
        );
    }

    #[test]
    fn counts_a_dialog_as_focus_on_the_window_that_owns_it() {
        let owner = |window| match window {
            3 => Some(2),
            2 => Some(1),
            8 => Some(9),
            9 => Some(8),
            _ => None,
        };
        assert!(belongs_to(1, 1, owner));
        assert!(belongs_to(3, 1, owner));
        assert!(!belongs_to(1, 3, owner));
        assert!(!belongs_to(8, 1, owner));
    }

    #[test]
    fn reads_a_real_product_name_from_an_edid_descriptor() {
        let edid = |name: &[u8]| {
            let mut block = [0_u8; 128];
            block[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
            block[54..59].copy_from_slice(&[0, 0, 0, 0xfc, 0]);
            block[59..59 + name.len()].copy_from_slice(name);
            let sum = block.iter().copied().fold(0u8, u8::wrapping_add);
            block[127] = sum.wrapping_neg();
            block
        };
        let mut named = edid(b"Acer XF240H\n ");
        assert_eq!(edid_name(&named), Some("Acer XF240H"));
        assert_eq!(edid_name(&named[..127]), None);
        assert_eq!(edid_name(&edid(b"DP-1\n        ")), None);
        named[127] = named[127].wrapping_add(1);
        assert_eq!(edid_name(&named), None);
    }

    #[test]
    fn parses_x11_workarea_quads_and_desktop_ids() {
        assert_eq!(
            xywh(&[0, 32, 1920, 1048]),
            Some(Rect {
                x: 0,
                y: 32,
                width: 1920,
                height: 1048,
            })
        );
        assert_eq!(xywh(&[0, 0, 100]), None);
        assert_eq!(xywh(&[0, 0, u32::MAX, 100]), None);
        assert_eq!(
            desktop_id(&AppId::DesktopId {
                id: "org.example.App.desktop".into()
            }),
            Ok("org.example.App")
        );
        assert_eq!(
            desktop_id(&AppId::DesktopId {
                id: "org.example.App".into()
            }),
            Ok("org.example.App")
        );
        assert!(
            desktop_id(&AppId::BundleId {
                id: "com.example.App".into()
            })
            .is_err()
        );
        assert!(error("disconnected").contains("X11 window"));
    }
}
