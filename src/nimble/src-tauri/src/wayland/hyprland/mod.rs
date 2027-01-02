use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, de::DeserializeOwned};

use super::{
    Compositor, Event, Locks, Refusal, Session,
    beside::{AppWindow, Layer, Role, ShownWorkspaces, Stacking, dialogs_leaving, stacking},
    model::{Display, Frame, Window, dialogs, display_of},
    socket,
};
use crate::tiling::{Move, Rect, WindowId};

const OLDEST: (u32, u32) = (0, 55);
const NEEDS: &str = "Nimble manages windows on Hyprland 0.55 or later with a Lua config.";
const PARKED: &str = "special:nimble";

const FOCUS_MOVED: &[u8] = b"activewindowv2>>";
const WORKSPACE_MOVED: &[u8] = b"workspacev2>>";
const DISPLAY_REMOVED: &[u8] = b"monitorremoved>>";

const TILE_AGAIN: &str = "nimble_tile";
const FREE: &str = "nimble_free";
const BENCH: &str = "nimble_bench";
const HIDDEN: &str = "nimble_hidden";
const CUT: &str = "nimble_cut";
const ABOVE: &str = "nimble_above";
const DIALOG: &str = "nimble_dialog_";
const VIRTUAL: &str = "hl-virtual-keyboard";
const CAPS_LOCK: u32 = 1 << 1;
const NUM_LOCK: u32 = 1 << 4;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Place {
    address: Option<String>,
    id: i64,
    name: String,
}

impl Place {
    fn selector(&self) -> String {
        match &self.address {
            Some(address) if !address.is_empty() => address.clone(),
            _ if self.id > 0 => self.id.to_string(),
            _ if self.name.starts_with("special") => self.name.clone(),
            _ => format!("name:{}", self.name),
        }
    }

