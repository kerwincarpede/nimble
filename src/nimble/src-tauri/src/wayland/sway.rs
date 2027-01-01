use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde::Deserialize;

use super::{
    Compositor, Event, Refusal, Session,
    beside::{AppWindow, Layer, Role, ShownWorkspaces, Stacking, dialogs_leaving, stacking},
    model::{Display, Frame, Window, dialogs, display_of},
    socket,
};
use crate::tiling::{Move, Rect, WindowId};

const MAGIC: &[u8; 6] = b"i3-ipc";
const RUN_COMMAND: u32 = 0;
const SUBSCRIBE: u32 = 2;
const GET_TREE: u32 = 4;
const EVENT: u32 = 1 << 31;
const WORKSPACE_EVENT: u32 = EVENT;
const OUTPUT_EVENT: u32 = EVENT | 1;
const WINDOW_EVENT: u32 = EVENT | 3;
const SHUTDOWN_EVENT: u32 = EVENT | 6;
const LARGEST_REPLY: usize = 64 * 1024 * 1024;

const LATE_TILE_CHECKS: usize = 15;
const LATE_TILE_PAUSE: Duration = Duration::from_millis(100);
const LATE_TILE_CORRECTIONS: usize = 5;
const SIZE_STEP: i32 = 40;

const TILE_AGAIN: &str = "_nimble_tile_";
const FREE: &str = "_nimble_free_";
const BENCH: &str = "_nimble_bench_";
const HIDDEN: &str = "_nimble_hidden_";
const CUT: &str = "_nimble_cut_";
const CUT_TILED: &str = "_nimble_cut_tiled_";
const FULLSCREEN: &str = "_nimble_fullscreen_";
const ABOVE: &str = "_nimble_above_";
const DIALOG: &str = "_nimble_dialog_";
const RAISE_AGAIN: Duration = Duration::from_millis(300);

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Properties {
    class: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Node {
    id: u64,
    #[serde(rename = "type")]
    kind: String,
    name: Option<String>,
    pid: Option<i32>,
    app_id: Option<String>,
    window_properties: Option<Properties>,
    rect: Frame,
    deco_rect: Frame,
    focused: bool,
    fullscreen_mode: u8,
    sticky: bool,
    marks: Vec<String>,
    scratchpad_state: Option<String>,
    current_workspace: Option<String>,
    scale: Option<f64>,
    make: Option<String>,
    model: Option<String>,
    nodes: Vec<Node>,
    floating_nodes: Vec<Node>,
}

#[derive(Clone, Debug, Default)]
struct Held {
    window: Window,
    floating: bool,
    focused: bool,
    marks: Vec<String>,
    stashed: Option<bool>,
    workspace: String,
}

impl Held {
    fn hidden_dialog_of(&self) -> Option<WindowId> {
        let prefix = format!("{}_", name(DIALOG, self.window.id));
        self.marks
            .iter()
            .filter(|_| self.window.minimised)
            .find_map(|mark| mark.strip_prefix(&prefix)?.parse().ok())
    }

    fn fills_display_when_shown(&self) -> bool {
        self.window.minimised && self.marked(HIDDEN) && self.marked(FULLSCREEN)
    }

    fn layer(&self) -> Option<Layer> {
        let window = &self.window;
        let role = if !self.kept() {
            Role::LeftAlone
        } else if self.marked(TILE_AGAIN) {
            Role::Tile
        } else {
            Role::Managed
        };
        let stacks = self.floating || window.fullscreen;
        (stacks && !window.minimised && window.on_current_workspace()).then(|| Layer {
            id: window.id,
            pid: window.pid,
            frame: window.frame,
            workspace: self.workspace.clone(),
            role,
            fullscreen: window.fullscreen,
        })
    }

    fn marked(&self, mark: &str) -> bool {
        let own = name(mark, self.window.id);
        self.marks.contains(&own)
    }

    fn stashed(&self) -> bool {
        self.stashed.unwrap_or(self.window.minimised)
    }

    fn stashed_by_you(&self) -> bool {
        self.stashed()
            && self.hidden_dialog_of().is_none()
            && ![HIDDEN, CUT, CUT_TILED]
                .iter()
                .any(|mark| self.marked(mark))
    }

    fn kept(&self) -> bool {
        [TILE_AGAIN, FREE, BENCH]
            .iter()
            .any(|mark| self.marked(mark))
    }
}

#[derive(Debug, Default)]
struct Tree {
    shown: BTreeMap<String, String>,
    workspaces: BTreeMap<String, String>,
    displays: Vec<Display>,
    windows: Vec<Held>,
}

impl Tree {
    fn find(&self, id: WindowId) -> Result<&Held, String> {
        self.windows
            .iter()
            .find(|held| held.window.id == id)
            .ok_or_else(|| "The window closed.".into())
    }

    fn dialogs_leaving(&self, leaving: &[WindowId]) -> Vec<(WindowId, Vec<String>)> {
        let in_view: Vec<AppWindow> = self
            .windows
            .iter()
            .map(|held| &held.window)
            .filter(|window| !window.minimised && window.on_current_workspace())
            .map(|window| AppWindow {
                id: window.id,
                pid: window.pid,
                dialog: window.transient,
            })
            .collect();
        dialogs_leaving(&in_view, leaving)
            .into_iter()
            .map(|(dialog, owner)| {
                let mark = format!("mark --add {}_{owner}", name(DIALOG, dialog));
                (dialog, vec![mark, "move scratchpad".to_owned()])
            })
            .collect()
    }

    fn dialogs_returning(&self, shown: impl Fn(WindowId) -> bool) -> Vec<(WindowId, Vec<String>)> {
        self.windows
            .iter()
            .filter(|held| {
                held.hidden_dialog_of()
                    .is_some_and(|owner| shown(owner) || self.find(owner).is_err())
            })
            .map(|held| (held.window.id, show(self, held)))
            .collect()
    }

    fn stacking(&self, raised: Option<WindowId>) -> Stacking {
        let layers: Vec<Layer> = self.windows.iter().filter_map(Held::layer).collect();
        stacking(&layers, raised)
    }

    fn raise_above_tiles(&self, windows: &[WindowId]) -> Vec<String> {
        windows
            .iter()
            .filter_map(|id| self.find(*id).ok())
            .filter_map(|held| {
                let steps = if held.stashed() {
                    let beside = self
                        .windows
                        .iter()
                        .filter(|tile| tile.kept() && tile.workspace == held.workspace)
                        .flat_map(|tile| &tile.marks)
                        .find(|mark| mark.starts_with("_nimble_"))?;
                    vec![
                        "move scratchpad".to_owned(),
                        format!("move container to mark {beside}"),
                        position(held.window.frame),
                    ]
                } else {
                    leave_scratchpad(held.window.frame).into()
                };
                Some(on(held.window.id, &steps))
            })
            .collect()
    }

    fn display_of(&self, frame: Frame) -> Option<&Display> {
        display_of(&self.displays, frame, |display| display.frame)
    }
}

fn name(mark: &str, id: WindowId) -> String {
    format!("{mark}{id}")
}

fn outer(node: &Node) -> Frame {
    Frame {
        y: node.rect.y - node.deco_rect.height,
        height: node.rect.height + node.deco_rect.height,
        ..node.rect
    }
}

fn collect(node: Node, workspace: &Workspace, floating: bool, found: &mut Vec<Held>) {
    if let Some(pid) = node.pid {
        let id = node.id;
        let marked = |mark: &str| node.marks.contains(&name(mark, id));
        let hidden_by_nimble = workspace.hidden && marked(HIDDEN);
        let cut = workspace.hidden && (marked(CUT) || marked(CUT_TILED));
        found.push(Held {
            window: Window {
                id,
                pid,
                title: node.name.clone().unwrap_or_default(),
                wm_class: node
                    .window_properties
                    .as_ref()
                    .and_then(|properties| properties.class.clone())
                    .or_else(|| node.app_id.clone())
                    .unwrap_or_default(),
                app_id: node.app_id.clone().unwrap_or_default(),
                frame: outer(&node),
                monitor: 0,
                minimised: workspace.hidden,
                normal: true,
                transient: false,
                resizable: true,
                fixed_size: false,
                fullscreen: node.fullscreen_mode != 0 || (hidden_by_nimble && marked(FULLSCREEN)),
                maximised: false,
                resized_by_hand: None,
                nimble: pid == workspace.own,
                current_workspace: Some(workspace.showing || hidden_by_nimble || cut),
                shown: Some(true),
                hidden_by_nimble,
                everywhere: node.sticky,
            },
            floating: floating || node.kind == "floating_con",
            focused: node.focused,
            stashed: node
                .scratchpad_state
                .as_deref()
                .map(|state| state != "none"),
            marks: node.marks,
            workspace: workspace.name.clone(),
        });
        return;
    }
    for child in node.nodes {
        collect(child, workspace, floating, found);
    }
    for child in node.floating_nodes {
        collect(child, workspace, true, found);
    }
}

struct Workspace {
    name: String,
    showing: bool,
    hidden: bool,
    own: i32,
}

fn real(value: Option<&String>) -> Option<&str> {
    value
        .map(|value| value.trim())
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("unknown"))
}