    fn parked(&self) -> bool {
        self.address.as_deref() == Some(PARKED) || self.name == PARKED
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Monitor {
    name: String,
    make: String,
    model: String,
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    reserved: [i32; 4],
    scale: f64,
    transform: i32,
    active_workspace: Place,
    disabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Client {
    address: String,
    mapped: bool,
    hidden: bool,
    at: [i32; 2],
    size: [i32; 2],
    workspace: Place,
    floating: bool,
    class: String,
    title: String,
    pid: i32,
    pinned: bool,
    fullscreen: u8,
    tags: Vec<String>,
}

impl Client {
    fn id(&self) -> WindowId {
        number(&self.address).unwrap_or_default()
    }

    fn tagged(&self, tag: &str) -> bool {
        self.tags
            .iter()
            .any(|own| own.strip_suffix('*').unwrap_or(own) == tag)
    }

    fn hidden_dialog_of(&self) -> Option<WindowId> {
        self.tags
            .iter()
            .filter(|_| self.workspace.parked())
            .map(|own| own.strip_suffix('*').unwrap_or(own))
            .find_map(|own| own.strip_prefix(DIALOG)?.parse().ok())
    }

    fn kept(&self) -> bool {
        [TILE_AGAIN, FREE, BENCH].iter().any(|tag| self.tagged(tag))
    }

    fn frame(&self) -> Frame {
        Frame {
            x: self.at[0],
            y: self.at[1],
            width: self.size[0],
            height: self.size[1],
        }
    }
}

fn number(address: &str) -> Option<WindowId> {
    let address = u64::from_str_radix(address.trim_start_matches("0x"), 16).ok()?;
    let short = u32::try_from((address >> 4) & u64::from(u32::MAX)).ok()?;
    (address != 0).then_some(WindowId::from(short))
}

fn read_display(index: usize, monitor: &Monitor) -> Display {
    let scale = if monitor.scale > 0.0 {
        monitor.scale
    } else {
        1.0
    };
    let sideways = monitor.transform % 2 == 1;
    let (width, height) = if sideways {
        (monitor.height, monitor.width)
    } else {
        (monitor.width, monitor.height)
    };
    let logical = |side: i32| (f64::from(side) / scale).round() as i32;
    let frame = Frame {
        x: monitor.x,
        y: monitor.y,
        width: logical(width),
        height: logical(height),
    };
    let [left, top, right, bottom] = monitor.reserved;
    let named = [&monitor.make, &monitor.model]
        .map(|part| part.trim())
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Display {
        id: monitor.name.clone(),
        name: if named.is_empty() {
            monitor.name.clone()
        } else {
            named
        },
        index,
        frame,
        work_area: Frame {
            x: frame.x + left,
            y: frame.y + top,
            width: frame.width - left - right,
            height: frame.height - top - bottom,
        },
        scale,
        primary: index == 0,
        ..Display::default()
    }
}

#[derive(Debug, Default)]
struct Desk {
    monitors: Vec<Monitor>,
    clients: Vec<Client>,
}

impl Desk {
    fn find(&self, id: WindowId) -> Result<&Client, String> {
        self.clients
            .iter()
            .find(|client| client.id() == id)
            .ok_or_else(|| "The window closed.".into())
    }

    fn showing(&self, client: &Client) -> bool {
        let here = client.workspace.selector();
        client.pinned
            || self
                .monitors
                .iter()
                .any(|monitor| monitor.active_workspace.selector() == here)
    }

    fn stacking(&self, raised: Option<WindowId>) -> Stacking {
        let layers: Vec<Layer> = self
            .clients
            .iter()
            .filter(|client| client.floating || client.fullscreen >= 2)
            .filter(|client| !client.pinned && !client.hidden && self.showing(client))
            .map(|client| Layer {
                id: client.id(),
                pid: client.pid,
                frame: client.frame(),
                workspace: client.workspace.selector(),
                role: if !client.kept() {
                    Role::LeftAlone
                } else if client.tagged(TILE_AGAIN) {
                    Role::Tile
                } else {
                    Role::Managed
                },
                fullscreen: client.fullscreen >= 2,
            })
            .collect();
        stacking(&layers, raised)
    }

    fn raise_above_tiles(&self, windows: &[WindowId]) -> Vec<String> {
        windows
            .iter()
            .filter_map(|id| self.find(*id).ok())
            .map(to_top)
            .collect()
    }

    fn workspace_under(&self, frame: Frame) -> Option<String> {
        display_of(&self.monitors, frame, |monitor| {
            read_display(0, monitor).frame
        })
        .map(|monitor| monitor.active_workspace.selector())
    }
}

pub(crate) trait Ipc: Send + Sync {
    fn request(&self, request: &str) -> Result<String, String>;
}

struct Socket {
    path: PathBuf,
}

impl Ipc for Socket {
    fn request(&self, request: &str) -> Result<String, String> {
        socket::exchange(&self.path, request.as_bytes())
            .map(|reply| String::from_utf8_lossy(&reply).into_owned())
            .map_err(|error| format!("Hyprland did not answer. {error}"))
    }
}

fn read<T: DeserializeOwned>(reply: &str) -> Result<T, String> {
    serde_json::from_str(reply)
        .map_err(|error| format!("Hyprland sent an unreadable reply. {error}"))
}

pub(crate) struct Hyprland {
    ipc: Arc<dyn Ipc>,
    events: PathBuf,
    own: i32,
    started: u64,
    stash: Mutex<BTreeMap<WindowId, Frame>>,
    shown: Mutex<ShownWorkspaces>,
}

pub(crate) fn connect() -> Result<Arc<dyn Compositor>, Refusal> {
    let unreachable = |reason: &str| Refusal::Unreachable(reason.into());
    let variable = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let (Some(runtime), Some(instance)) = (
        variable("XDG_RUNTIME_DIR"),
        variable("HYPRLAND_INSTANCE_SIGNATURE"),
    ) else {
        return Err(unreachable(
            "Hyprland did not tell Nimble where its socket is. Start Nimble from Hyprland.",
        ));
    };
    let folder = Path::new(&runtime).join("hypr").join(instance);
    let path = folder.join(".socket.sock");
    let server = socket::server(&path).ok_or_else(|| {
        unreachable("Hyprland is not answering. Nimble tries again every few seconds.")
    })?;
    if !socket::serves_this_session(&path) {
        return Err(unreachable(
            "Hyprland's socket belongs to another session. Start Nimble from this one.",
        ));
    }
    let ipc = Arc::new(Socket { path });
    supported(ipc.as_ref())?;
    Ok(Arc::new(Hyprland::new(
        ipc,
        folder.join(".socket2.sock"),
        super::connection::session_stamp(server),
    )))
}

fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().trim_start_matches('v').split(['.', '-']);
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn supported(ipc: &dyn Ipc) -> Result<(), Refusal> {
    #[derive(Deserialize)]
    struct About {
        #[serde(default)]
        version: String,
        #[serde(default)]
        tag: String,
    }
    let about: About = ipc
        .request("j/version")
        .and_then(|reply| read(&reply))
        .map_err(Refusal::Unreachable)?;
    let Some(found) = version(&about.version).or_else(|| version(&about.tag)) else {
        return Err(Refusal::Unsupported(format!(
            "{NEEDS} This Hyprland did not report its version."
        )));
    };
    if found < OLDEST {
        return Err(Refusal::Unsupported(format!(
            "{NEEDS} This is Hyprland {}.{}.",
            found.0, found.1
        )));
    }
    let answer = ipc
        .request("/eval local nimble = 1")
        .map_err(Refusal::Unreachable)?;
    if answer.trim() != "ok" {
        return Err(Refusal::Unsupported(format!(
            "{NEEDS} This Hyprland doesn't use one."
        )));
    }
    Ok(())
}

fn window(client: &Client) -> String {
    format!(
        "window = \"address:0x{}\"",
        client.address.trim_start_matches("0x")
    )
}

fn quoted(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r");
    format!("\"{escaped}\"")
}

fn dispatch(action: &str, client: &Client, fields: &str) -> String {
    let comma = if fields.is_empty() { "" } else { ", " };
    format!(
        "hl.dispatch(hl.dsp.{action}({{ {fields}{comma}{} }}))",
        window(client)
    )
}

fn tag(client: &Client, sign: char, name: &str) -> String {
    dispatch("window.tag", client, &format!("tag = \"{sign}{name}\""))
}

fn float(client: &Client, floats: bool) -> String {
    let action = if floats { "enable" } else { "disable" };
    dispatch("window.float", client, &format!("action = \"{action}\""))
}

fn place(client: &Client, frame: Frame) -> [String; 2] {
    let pair = |x: i32, y: i32| format!("x = {x}, y = {y}");
    [
        dispatch("window.resize", client, &pair(frame.width, frame.height)),
        dispatch("window.move", client, &pair(frame.x, frame.y)),
    ]
}

fn to_top(client: &Client) -> String {
    dispatch("window.alter_zorder", client, "mode = \"top\"")
}

fn send(client: &Client, workspace: &str) -> String {
    dispatch(
        "window.move",
        client,
        &format!("workspace = {}, follow = false", quoted(workspace)),
    )
}

fn unmaximise(client: &Client) -> Option<String> {
    (client.fullscreen == 1).then(|| {
        dispatch(
            "window.fullscreen_state",
            client,
            "internal = 0, client = 0",
        )
    })
}

fn take_over(client: &Client) -> Vec<String> {
    if !client.floating {
        return unmaximise(client)
            .into_iter()
            .chain([float(client, true), tag(client, '+', TILE_AGAIN)])
            .collect();
    }
    if client.tagged(BENCH) && !client.tagged(TILE_AGAIN) {
        return vec![tag(client, '+', TILE_AGAIN)];
    }
    if client.kept() {
        return Vec::new();
    }
    if client.tagged(ABOVE) {
        return vec![tag(client, '-', ABOVE), tag(client, '+', TILE_AGAIN)];
    }
    vec![tag(client, '+', FREE)]
}

impl Hyprland {
    fn new(ipc: Arc<dyn Ipc>, events: PathBuf, started: u64) -> Self {
        Self {
            ipc,
            events,
            own: i32::try_from(std::process::id()).unwrap_or_default(),
            started,
            stash: Mutex::default(),
            shown: Mutex::default(),
        }
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        let mut monitors: Vec<Monitor> = read(&self.ipc.request("j/monitors")?)?;
        monitors.retain(|monitor| !monitor.disabled);
        monitors.sort_by_key(|monitor| (monitor.x, monitor.y, monitor.name.clone()));
        Ok(monitors)
    }

    fn desk(&self) -> Result<Desk, String> {
        let mut clients: Vec<Client> = read(&self.ipc.request("j/clients")?)?;
        clients.retain(|client| client.mapped && client.id() != 0);
        self.stash().retain(|id, _| {
            clients
                .iter()
                .any(|client| client.id() == *id && client.workspace.parked())
        });
        Ok(Desk {
            monitors: self.monitors()?,
            clients,
        })
    }

    fn stash(&self) -> std::sync::MutexGuard<'_, BTreeMap<WindowId, Frame>> {
        self.stash.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn eval(&self, steps: &[String]) -> Result<(), String> {
        if steps.is_empty() {
            return Ok(());
        }
        let reply = self.ipc.request(&format!("/eval {}", steps.join(" ")))?;
        if reply.trim() == "ok" {
            Ok(())
        } else {
            Err(format!("Hyprland refused a request. {}", reply.trim()))
        }
    }

    fn raise_focused(&self) -> Result<(), String> {
        let active: Client = read(&self.ipc.request("j/activewindow")?)?;
        let managed = active.tagged(TILE_AGAIN) || active.tagged(FREE);
        if managed && active.floating && !active.workspace.parked() {
            self.eval(&[to_top(&active)])
        } else {
            Ok(())
        }
    }

    fn describe(&self, desk: &Desk) -> Vec<Window> {
        let transient = dialogs(desk.clients.iter().map(|client| {
            (
                client.pid,
                client.floating && !client.workspace.parked(),
                client.kept() || client.tagged(ABOVE),
            )
        }));
        let stash = self.stash();
        desk.clients
            .iter()
            .zip(transient)
            .map(|(client, transient)| {
                let parked = client.workspace.parked();
                let id = client.id();
                Window {
                    id,
                    pid: client.pid,
                    title: client.title.clone(),
                    wm_class: client.class.clone(),
                    app_id: client.class.clone(),
                    frame: stash
                        .get(&id)
                        .copied()
                        .filter(|_| parked)
                        .unwrap_or_else(|| client.frame()),
                    monitor: 0,
                    minimised: parked,
                    normal: true,
                    transient: (transient && !client.tagged(ABOVE))
                        || client.hidden_dialog_of().is_some(),
                    resizable: true,
                    fixed_size: false,
                    fullscreen: client.fullscreen >= 2,
                    maximised: client.fullscreen == 1,
                    resized_by_hand: None,
                    nimble: client.pid == self.own,
                    current_workspace: Some(parked || (desk.showing(client) && !client.hidden)),
                    shown: Some(!client.hidden),
                    hidden_by_nimble: parked && client.tagged(HIDDEN),
                    everywhere: client.pinned,
                }
            })
            .collect()
    }

    fn show(&self, desk: &Desk, client: &Client) -> Vec<String> {
        let frame = self
            .stash()
            .get(&client.id())
            .copied()
            .unwrap_or_else(|| client.frame());
        let mut steps: Vec<String> = desk
            .workspace_under(frame)
            .map(|workspace| send(client, &workspace))
            .into_iter()
            .collect();
        if client.floating && client.fullscreen == 0 {
            steps.extend(place(client, frame));
        }
        steps.extend(
            [HIDDEN, CUT]
                .iter()
                .filter(|name| client.tagged(name))
                .map(|name| tag(client, '-', name)),
        );
        if let Some(owner) = client.hidden_dialog_of() {
            steps.push(tag(client, '-', &format!("{DIALOG}{owner}")));
        }
        steps
    }

    fn park_dialogs(&self, desk: &Desk, leaving: &[WindowId]) -> Vec<String> {
        let in_view: Vec<AppWindow> = self
            .describe(desk)
            .iter()
            .filter(|window| !window.minimised && window.on_current_workspace())
            .map(|window| AppWindow {
                id: window.id,
                pid: window.pid,
                dialog: window.transient,
            })
            .collect();
        dialogs_leaving(&in_view, leaving)
            .into_iter()
            .filter_map(|(dialog, owner)| Some((desk.find(dialog).ok()?, owner)))
            .flat_map(|(dialog, owner)| {
                [
                    tag(dialog, '+', &format!("{DIALOG}{owner}")),
                    self.park(dialog),
                ]
            })
            .collect()
    }

    fn show_dialogs(&self, desk: &Desk, shown: impl Fn(WindowId) -> bool) -> Vec<String> {
        desk.clients
            .iter()
            .filter(|client| {
                client
                    .hidden_dialog_of()
                    .is_some_and(|owner| shown(owner) || desk.find(owner).is_err())
            })
            .flat_map(|client| self.show(desk, client))
            .collect()
    }

    fn bring_displaced_windows(&self) -> Result<(), String> {
        let desk = self.desk()?;
        let now = desk
            .monitors
            .iter()
            .map(|monitor| (monitor.name.clone(), monitor.active_workspace.selector()))
            .collect();
        let displaced = {
            let mut shown = self.shown.lock().unwrap_or_else(|p| p.into_inner());
            shown.displaced(now)
        };
        if displaced.is_empty() {
            return Ok(());
        }
        let dialogs: BTreeSet<WindowId> = self
            .describe(&desk)
            .iter()
            .filter(|window| window.transient)
            .map(|window| window.id)
            .collect();
        let own = |client: &Client| client.kept() || client.tagged(ABOVE);
        let stranded: Vec<&Client> = desk
            .clients
            .iter()
            .filter(|client| {
                !desk.showing(client) && displaced.contains(&client.workspace.selector())
            })
            .collect();
        let apps: BTreeSet<i32> = stranded
            .iter()
            .filter(|client| own(client))
            .map(|client| client.pid)
            .collect();
        let steps: Vec<String> = stranded
            .iter()
            .filter(|client| {
                own(client) || (dialogs.contains(&client.id()) && apps.contains(&client.pid))
            })
            .filter_map(|client| {
                let workspace = desk.workspace_under(client.frame())?;
                Some(send(client, &workspace))
            })
            .collect();
        self.eval(&steps)
    }

    fn park(&self, client: &Client) -> String {
        self.stash().insert(client.id(), client.frame());
        send(client, PARKED)
    }
}

impl Compositor for Hyprland {
    fn session(&self) -> Session {
        Session::Hyprland
    }

    fn displays(&self) -> Result<Vec<Display>, String> {
        Ok(self
            .monitors()?
            .iter()
            .enumerate()
            .map(|(index, monitor)| read_display(index, monitor))
            .collect())
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        Ok(self.describe(&self.desk()?))
    }

    fn focused(&self) -> Result<WindowId, String> {
        let active: Client = read(&self.ipc.request("j/activewindow")?)?;
        Ok(active.id())
    }

    fn mixes_in_held_modifiers(&self) -> bool {
        #[derive(Deserialize)]
        struct Shared {
            int: i64,
        }
        self.ipc
            .request("j/getoption input:virtualkeyboard:share_states")
            .and_then(|reply| read::<Shared>(&reply))
            .map_or(true, |shared| shared.int != 0)
    }

    fn keyboard_locks(&self) -> Option<Locks> {
        #[derive(Deserialize)]
        struct Devices {
            keyboards: Vec<Keyboard>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Keyboard {
            name: String,
            main: bool,
            caps_lock: bool,
            num_lock: bool,
            #[serde(rename = "active_layout_index")]
            layout: u32,
        }
        let devices: Devices = read(&self.ipc.request("j/devices").ok()?).ok()?;
        devices
            .keyboards
            .into_iter()
            .find(|keyboard| keyboard.main && !keyboard.name.starts_with(VIRTUAL))
            .map(|keyboard| Locks {
                locked: if keyboard.caps_lock { CAPS_LOCK } else { 0 }
                    | if keyboard.num_lock { NUM_LOCK } else { 0 },
                layout: keyboard.layout,
            })
    }

    fn focused_window(&self) -> Result<Option<Window>, String> {
        let active: Client = read(&self.ipc.request("j/activewindow")?)?;
        if active.id() == 0 {
            return Ok(None);
        }
        let desk = Desk {
            monitors: Vec::new(),
            clients: vec![active],
        };
        Ok(self.describe(&desk).pop())
    }

    fn pointer(&self) -> Result<(i32, i32), String> {
        #[derive(Deserialize)]
        struct Position {
            x: f64,
            y: f64,
        }
        let at: Position = read(&self.ipc.request("j/cursorpos")?)?;
        Ok((at.x.round() as i32, at.y.round() as i32))
    }

    fn pointer_moves(&self) -> Result<bool, String> {
        Ok(true)
    }

    fn move_pointer(&self, (x, y): (i32, i32)) -> Result<(), String> {
        self.eval(&[format!(
            "hl.dispatch(hl.dsp.cursor.move({{ x = {x}, y = {y} }}))"
        )])
    }

    fn move_windows(&self, moves: &[Move]) -> Result<(), String> {
        let desk = self.desk()?;
        let mut steps = Vec::new();
        for change in moves {
            let Ok(client) = desk.find(change.id) else {
                continue;
            };
            let frame = Frame::from(change.frame);
            steps.extend(take_over(client));
            if client.workspace.parked() {
                self.stash().insert(change.id, frame);
            } else if !client.floating || client.fullscreen == 0 {
                steps.extend(place(client, frame));
            }
        }
        self.eval(&steps)
    }

    fn place_bench_window(&self, id: WindowId, frame: Rect) -> Result<(), String> {
        let desk = self.desk()?;
        let client = desk.find(id)?;
        let mut steps = Vec::new();
        if !client.floating {
            steps.extend(unmaximise(client));
            steps.extend([float(client, true), tag(client, '+', BENCH)]);
        }
        steps.extend(place(client, frame.into()));
        self.eval(&steps)
    }

    fn keep(&self, windows: &[WindowId]) -> Result<(), String> {
        let desk = self.desk()?;
        let manageable: Vec<WindowId> = self
            .describe(&desk)
            .iter()
            .filter(|window| window.manageable() && !window.minimised)
            .map(|window| window.id)
            .collect();
        let steps: Vec<String> = desk
            .clients
            .iter()
            .filter(|client| windows.contains(&client.id()) && manageable.contains(&client.id()))
            .flat_map(take_over)
            .collect();
        self.eval(&steps)
    }

    fn release(&self, windows: Option<&[WindowId]>) -> Result<(), String> {
        let desk = self.desk()?;
        let mut steps = Vec::new();
        for client in &desk.clients {
            if windows.is_some_and(|windows| !windows.contains(&client.id())) {
                continue;
            }
            if client.tagged(HIDDEN) {
                if client.workspace.parked() {
                    steps.extend(self.show(&desk, client));
                } else {
                    steps.push(tag(client, '-', HIDDEN));
                }
            }
            if client.tagged(TILE_AGAIN) {
                steps.extend([float(client, false), tag(client, '-', TILE_AGAIN)]);
                if client.tagged(BENCH) {
                    steps.push(tag(client, '-', BENCH));
                }
            }
            if client.tagged(FREE) {
                steps.push(tag(client, '-', FREE));
            }
            if client.tagged(ABOVE) {
                steps.extend([float(client, false), tag(client, '-', ABOVE)]);
            }
        }
        steps.extend(self.show_dialogs(&desk, |owner| {
            windows.is_none_or(|windows| windows.contains(&owner))
        }));
        self.eval(&steps)
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        let desk = self.desk()?;
        let client = desk.find(id)?;
        let mut steps = if client.workspace.parked() {
            let mut steps = self.show(&desk, client);
            steps.extend(self.show_dialogs(&desk, |owner| owner == id));
            steps
        } else {
            Vec::new()
        };
        steps.push(dispatch("focus", client, ""));
        if client.floating {
            steps.push(to_top(client));
            steps.extend(desk.raise_above_tiles(&desk.stacking(Some(id)).raise));
        }
        self.eval(&steps)
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        let desk = self.desk()?;
        let client = desk.find(id)?;
        if !client.floating || client.workspace.parked() {
            return Ok(());
        }
        let mut steps = vec![to_top(client)];
        steps.extend(desk.raise_above_tiles(&desk.stacking(Some(id)).raise));
        self.eval(&steps)
    }

    fn float_above_tiles(&self, windows: &[WindowId]) -> Result<(), String> {
        let desk = self.desk()?;
        let steps: Vec<String> = desk
            .clients
            .iter()
            .filter(|client| windows.contains(&client.id()) && !client.floating)
            .flat_map(|client| {
                unmaximise(client).into_iter().chain([
                    float(client, true),
                    tag(client, '+', ABOVE),
                    to_top(client),
                ])
            })
            .collect();
        self.eval(&steps)
    }

    fn keep_above_tiles(&self) -> Result<bool, String> {
        let desk = self.desk()?;
        let found = desk.stacking(None);
        self.eval(&desk.raise_above_tiles(&found.raise))?;
        Ok(found.can_be_covered)
    }

    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        self.set_all_minimised(&[id], minimised)
    }

    fn set_all_minimised(&self, ids: &[WindowId], minimised: bool) -> Result<(), String> {
        let desk = self.desk()?;
        let clients = ids
            .iter()
            .map(|&id| desk.find(id))
            .collect::<Result<Vec<_>, _>>()?;
        let mut steps = Vec::new();
        for client in clients {
            if client.workspace.parked() == minimised {
                continue;
            }
            if minimised {
                steps.extend(take_over(client));
                steps.extend([tag(client, '+', HIDDEN), self.park(client)]);
            } else {
                steps.extend(self.show(&desk, client));
            }
        }
        steps.extend(if minimised {
            self.park_dialogs(&desk, ids)
        } else {
            self.show_dialogs(&desk, |owner| ids.contains(&owner))
        });
        self.eval(&steps)
    }

    fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
        let desk = self.desk()?;
        let client = desk.find(id)?;
        let mut steps = Vec::new();
        if client.tagged(HIDDEN) {
            steps.push(tag(client, '-', HIDDEN));
        }
        steps.push(tag(client, '+', CUT));
        if !client.workspace.parked() {
            steps.push(self.park(client));
        }
        steps.extend(self.park_dialogs(&desk, &[id]));
        self.eval(&steps)
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        let desk = self.desk()?;
        self.eval(&[dispatch("window.close", desk.find(id)?, "")])
    }

    fn place_surface(&self, title: &str, frame: Rect) -> Result<(), String> {
        let desk = self.desk()?;
        let client = desk
            .clients
            .iter()
            .find(|client| client.pid == self.own && client.title == title)
            .ok_or("The window is not open yet.")?;
        let bare = |prop: &str| {
            dispatch(
                "window.set_prop",
                client,
                &format!("prop = \"{prop}\", value = \"0\""),
            )
        };
        let mut steps = vec![float(client, true), bare("border_size"), bare("rounding")];
        if client.tagged(ABOVE) {
            steps.push(tag(client, '-', ABOVE));
        }
        steps.extend(place(client, frame.into()));
        self.eval(&steps)
    }

    fn session_started(&self) -> u64 {
        self.started
    }

    fn follow(&self, listener: &dyn Fn(Event)) -> Result<(), String> {
        let lost = |error: std::io::Error| format!("The connection to Hyprland closed. {error}");
        let stream = socket::open(&self.events).map_err(lost)?;
        stream.set_read_timeout(None).map_err(lost)?;
        let _ = self.bring_displaced_windows();
        listener(Event::Displays);
        for line in BufReader::new(stream).split(b'\n') {
            let line = line.map_err(lost)?;
            if line.starts_with(FOCUS_MOVED) {
                let _ = self.raise_focused();
            }
            if [WORKSPACE_MOVED, DISPLAY_REMOVED]
                .iter()
                .any(|event| line.starts_with(event))
            {
                let _ = self.bring_displaced_windows();
            }
            for event in events(&String::from_utf8_lossy(&line)) {
                listener(*event);
            }
        }
        Err("Hyprland closed.".into())
    }

    fn reports_moves(&self) -> bool {
        false
    }
}

fn events(line: &str) -> &'static [Event] {
    match line.split(">>").next().unwrap_or_default() {
        "openwindow" | "closewindow" | "movewindow" | "changefloatingmode" | "fullscreen"
        | "workspace" | "activespecial" | "moveworkspace" | "pin" | "togglegroup"
        | "moveintogroup" | "moveoutofgroup" | "openlayer" | "closelayer" => {
            &[Event::Windows, Event::Focus]
        }
        "activewindowv2" | "focusedmon" => &[Event::Focus],
        "monitoradded" | "monitorremoved" | "configreloaded" => &[Event::Displays],
        _ => &[],
    }
}

#[cfg(test)]
mod tests;