fn read_tree(json: &[u8], own: i32, stash: &mut BTreeSet<WindowId>) -> Result<Tree, String> {
    let root: Node = serde_json::from_slice(json)
        .map_err(|error| format!("Sway sent an unreadable window list. {error}"))?;
    let mut tree = Tree::default();
    for output in root.nodes {
        let display = output.name.clone().unwrap_or_default();
        let scratch = display == "__i3";
        let mut area = output.rect;
        for workspace in output.nodes {
            let showing = !scratch && workspace.name == output.current_workspace;
            let on_it = workspace.name.clone().unwrap_or_default();
            tree.workspaces.insert(on_it.clone(), display.clone());
            if showing {
                area = workspace.rect;
                tree.shown.insert(display.clone(), on_it.clone());
            }
            collect(
                workspace,
                &Workspace {
                    name: on_it,
                    showing,
                    hidden: scratch,
                    own,
                },
                false,
                &mut tree.windows,
            );
        }
        if !scratch {
            tree.displays.push(Display {
                name: real(output.model.as_ref()).map_or_else(
                    || display.clone(),
                    |model| match real(output.make.as_ref()) {
                        Some(make) if !model.starts_with(make) => format!("{make} {model}"),
                        _ => model.to_owned(),
                    },
                ),
                id: display,
                index: 0,
                frame: output.rect,
                work_area: area,
                scale: output.scale.unwrap_or(1.0),
                primary: false,
                ..Display::default()
            });
        }
    }
    tree.displays
        .sort_by_key(|display| (display.frame.x, display.frame.y, display.id.clone()));
    for (index, display) in tree.displays.iter_mut().enumerate() {
        display.index = index;
        display.primary = index == 0;
    }
    remember_stashed(&mut tree.windows, stash);
    mark_dialogs(&mut tree.windows);
    Ok(tree)
}

fn remember_stashed(windows: &mut [Held], stash: &mut BTreeSet<WindowId>) {
    let mut now = BTreeSet::new();
    for held in windows.iter_mut().filter(|held| held.stashed.is_none()) {
        let id = held.window.id;
        let stashed = held.window.minimised || (held.floating && stash.contains(&id));
        held.stashed = Some(stashed);
        if stashed {
            now.insert(id);
        }
    }
    *stash = now;
}

fn mark_dialogs(windows: &mut [Held]) {
    let beside_a_tile = dialogs(windows.iter().map(|held| {
        let held_by_nimble = held.kept() || held.marked(ABOVE);
        (held.window.pid, held.floating, held_by_nimble)
    }));
    for (held, dialog) in windows.iter_mut().zip(beside_a_tile) {
        let visible = !held.window.minimised;
        held.window.everywhere |= visible && held.stashed_by_you() && !held.kept();
        held.window.transient =
            (visible && dialog && !held.window.everywhere && !held.marked(ABOVE))
                || held.hidden_dialog_of().is_some();
    }
}

fn on(id: WindowId, commands: &[String]) -> String {
    format!("[con_id={id}] {}", commands.join(", "))
}

fn add(mark: &str, id: WindowId) -> String {
    format!("mark --add {}", name(mark, id))
}

fn remove(mark: &str, id: WindowId) -> String {
    format!("unmark {}", name(mark, id))
}

fn resize(frame: Frame) -> String {
    format!(
        "resize set width {} px height {} px",
        frame.width, frame.height
    )
}

fn position(frame: Frame) -> String {
    format!("move absolute position {} px {} px", frame.x, frame.y)
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn take_over(held: &Held) -> Vec<String> {
    let id = held.window.id;
    if !held.floating {
        return vec!["floating enable".into(), add(TILE_AGAIN, id)];
    }
    if held.marked(BENCH) && !held.marked(TILE_AGAIN) {
        return vec![add(TILE_AGAIN, id)];
    }
    if held.kept() {
        return Vec::new();
    }
    if held.marked(ABOVE) {
        return vec![remove(ABOVE, id), add(TILE_AGAIN, id)];
    }
    vec![add(FREE, id)]
}

fn leave_scratchpad(frame: Frame) -> [String; 4] {
    [
        "floating disable".into(),
        "floating enable".into(),
        resize(frame),
        position(frame),
    ]
}

fn show(tree: &Tree, held: &Held) -> Vec<String> {
    let id = held.window.id;
    let mut commands = Vec::new();
    if let Some(display) = tree.display_of(held.window.frame) {
        commands.push(format!("move container to output {}", quoted(&display.id)));
    }
    if held.marked(CUT_TILED) {
        commands.push("floating disable".into());
    } else {
        commands.push(position(held.window.frame));
        if !held.kept() {
            commands.extend(leave_scratchpad(held.window.frame));
        }
    }
    commands.extend(
        [HIDDEN, CUT, CUT_TILED]
            .iter()
            .filter(|mark| held.marked(mark))
            .map(|mark| remove(mark, id)),
    );
    if let Some(owner) = held.hidden_dialog_of() {
        commands.push(format!("unmark {}_{owner}", name(DIALOG, id)));
    }
    commands
}

fn hide(held: &Held) -> Vec<String> {
    let id = held.window.id;
    let mut steps = take_over(held);
    if held.window.fullscreen {
        steps.push(add(FULLSCREEN, id));
    } else if held.marked(FULLSCREEN) {
        steps.push(remove(FULLSCREEN, id));
    }
    steps.extend([add(HIDDEN, id), "move scratchpad".to_owned()]);
    steps
}

/// Sway ends a fullscreen view when another window lands on its workspace,
/// so showing a window there turns the fullscreen one back on and marks it
/// for the focus step that follows a Workspace switch.
fn keep_fullscreen(tree: &Tree, shown: WindowId) -> Option<String> {
    let covering = tree.windows.iter().find(|held| {
        held.window.id != shown
            && held.window.fullscreen
            && !held.window.minimised
            && held.window.on_current_workspace()
    })?;
    let id = covering.window.id;
    Some(on(
        id,
        &["fullscreen enable".to_owned(), add(FULLSCREEN, id)],
    ))
}

pub(crate) trait Ipc: Send + Sync {
    fn request(&self, kind: u32, payload: &str) -> Result<Vec<u8>, String>;
}

struct Socket {
    path: PathBuf,
}

fn send(stream: &mut UnixStream, kind: u32, payload: &str) -> std::io::Result<()> {
    let length = u32::try_from(payload.len()).map_err(std::io::Error::other)?;
    let mut message = Vec::with_capacity(14 + payload.len());
    message.extend_from_slice(MAGIC);
    message.extend_from_slice(&length.to_ne_bytes());
    message.extend_from_slice(&kind.to_ne_bytes());
    message.extend_from_slice(payload.as_bytes());
    stream.write_all(&message)
}

fn receive(stream: &mut impl Read) -> std::io::Result<(u32, Vec<u8>)> {
    let mut header = [0_u8; 14];
    stream.read_exact(&mut header)?;
    let word = |at: usize| {
        u32::from_ne_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
    };
    let length = word(6) as usize;
    if &header[..6] != MAGIC || length > LARGEST_REPLY {
        return Err(std::io::Error::other("The reply was not a Sway message."));
    }
    let mut payload = vec![0; length];
    stream.read_exact(&mut payload)?;
    Ok((word(10), payload))
}

impl Ipc for Socket {
    fn request(&self, kind: u32, payload: &str) -> Result<Vec<u8>, String> {
        let exchange = || {
            let mut stream = socket::open(&self.path)?;
            send(&mut stream, kind, payload)?;
            receive(&mut stream).map(|(_, reply)| reply)
        };
        exchange().map_err(|error| format!("Sway did not answer. {error}"))
    }
}

struct Raised {
    windows: Vec<WindowId>,
    at: Instant,
}

pub(crate) struct Sway {
    ipc: Arc<dyn Ipc>,
    events: PathBuf,
    own: i32,
    started: u64,
    stash: Arc<Mutex<BTreeSet<WindowId>>>,
    shown: Arc<Mutex<ShownWorkspaces>>,
    raised: Arc<Mutex<Option<Raised>>>,
}

pub(crate) fn connect() -> Result<Arc<dyn Compositor>, Refusal> {
    let unreachable = |reason: &str| Refusal::Unreachable(reason.into());
    let path = std::env::var_os("SWAYSOCK")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            unreachable("Sway did not tell Nimble where its socket is. Start Nimble from Sway.")
        })?;
    let server = socket::server(&path).ok_or_else(|| {
        unreachable("Sway is not answering. Nimble tries again every few seconds.")
    })?;
    if !socket::serves_this_session(&path) {
        return Err(unreachable(
            "Sway's socket belongs to another session. Start Nimble from this one.",
        ));
    }
    let sway = Sway::new(
        Arc::new(Socket { path: path.clone() }),
        path,
        super::connection::session_stamp(server),
    );
    sway.tree().map_err(Refusal::Unreachable)?;
    Ok(Arc::new(sway))
}

impl Sway {
    fn new(ipc: Arc<dyn Ipc>, events: PathBuf, started: u64) -> Self {
        Self {
            ipc,
            events,
            own: i32::try_from(std::process::id()).unwrap_or_default(),
            started,
            stash: Arc::default(),
            shown: Arc::default(),
            raised: Arc::default(),
        }
    }

    fn stash(&self) -> std::sync::MutexGuard<'_, BTreeSet<WindowId>> {
        self.stash.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn tree(&self) -> Result<Tree, String> {
        let reply = self.ipc.request(GET_TREE, "")?;
        read_tree(&reply, self.own, &mut self.stash())
    }

    fn left_scratchpad(&self, id: WindowId, steps: &[String]) {
        if steps.iter().any(|step| step == "floating disable") {
            self.stash().remove(&id);
        }
    }

    fn hold_size_while(&self, mark: &str, id: WindowId, asked: Frame, pause: impl Fn(Duration)) {
        let short = |now: i32, asked: i32| (0..SIZE_STEP).contains(&(asked - now));
        let mut corrections = 0;
        for _ in 0..LATE_TILE_CHECKS {
            pause(LATE_TILE_PAUSE);
            let Ok(tree) = self.tree() else {
                return;
            };
            let Ok(held) = tree.find(id) else {
                return;
            };
            if !held.marked(mark) || held.marked(TILE_AGAIN) || held.window.minimised {
                return;
            }
            let now = held.window.frame;
            if short(now.width, asked.width) && short(now.height, asked.height) {
                continue;
            }
            let _ = self.run(&[on(id, &[resize(asked), position(asked)])]);
            corrections += 1;
            if corrections == LATE_TILE_CORRECTIONS {
                return;
            }
        }
    }

    fn hold_size(&self, mark: &'static str, id: WindowId, frame: Frame) {
        let sway = Self {
            ipc: self.ipc.clone(),
            events: self.events.clone(),
            stash: self.stash.clone(),
            shown: self.shown.clone(),
            raised: self.raised.clone(),
            ..*self
        };
        let _ = std::thread::Builder::new()
            .name("nimble-sway-size".into())
            .spawn(move || sway.hold_size_while(mark, id, frame, std::thread::sleep));
    }

    fn bring_displaced_windows(&self) -> Result<(), String> {
        let tree = self.tree()?;
        let displaced = {
            let mut shown = self.shown.lock().unwrap_or_else(|p| p.into_inner());
            shown.displaced(tree.shown.clone())
        };
        if displaced.is_empty() {
            return Ok(());
        }
        let stranded = |held: &&Held| {
            !held.window.minimised
                && !held.window.on_current_workspace()
                && displaced.contains(&held.workspace)
        };
        let own = |held: &Held| held.kept() || held.marked(ABOVE);
        let apps: BTreeSet<i32> = tree
            .windows
            .iter()
            .filter(stranded)
            .filter(|held| own(held))
            .map(|held| held.window.pid)
            .collect();
        let commands: Vec<String> = tree
            .windows
            .iter()
            .filter(stranded)
            .filter(|held| own(held) || (held.window.transient && apps.contains(&held.window.pid)))
            .filter_map(|held| {
                let in_view = tree.shown.get(tree.workspaces.get(&held.workspace)?)?;
                let mut steps = vec![format!("move container to workspace {}", quoted(in_view))];
                steps.extend(held.focused.then(|| "focus".to_owned()));
                Some(on(held.window.id, &steps))
            })
            .collect();
        self.run(&commands)
    }

    fn run(&self, commands: &[String]) -> Result<(), String> {
        if commands.is_empty() {
            return Ok(());
        }
        #[derive(Deserialize)]
        struct Answer {
            success: bool,
            #[serde(default)]
            error: Option<String>,
        }
        let reply = self.ipc.request(RUN_COMMAND, &commands.join("; "))?;
        let answers: Vec<Answer> = serde_json::from_slice(&reply)
            .map_err(|error| format!("Sway sent an unreadable reply. {error}"))?;
        match answers.into_iter().find(|answer| !answer.success) {
            None => Ok(()),
            Some(refused) => Err(refused
                .error
                .unwrap_or_else(|| "Sway refused the request.".into())),
        }
    }
}

impl Compositor for Sway {
    fn session(&self) -> Session {
        Session::Sway
    }

    fn displays(&self) -> Result<Vec<Display>, String> {
        Ok(self.tree()?.displays)
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        Ok(self
            .tree()?
            .windows
            .into_iter()
            .map(|held| held.window)
            .collect())
    }

    fn focused(&self) -> Result<WindowId, String> {
        Ok(self.focused_window()?.map_or(0, |window| window.id))
    }

    fn focused_window(&self) -> Result<Option<Window>, String> {
        Ok(self
            .tree()?
            .windows
            .into_iter()
            .find(|held| held.focused)
            .map(|held| held.window))
    }

    fn pointer(&self) -> Result<(i32, i32), String> {
        Err("Sway does not report the pointer.".into())
    }

    fn pointer_moves(&self) -> Result<bool, String> {
        Ok(true)
    }

    fn move_pointer(&self, (x, y): (i32, i32)) -> Result<(), String> {
        self.run(&[format!("seat - cursor set {x} {y}")])
    }

    fn move_windows(&self, moves: &[Move]) -> Result<(), String> {
        let tree = self.tree()?;
        let mut commands = Vec::new();
        for change in moves {
            let Ok(held) = tree.find(change.id) else {
                continue;
            };
            let frame = Frame::from(change.frame);
            let mut steps = take_over(held);
            steps.push(resize(frame));
            if !held.window.minimised {
                steps.push(position(frame));
            }
            commands.push(on(change.id, &steps));
        }
        self.run(&commands)
    }

    fn place_bench_window(&self, id: WindowId, frame: Rect) -> Result<(), String> {
        let tree = self.tree()?;
        let held = tree.find(id)?;
        let mut steps = Vec::new();
        if !held.floating {
            steps.extend(["floating enable".to_owned(), add(BENCH, id)]);
        }
        let frame = Frame::from(frame);
        steps.extend([resize(frame), position(frame)]);
        self.run(&[on(id, &steps)])?;
        if !held.floating {
            self.hold_size(BENCH, id, frame);
        }
        Ok(())
    }

    fn float_above_tiles(&self, windows: &[WindowId]) -> Result<(), String> {
        let tree = self.tree()?;
        let ids: Vec<WindowId> = tree
            .windows
            .iter()
            .filter(|held| windows.contains(&held.window.id) && !held.floating)
            .map(|held| held.window.id)
            .collect();
        let commands: Vec<String> = ids
            .iter()
            .map(|&id| on(id, &["floating enable".to_owned(), add(ABOVE, id)]))
            .collect();
        self.run(&commands)?;
        if ids.is_empty() {
            return Ok(());
        }
        let floated = self.tree()?;
        for id in ids {
            if let Ok(held) = floated.find(id) {
                self.hold_size(ABOVE, id, held.window.frame);
            }
        }
        Ok(())
    }

    fn keep_above_tiles(&self) -> Result<bool, String> {
        let tree = self.tree()?;
        let found = tree.stacking(None);
        let mut raised = self.raised.lock().unwrap_or_else(|p| p.into_inner());
        let just_raised = raised
            .as_ref()
            .is_some_and(|last| last.windows == found.raise && last.at.elapsed() < RAISE_AGAIN);
        if !found.raise.is_empty() && !just_raised {
            let commands = tree.raise_above_tiles(&found.raise);
            *raised = Some(Raised {
                windows: found.raise,
                at: Instant::now(),
            });
            self.run(&commands)?;
        }
        Ok(found.can_be_covered)
    }

    fn keep(&self, windows: &[WindowId]) -> Result<(), String> {
        let tree = self.tree()?;
        let commands: Vec<String> = windows
            .iter()
            .filter_map(|id| tree.find(*id).ok())
            .filter(|held| !held.window.minimised && held.window.manageable())
            .filter_map(|held| {
                let steps = take_over(held);
                (!steps.is_empty()).then(|| on(held.window.id, &steps))
            })
            .collect();
        self.run(&commands)
    }

    fn release(&self, windows: Option<&[WindowId]>) -> Result<(), String> {
        let tree = self.tree()?;
        let mut commands = Vec::new();
        for held in &tree.windows {
            let id = held.window.id;
            if windows.is_some_and(|windows| !windows.contains(&id)) {
                continue;
            }
            let mut steps = Vec::new();
            if held.marked(ABOVE) {
                steps.extend(["floating disable".to_owned(), remove(ABOVE, id)]);
            }
            if held.marked(HIDDEN) {
                if held.window.minimised {
                    steps.extend(show(&tree, held));
                } else {
                    steps.push(remove(HIDDEN, id));
                }
            }
            if held.marked(TILE_AGAIN) {
                if held.window.minimised && !held.marked(HIDDEN) {
                    steps.push(add(CUT_TILED, id));
                } else {
                    steps.push("floating disable".into());
                }
                steps.push(remove(TILE_AGAIN, id));
                if held.marked(BENCH) {
                    steps.push(remove(BENCH, id));
                }
            }
            if held.marked(FREE) {
                steps.push(remove(FREE, id));
                if held.stashed() && (!held.window.minimised || held.marked(HIDDEN)) {
                    steps.extend(leave_scratchpad(held.window.frame));
                }
            }
            if held.fills_display_when_shown() {
                steps.push("fullscreen enable".into());
            }
            if held.marked(FULLSCREEN) {
                steps.push(remove(FULLSCREEN, id));
            }
            if !steps.is_empty() {
                commands.push(on(id, &steps));
                self.left_scratchpad(id, &steps);
            }
        }
        for (id, steps) in
            tree.dialogs_returning(|owner| windows.is_none_or(|windows| windows.contains(&owner)))
        {
            commands.push(on(id, &steps));
            self.left_scratchpad(id, &steps);
        }
        self.run(&commands)
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        let tree = self.tree()?;
        let held = tree.find(id)?;
        let showing = held.window.minimised && !held.stashed_by_you();
        let mut steps = if showing {
            show(&tree, held)
        } else {
            Vec::new()
        };
        let kept = tree.windows.iter().find(|other| {
            other.marked(FULLSCREEN) && other.window.fullscreen && !other.window.minimised
        });
        let Some(kept) = kept else {
            steps.push("focus".into());
            if showing && held.fills_display_when_shown() {
                steps.extend(["fullscreen enable".to_owned(), remove(FULLSCREEN, id)]);
            }
            let mut commands = vec![on(id, &steps)];
            commands.extend(showing.then(|| keep_fullscreen(&tree, id)).flatten());
            let dialogs = if showing {
                tree.dialogs_returning(|owner| owner == id)
            } else {
                Vec::new()
            };
            commands.extend(dialogs.iter().map(|(id, steps)| on(*id, steps)));
            commands.extend(tree.raise_above_tiles(&tree.stacking(Some(id)).raise));
            self.run(&commands)?;
            self.left_scratchpad(id, &steps);
            for (id, steps) in &dialogs {
                self.left_scratchpad(*id, steps);
            }
            return Ok(());
        };
        let covering = kept.window.id;
        let mut commands = Vec::new();
        if !steps.is_empty() && covering != id {
            commands.push(on(id, &steps));
        }
        commands.push(on(
            covering,
            &[
                "focus".to_owned(),
                "fullscreen enable".to_owned(),
                remove(FULLSCREEN, covering),
            ],
        ));
        self.run(&commands)?;
        self.left_scratchpad(id, &steps);
        Ok(())
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        let tree = self.tree()?;
        let held = tree.find(id)?;
        let Some(focused) = tree.windows.iter().find(|held| held.focused) else {
            return Ok(());
        };
        let covered = tree
            .windows
            .iter()
            .any(|held| held.window.fullscreen && held.window.on_current_workspace());
        if !held.floating || covered || !held.window.on_current_workspace() || held.window.minimised
        {
            return Ok(());
        }
        let focus = |id| on(id, &["focus".to_owned()]);
        let mut commands = vec![focus(id)];
        if focused.window.id != id {
            commands.push(focus(focused.window.id));
        }
        commands.extend(tree.raise_above_tiles(&tree.stacking(Some(id)).raise));
        self.run(&commands)
    }

    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        self.set_all_minimised(&[id], minimised)
    }

    fn set_all_minimised(&self, ids: &[WindowId], minimised: bool) -> Result<(), String> {
        let tree = self.tree()?;
        let mut changes = Vec::new();
        let mut fullscreen = None;
        for &id in ids {
            let held = tree.find(id)?;
            if held.window.minimised == minimised {
                continue;
            }
            let steps = if minimised {
                hide(held)
            } else if held.stashed_by_you() {
                vec!["scratchpad show".to_owned()]
            } else {
                fullscreen = keep_fullscreen(&tree, id);
                show(&tree, held)
            };
            changes.push((id, steps));
        }
        changes.extend(if minimised {
            tree.dialogs_leaving(ids)
        } else {
            tree.dialogs_returning(|owner| ids.contains(&owner))
        });
        let filling = ids.iter().filter(|&&id| {
            !minimised
                && tree
                    .find(id)
                    .is_ok_and(|held| held.fills_display_when_shown())
        });
        let commands: Vec<String> = changes
            .iter()
            .map(|(id, steps)| on(*id, steps))
            .chain(fullscreen)
            .chain(filling.map(|&id| on(id, &["fullscreen enable".to_owned()])))
            .collect();
        self.run(&commands)?;
        for (id, steps) in &changes {
            self.left_scratchpad(*id, steps);
        }
        Ok(())
    }

    fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
        let tree = self.tree()?;
        let held = tree.find(id)?;
        if held.stashed_by_you() && !held.kept() {
            return if held.window.minimised {
                Ok(())
            } else {
                self.run(&[on(id, &["move scratchpad".to_owned()])])
            };
        }
        let mut steps = Vec::new();
        if held.marked(HIDDEN) {
            steps.push(remove(HIDDEN, id));
        }
        steps.push(add(if held.floating { CUT } else { CUT_TILED }, id));
        if !held.window.minimised {
            steps.push("move scratchpad".into());
        }
        let mut commands = vec![on(id, &steps)];
        let dialogs = tree.dialogs_leaving(&[id]);
        commands.extend(dialogs.iter().map(|(id, steps)| on(*id, steps)));
        self.run(&commands)
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        self.run(&[on(id, &["kill".to_owned()])])
    }

    fn place_surface(&self, title: &str, frame: Rect) -> Result<(), String> {
        let tree = self.tree()?;
        let own = tree
            .windows
            .iter()
            .find(|held| held.window.nimble && held.window.title == title)
            .ok_or("The window is not open yet.")?;
        let mut steps = vec![
            "floating enable".to_owned(),
            "border none".to_owned(),
            resize(frame.into()),
            position(frame.into()),
        ];
        if own.marked(ABOVE) {
            steps.push(remove(ABOVE, own.window.id));
        }
        self.run(&[on(own.window.id, &steps)])
    }

    fn session_started(&self) -> u64 {
        self.started
    }

    fn follow(&self, listener: &dyn Fn(Event)) -> Result<(), String> {
        let lost = |error: std::io::Error| format!("The connection to Sway closed. {error}");
        let mut stream = socket::open(&self.events).map_err(lost)?;
        send(
            &mut stream,
            SUBSCRIBE,
            r#"["window","workspace","output","shutdown"]"#,
        )
        .map_err(lost)?;
        receive(&mut stream).map_err(lost)?;
        stream.set_read_timeout(None).map_err(lost)?;
        let _ = self.bring_displaced_windows();
        listener(Event::Displays);
        loop {
            let (kind, payload) = receive(&mut stream).map_err(lost)?;
            if kind == SHUTDOWN_EVENT {
                return Err("Sway closed.".into());
            }
            if kind == WORKSPACE_EVENT || kind == OUTPUT_EVENT {
                let _ = self.bring_displaced_windows();
            }
            for event in events(kind, &payload) {
                listener(*event);
            }
        }
    }

    fn reports_moves(&self) -> bool {
        false
    }
}

fn events(kind: u32, payload: &[u8]) -> &'static [Event] {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Change {
        change: String,
    }
    let change = || {
        serde_json::from_slice::<Change>(payload)
            .unwrap_or_default()
            .change
    };
    match kind {
        OUTPUT_EVENT => &[Event::Displays],
        WORKSPACE_EVENT => &[Event::Windows, Event::Focus],
        WINDOW_EVENT => match change().as_str() {
            "mark" | "title" | "urgent" => &[],
            "focus" => &[Event::Focus],
            _ => &[Event::Windows, Event::Focus],
        },
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::{Value, json};

    use super::*;

    #[derive(Default)]
    struct Fake {
        tree: Mutex<Value>,
        commands: Mutex<Vec<String>>,
        refuse: bool,
    }

    impl Ipc for Fake {
        fn request(&self, kind: u32, payload: &str) -> Result<Vec<u8>, String> {
            if kind == GET_TREE {
                return Ok(self.tree.lock().unwrap().to_string().into_bytes());
            }
            self.commands.lock().unwrap().push(payload.into());
            Ok(if self.refuse {
                br#"[{"success":true},{"success":false,"error":"No matching node."}]"#.to_vec()
            } else {
                br#"[{"success":true}]"#.to_vec()
            })
        }
    }

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Value {
        json!({ "x": x, "y": y, "width": width, "height": height })
    }

    fn view(id: u64, kind: &str, marks: &[&str]) -> Value {
        json!({
            "id": id, "type": kind, "name": format!("Window {id}"), "pid": 40 + id,
            "app_id": "foot", "window_properties": null,
            "rect": rect(10, 30, 400, 280), "deco_rect": rect(0, 0, 400, 20),
            "focused": id == 1, "fullscreen_mode": 0, "marks": marks,
            "scratchpad_state": "none", "nodes": [], "floating_nodes": [],
        })
    }

    fn tree(
        tiled: Vec<Value>,
        floating: Vec<Value>,
        away: Vec<Value>,
        hidden: Vec<Value>,
    ) -> Value {
        json!({ "id": 1, "type": "root", "name": "root", "rect": rect(0, 0, 2280, 800), "nodes": [
            { "id": 2, "type": "output", "name": "__i3", "rect": rect(0, 0, 2280, 800),
              "current_workspace": "__i3_scratch", "nodes": [
                { "id": 3, "type": "workspace", "name": "__i3_scratch", "nodes": [], "floating_nodes": hidden }] },
            { "id": 4, "type": "output", "name": "DP-2", "make": "Dell", "model": "U2723", "scale": 2.0,
              "rect": rect(1280, 0, 1000, 700), "current_workspace": "2", "nodes": [
                { "id": 5, "type": "workspace", "name": "2", "rect": rect(1280, 0, 1000, 700), "nodes": [] }] },
            { "id": 6, "type": "output", "name": "eDP-1", "make": "Unknown", "model": "Unknown", "scale": 1.0,
              "rect": rect(0, 0, 1280, 800), "current_workspace": "1", "nodes": [
                { "id": 7, "type": "workspace", "name": "1", "rect": rect(0, 34, 1280, 766),
                  "nodes": [{ "id": 8, "type": "con", "name": null, "rect": rect(0, 34, 1280, 766), "nodes": tiled }],
                  "floating_nodes": floating },
                { "id": 9, "type": "workspace", "name": "9", "rect": rect(0, 34, 1280, 766), "nodes": away }] },
        ]})
    }

    fn sway(tree: Value) -> (Arc<Fake>, Sway) {
        let fake = Arc::new(Fake {
            tree: Mutex::new(tree),
            ..Fake::default()
        });
        (fake.clone(), Sway::new(fake, PathBuf::from("/nowhere"), 77))
    }

    fn sent(fake: &Fake) -> Vec<String> {
        std::mem::take(&mut *fake.commands.lock().unwrap())
    }

    fn stashed(id: u64, marks: &[&str]) -> Value {
        let mut view = view(id, "floating_con", marks);
        view["scratchpad_state"] = json!("fresh");
        view["deco_rect"] = rect(0, 0, 0, 0);
        view
    }

    const FRAME: Rect = Rect {
        x: 5,
        y: 40,
        width: 600,
        height: 500,
    };

    #[test]
    fn reads_displays_left_to_right_with_the_space_panels_leave() {
        let (_, sway) = sway(tree(vec![], vec![], vec![], vec![]));
        let displays = sway.displays().unwrap();
        let ids: Vec<_> = displays.iter().map(|display| display.id.as_str()).collect();
        assert_eq!(ids, ["eDP-1", "DP-2"]);
        assert_eq!(displays[0].name, "eDP-1");
        assert_eq!(displays[0].work_area.y, 34);
        assert!(displays[0].primary && !displays[1].primary);
        assert_eq!(
            (displays[1].name.as_str(), displays[1].scale),
            ("Dell U2723", 2.0)
        );
    }

    #[test]
    fn tells_managed_hidden_foreign_and_away_windows_apart() {
        let mut dialog = view(4, "floating_con", &[]);
        dialog["pid"] = json!(41);
        let mut pinned = view(5, "floating_con", &[]);
        pinned["sticky"] = json!(true);
        let (_, sway) = sway(tree(
            vec![view(1, "con", &[])],
            vec![dialog, pinned],
            vec![view(6, "con", &[])],
            vec![
                stashed(2, &["_nimble_tile_2", "_nimble_hidden_2"]),
                stashed(3, &[]),
            ],
        ));
        let windows = sway.windows().unwrap();
        let find = |id| windows.iter().find(|window| window.id == id).unwrap();
        assert_eq!(
            Rect::from(find(1).frame),
            Rect {
                x: 10,
                y: 10,
                width: 400,
                height: 300
            }
        );
        assert!(find(1).manageable() && find(1).on_current_workspace());
        assert!(find(2).hidden_by_nimble && find(2).minimised && find(2).on_current_workspace());
        assert!(find(3).minimised && !find(3).hidden_by_nimble);
        assert!(!find(3).on_current_workspace());
        assert!(find(4).transient);
        assert!(!find(5).transient && find(5).left_alone());
        assert!(!find(6).on_current_workspace());
        assert_eq!(sway.focused().unwrap(), 1);
        assert_eq!(sway.session_started(), 77);
    }

    #[test]
    fn a_bench_window_keeps_its_size_when_its_old_tile_arrives_late() {
        let frame = |view: &mut Value, width: i32, height: i32| {
            view["rect"] = rect(0, 20, width, height - 20);
        };
        let with = |width, height, marks: &[&str]| {
            let mut window = view(1, "floating_con", marks);
            frame(&mut window, width, height);
            tree(vec![], vec![window], vec![], vec![])
        };
        let asked = Frame::from(FRAME);
        let placed = with(600, 500, &["_nimble_bench_1"]);
        let (fake, sway) = sway(placed.clone());
        let checks = Mutex::new(0);
        sway.hold_size_while(BENCH, 1, asked, |_| {
            let mut checks = checks.lock().unwrap();
            *checks += 1;
            *fake.tree.lock().unwrap() = match *checks {
                3 => with(1280, 800, &["_nimble_bench_1"]),
                5 => with(426, 800, &["_nimble_bench_1"]),
                6 => with(590, 480, &["_nimble_bench_1"]),
                _ => placed.clone(),
            };
        });
        assert_eq!(
            sent(&fake),
            ["[con_id=1] resize set width 600 px height 500 px, move absolute position 5 px 40 px";
                2]
        );
        assert_eq!(*checks.lock().unwrap(), LATE_TILE_CHECKS);

        *fake.tree.lock().unwrap() = with(900, 700, &["_nimble_bench_1"]);
        sway.hold_size_while(BENCH, 1, asked, |_| {});
        assert_eq!(sent(&fake).len(), LATE_TILE_CORRECTIONS);

        for marks in [&[][..], &["_nimble_bench_1", "_nimble_tile_1"]] {
            *fake.tree.lock().unwrap() = with(1280, 800, marks);
            sway.hold_size_while(BENCH, 1, asked, |_| {});
            assert!(sent(&fake).is_empty());
        }
    }

    #[test]
    fn managed_windows_float_and_remember_to_tile_again() {
        let (fake, sway) = sway(tree(
            vec![view(1, "con", &[])],
            vec![view(5, "floating_con", &[])],
            vec![],
            vec![stashed(2, &["_nimble_tile_2", "_nimble_hidden_2"])],
        ));
        let moves = [1, 2, 5, 99].map(|id| Move { id, frame: FRAME });
        sway.move_windows(&moves).unwrap();
        assert_eq!(
            sent(&fake),
            [
                "[con_id=1] floating enable, mark --add _nimble_tile_1, resize set width 600 px height 500 px, move absolute position 5 px 40 px; \
              [con_id=2] resize set width 600 px height 500 px; \
              [con_id=5] mark --add _nimble_free_5, resize set width 600 px height 500 px, move absolute position 5 px 40 px"
            ]
        );
        sway.keep(&[1, 2]).unwrap();
        assert_eq!(
            sent(&fake),
            ["[con_id=1] floating enable, mark --add _nimble_tile_1"]
        );
    }

    #[test]
    fn a_bench_floats_only_the_windows_it_places() {
        let (fake, sway) = sway(tree(vec![view(1, "con", &[])], vec![], vec![], vec![]));
        sway.place_bench_window(1, FRAME).unwrap();
        assert_eq!(
            sent(&fake),
            [
                "[con_id=1] floating enable, mark --add _nimble_bench_1, resize set width 600 px height 500 px, move absolute position 5 px 40 px"
            ]
        );
        assert!(sway.place_bench_window(99, FRAME).is_err());
    }

    #[test]
    fn hiding_uses_the_scratchpad_and_leaves_yours_alone() {
        let (fake, sway) = sway(tree(
            vec![view(1, "con", &[])],
            vec![],
            vec![],
            vec![stashed(2, &["_nimble_tile_2", "_nimble_hidden_2"])],
        ));
        sway.set_minimised(1, true).unwrap();
        sway.set_minimised(2, true).unwrap();
        assert_eq!(
            sent(&fake),
            [
                "[con_id=1] floating enable, mark --add _nimble_tile_1, mark --add _nimble_hidden_1, move scratchpad"
            ]
        );
        sway.set_minimised(2, false).unwrap();
        assert_eq!(
            sent(&fake),
            [
                "[con_id=2] move container to output \"eDP-1\", move absolute position 10 px 30 px, unmark _nimble_hidden_2"
            ]
        );
        sway.hide_for_user(1).unwrap();
        assert_eq!(
            sent(&fake),
            ["[con_id=1] mark --add _nimble_cut_tiled_1, move scratchpad"]
        );
    }

    #[test]
    fn a_workspace_hides_and_shows_its_windows_in_one_request() {
        let (fake, sway) = sway(tree(
            vec![view(1, "con", &[]), view(2, "con", &[])],
            vec![],
            vec![],
            vec![
                stashed(3, &["_nimble_hidden_3"]),
                stashed(4, &["_nimble_hidden_4"]),
            ],
        ));
        sway.set_all_minimised(&[1, 2, 3], true).unwrap();
        let hidden = sent(&fake);
        assert_eq!(hidden.len(), 1, "{hidden:?}");
        assert_eq!(hidden[0].matches("move scratchpad").count(), 2);
        sway.set_all_minimised(&[3, 4], false).unwrap();
        let shown = sent(&fake);
        assert_eq!(shown.len(), 1, "{shown:?}");
        for id in [3, 4] {
            assert!(shown[0].contains(&format!("unmark _nimble_hidden_{id}")));
        }
        assert!(sway.set_all_minimised(&[1, 99], true).is_err());
        assert!(sent(&fake).is_empty());
    }

    #[test]
    fn a_window_a_leader_cut_hid_tiles_again_when_it_shows() {
        let (fake, sway) = sway(tree(
            vec![],
            vec![],
            vec![],
            vec![stashed(2, &["_nimble_cut_tiled_2"])],
        ));
        sway.focus(2).unwrap();
        assert_eq!(
            sent(&fake),
            [
                "[con_id=2] move container to output \"eDP-1\", floating disable, unmark _nimble_cut_tiled_2, focus"
            ]
        );
    }

    #[test]
    fn raising_a_window_gives_focus_back_in_the_same_request() {
        let floating = |id| view(id, "floating_con", &[]);
        let (fake, sway) = sway(tree(
            vec![view(4, "con", &[])],
            vec![floating(1), floating(2)],
            vec![floating(5)],
            vec![stashed(3, &["_nimble_hidden_3"])],
        ));
        for id in [1, 2, 3, 4, 5] {
            sway.raise(id).unwrap();
        }
        assert_eq!(
            sent(&fake),
            ["[con_id=1] focus", "[con_id=2] focus; [con_id=1] focus"]
        );
        assert!(sway.raise(99).is_err());

        let mut covering = view(1, "con", &[]);
        covering["fullscreen_mode"] = json!(1);
        for tiled in [vec![covering], vec![]] {
            *fake.tree.lock().unwrap() = tree(tiled, vec![floating(2)], vec![], vec![]);
            sway.raise(2).unwrap();
            assert!(sent(&fake).is_empty());
        }
    }

    #[test]
    fn switching_back_to_a_workspace_keeps_its_fullscreen_window_fullscreen() {
        let fullscreen = |marks: &[&str]| {
            let mut covering = view(3, "con", marks);
            covering["fullscreen_mode"] = json!(1);
            covering
        };
        let (fake, sway) = sway(tree(
            vec![view(1, "con", &[]), fullscreen(&[])],
            vec![],
            vec![],
            vec![stashed(2, &["_nimble_hidden_2"])],
        ));
        sway.set_minimised(2, false).unwrap();
        let shown = sent(&fake);
        assert!(
            shown[0].ends_with("[con_id=3] fullscreen enable, mark --add _nimble_fullscreen_3"),
            "{shown:?}"
        );

        *fake.tree.lock().unwrap() = tree(
            vec![view(1, "con", &[]), fullscreen(&["_nimble_fullscreen_3"])],
            vec![],
            vec![],
            vec![],
        );
        sway.focus(1).unwrap();
        assert_eq!(
            sent(&fake),
            ["[con_id=3] focus, fullscreen enable, unmark _nimble_fullscreen_3"]
        );
    }

    #[test]
    fn a_full_screen_window_hides_and_comes_back_full_screen() {
        let mut covering = view(3, "con", &[]);
        covering["fullscreen_mode"] = json!(1);
        let (fake, sway) = sway(tree(vec![covering], vec![], vec![], vec![]));
        sway.set_all_minimised(&[3], true).unwrap();
        assert_eq!(
            sent(&fake),
            [
                "[con_id=3] floating enable, mark --add _nimble_tile_3, mark --add _nimble_fullscreen_3, mark --add _nimble_hidden_3, move scratchpad"
            ]
        );
        let marks = ["_nimble_tile_3", "_nimble_fullscreen_3", "_nimble_hidden_3"];
        *fake.tree.lock().unwrap() = tree(
            vec![],
            vec![],
            vec![],
            vec![stashed(3, &marks), stashed(2, &["_nimble_hidden_2"])],
        );
        let hidden = sway.windows().unwrap();
        assert!(
            hidden
                .iter()
                .any(|window| window.id == 3 && window.fullscreen)
        );
        sway.set_all_minimised(&[3, 2], false).unwrap();
        let shown = sent(&fake);
        assert!(
            shown[0].ends_with("; [con_id=3] fullscreen enable"),
            "{shown:?}"
        );
        sway.release(None).unwrap();
        let released = sent(&fake);
        assert!(
            released[0].contains("fullscreen enable, unmark _nimble_fullscreen_3"),
            "{released:?}"
        );
    }

    #[test]
    fn a_dialog_hides_and_returns_with_the_last_window_of_its_app() {
        let of_app = |mut view: Value| {
            view["pid"] = json!(41);
            view
        };
        let tile = |id: u64| of_app(view(id, "floating_con", &[&format!("_nimble_tile_{id}")]));
        let dialog = of_app(view(9, "floating_con", &[]));
        let (fake, sway) = sway(tree(vec![], vec![tile(1), tile(2), dialog], vec![], vec![]));
        sway.set_all_minimised(&[1], true).unwrap();
        assert!(!sent(&fake)[0].contains("con_id=9"));
        sway.set_all_minimised(&[1, 2], true).unwrap();
        let hidden = sent(&fake);
        assert!(
            hidden[0].ends_with("[con_id=9] mark --add _nimble_dialog_9_1, move scratchpad"),
            "{hidden:?}"
        );

        let stashed_tile = of_app(stashed(1, &["_nimble_tile_1", "_nimble_hidden_1"]));
        let stashed_dialog = of_app(stashed(9, &["_nimble_dialog_9_1"]));
        *fake.tree.lock().unwrap() = tree(
            vec![],
            vec![],
            vec![],
            vec![stashed_tile, stashed_dialog.clone()],
        );
        let windows = sway.windows().unwrap();
        let away = windows.iter().find(|window| window.id == 9).unwrap();
        assert!(away.transient && !away.hidden_by_nimble);
        let returns = "[con_id=9] move container to output \"eDP-1\"";
        sway.set_all_minimised(&[1], false).unwrap();
        let shown = sent(&fake);
        assert!(
            shown[0].contains(returns) && shown[0].contains("unmark _nimble_dialog_9_1"),
            "{shown:?}"
        );

        *fake.tree.lock().unwrap() = tree(
            vec![],
            vec![],
            vec![],
            vec![stashed_dialog, stashed(2, &["_nimble_hidden_2"])],
        );
        sway.set_all_minimised(&[2], false).unwrap();
        assert!(sent(&fake)[0].contains(returns));
    }

    #[test]
    fn windows_left_alone_go_back_above_the_tile_that_covers_them() {
        let mut dialog = view(9, "floating_con", &[]);
        dialog["pid"] = json!(41);
        let scratch = stashed(8, &[]);
        let tile = view(1, "floating_con", &["_nimble_tile_1"]);
        let covered = tree(vec![], vec![dialog, scratch, tile.clone()], vec![], vec![]);
        let (fake, sway) = sway(covered);
        assert_eq!(sway.keep_above_tiles(), Ok(true));
        assert_eq!(
            sent(&fake),
            [
                "[con_id=9] floating disable, floating enable, resize set width 400 px height 300 px, move absolute position 10 px 10 px; \
                 [con_id=8] move scratchpad, move container to mark _nimble_tile_1, move absolute position 10 px 30 px"
            ]
        );
        assert_eq!(sway.keep_above_tiles(), Ok(true));
        assert!(sent(&fake).is_empty());

        *fake.tree.lock().unwrap() = tree(vec![], vec![tile], vec![], vec![]);
        assert_eq!(sway.keep_above_tiles(), Ok(false));
        assert!(sent(&fake).is_empty());
    }

    #[test]
    fn a_window_left_out_floats_until_management_ends() {
        let (fake, sway) = sway(tree(
            vec![view(1, "con", &[])],
            vec![view(2, "floating_con", &[])],
            vec![],
            vec![],
        ));
        sway.float_above_tiles(&[1, 2]).unwrap();
        assert_eq!(
            sent(&fake)[0],
            "[con_id=1] floating enable, mark --add _nimble_above_1"
        );
        *fake.tree.lock().unwrap() = tree(
            vec![],
            vec![view(1, "floating_con", &["_nimble_above_1"])],
            vec![],
            vec![],
        );
        let windows = sway.windows().unwrap();
        assert!(!windows[0].transient);
        sway.keep(&[1]).unwrap();
        assert_eq!(
            sent(&fake).last().unwrap(),
            "[con_id=1] unmark _nimble_above_1, mark --add _nimble_tile_1"
        );
        sway.release(None).unwrap();
        assert_eq!(
            sent(&fake).last().unwrap(),
            "[con_id=1] floating disable, unmark _nimble_above_1"
        );
    }

    #[test]
    fn an_unplugged_displays_windows_join_the_workspace_in_view() {
        let (fake, sway) = sway(tree(vec![], vec![], vec![], vec![]));
        sway.bring_displaced_windows().unwrap();
        let own = view(1, "floating_con", &["_nimble_tile_1"]);
        let yours = view(2, "floating_con", &[]);
        let mut left = tree(vec![], vec![], vec![], vec![]);
        left["nodes"].as_array_mut().unwrap().remove(1);
        left["nodes"][1]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({
            "id": 5, "type": "workspace", "name": "2", "rect": rect(0, 34, 1280, 766),
            "nodes": [], "floating_nodes": [own, yours] }));
        *fake.tree.lock().unwrap() = left;
        sway.bring_displaced_windows().unwrap();
        assert_eq!(
            sent(&fake),
            ["[con_id=1] move container to workspace \"1\", focus"]
        );
        sway.bring_displaced_windows().unwrap();
        assert!(sent(&fake).is_empty());
    }

    #[test]
    fn a_leader_cut_keeps_your_scratchpad_window_in_the_scratchpad() {
        let showing = stashed(1, &[]);
        let (fake, sway) = sway(tree(
            vec![],
            vec![showing],
            vec![],
            vec![stashed(2, &[]), stashed(3, &["_nimble_cut_3"])],
        ));
        sway.focus(2).unwrap();
        sway.hide_for_user(2).unwrap();
        sway.hide_for_user(1).unwrap();
        assert_eq!(
            sent(&fake),
            ["[con_id=2] focus", "[con_id=1] move scratchpad"]
        );
        sway.focus(3).unwrap();
        assert!(sent(&fake)[0].contains("floating disable, floating enable"));
        let windows = sway.windows().unwrap();
        let shown = windows.iter().find(|window| window.id == 1).unwrap();
        assert!(shown.left_alone() && shown.manageable());
        sway.set_minimised(2, false).unwrap();
        assert_eq!(sent(&fake), ["[con_id=2] scratchpad show"]);
    }

    #[test]
    fn older_sway_remembers_which_windows_were_in_the_scratchpad() {
        let silent = |id, marks: &[&str]| {
            let mut window = stashed(id, marks);
            window.as_object_mut().unwrap().remove("scratchpad_state");
            window
        };
        let cut = ["_nimble_cut_3"];
        let (fake, sway) = sway(tree(
            vec![],
            vec![silent(1, &[])],
            vec![],
            vec![silent(2, &[]), silent(3, &cut)],
        ));
        sway.focus(2).unwrap();
        sway.focus(3).unwrap();
        assert_eq!(sent(&fake)[0], "[con_id=2] focus");
        *fake.tree.lock().unwrap() = tree(
            vec![],
            vec![silent(1, &[]), silent(2, &[]), silent(3, &[])],
            vec![],
            vec![],
        );
        let windows = sway.windows().unwrap();
        let alone: Vec<_> = windows.iter().map(Window::left_alone).collect();
        assert_eq!(alone, [false, true, false]);
        sway.hide_for_user(2).unwrap();
        assert_eq!(sent(&fake), ["[con_id=2] move scratchpad"]);
    }

    #[test]
    fn turning_management_off_gives_every_window_back() {
        let (fake, sway) = sway(tree(
            vec![],
            vec![
                view(1, "floating_con", &["_nimble_tile_1", "_nimble_bench_1"]),
                view(5, "floating_con", &["_nimble_free_5"]),
                view(6, "floating_con", &["_nimble_bench_6"]),
                view(7, "floating_con", &["yours"]),
            ],
            vec![],
            vec![
                stashed(2, &["_nimble_tile_2", "_nimble_hidden_2"]),
                stashed(3, &[]),
                stashed(4, &["_nimble_tile_4", "_nimble_cut_4"]),
            ],
        ));
        sway.release(Some(&[1])).unwrap();
        assert_eq!(
            sent(&fake),
            ["[con_id=1] floating disable, unmark _nimble_tile_1, unmark _nimble_bench_1"]
        );
        sway.release(None).unwrap();
        assert_eq!(
            sent(&fake)[0].split("; ").collect::<Vec<_>>(),
            [
                "[con_id=2] move container to output \"eDP-1\", move absolute position 10 px 30 px, unmark _nimble_hidden_2, floating disable, unmark _nimble_tile_2",
                "[con_id=4] mark --add _nimble_cut_tiled_4, unmark _nimble_tile_4",
                "[con_id=1] floating disable, unmark _nimble_tile_1, unmark _nimble_bench_1",
                "[con_id=5] unmark _nimble_free_5",
            ]
        );
    }

    #[test]
    fn a_refused_command_explains_itself() {
        let fake = Arc::new(Fake {
            tree: Mutex::new(tree(vec![view(1, "con", &[])], vec![], vec![], vec![])),
            refuse: true,
            ..Fake::default()
        });
        let sway = Sway::new(fake, PathBuf::new(), 0);
        assert_eq!(sway.close(1), Err("No matching node.".into()));
    }

    #[test]
    fn only_changes_that_matter_wake_nimble() {
        let window = |change: &str| {
            events(
                WINDOW_EVENT,
                json!({ "change": change }).to_string().as_bytes(),
            )
        };
        assert!(window("mark").is_empty() && window("title").is_empty());
        assert_eq!(window("focus"), [Event::Focus]);
        assert_eq!(window("new"), [Event::Windows, Event::Focus]);
        assert_eq!(events(OUTPUT_EVENT, b"{}"), [Event::Displays]);
        assert!(events(EVENT | 20, b"{}").is_empty());
    }

    #[test]
    fn messages_carry_sways_header() {
        let mut bytes = Vec::from(*MAGIC);
        bytes.extend_from_slice(&2_u32.to_ne_bytes());
        bytes.extend_from_slice(&GET_TREE.to_ne_bytes());
        bytes.extend_from_slice(b"{}");
        assert_eq!(
            receive(&mut bytes.as_slice()).unwrap(),
            (GET_TREE, b"{}".to_vec())
        );
        assert!(receive(&mut &b"not a sway message"[..]).is_err());
        assert!(receive(&mut &bytes[..10]).is_err());
    }
}
