mod bus;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::{
    Compositor, Event, Refusal, Session,
    model::{Display, Frame, Window},
};
use crate::tiling::{Move, Rect, WindowId};

const EVENTS: &str = "nimble-events";
const COMMAND: &str = "nimble-command";
const SHARED: &str = include_str!("shared.js");
const FOLLOW: &str = include_str!("events.js");
const RUN: &str = include_str!("command.js");

const OLDEST: u32 = 6;
const ANSWER: Duration = Duration::from_secs(3);
const LANDING: Duration = Duration::from_millis(300);
const STILL_LOADED: Duration = Duration::from_secs(2);
const HAND_LIFE: Duration = Duration::from_secs(3);
const IDLE: Duration = Duration::from_secs(10);
const LOAD_AGAIN: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Message {
    Snapshot,
    Moved,
    Resized,
    Done,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Snapshot {
    displays: Vec<Display>,
    windows: Vec<Window>,
    active: WindowId,
    #[serde(default)]
    beneath: Option<WindowId>,
}

impl Snapshot {
    fn ordered(mut self) -> Self {
        self.displays
            .sort_by_key(|display| (display.frame.x, display.frame.y, display.id.clone()));
        for (index, display) in self.displays.iter_mut().enumerate() {
            display.index = index;
        }
        self
    }
}

#[derive(Debug, Default, Deserialize)]
struct Answer {
    snapshot: Snapshot,
    pointer: (i32, i32),
    missing: Vec<WindowId>,
}

#[derive(Default)]
struct State {
    sender: String,
    token: String,
    turns: u64,
    snapshot: Option<Snapshot>,
    answer: Option<(String, Answer)>,
    hidden: BTreeSet<WindowId>,
    hiding: BTreeSet<WindowId>,
    refused: BTreeMap<WindowId, Frame>,
    by_hand: BTreeMap<WindowId, Option<Instant>>,
    listener: Option<Sender<Event>>,
    used: Option<Instant>,
    failed: Option<(Instant, String)>,
    closing: bool,
}

#[derive(Default)]
pub(super) struct Inbox {
    state: Mutex<State>,
    changed: Condvar,
}

fn read<T: DeserializeOwned>(json: &str) -> Option<T> {
    serde_json::from_str(json)
        .map_err(|error| eprintln!("KWin sent an unreadable message. {error}"))
        .ok()
}

fn same_window_ignoring_title(a: &Window, b: &Window) -> bool {
    let Window {
        title: _,
        id,
        pid,
        wm_class,
        app_id,
        frame,
        monitor,
        minimised,
        normal,
        transient,
        resizable,
        fullscreen,
        maximised,
        resized_by_hand,
        fixed_size,
        nimble,
        current_workspace,
        shown,
        hidden_by_nimble,
        everywhere,
    } = a;
    *id == b.id
        && *pid == b.pid
        && *wm_class == b.wm_class
        && *app_id == b.app_id
        && *frame == b.frame
        && *monitor == b.monitor
        && *minimised == b.minimised
        && *normal == b.normal
        && *transient == b.transient
        && *resizable == b.resizable
        && *fullscreen == b.fullscreen
        && *maximised == b.maximised
        && *resized_by_hand == b.resized_by_hand
        && *fixed_size == b.fixed_size
        && *nimble == b.nimble
        && *current_workspace == b.current_workspace
        && *shown == b.shown
        && *hidden_by_nimble == b.hidden_by_nimble
        && *everywhere == b.everywhere
}

fn change(before: Option<&Snapshot>, now: &Snapshot) -> Option<Event> {
    let Some(before) = before else {
        return Some(Event::Displays);
    };
    if before.displays != now.displays {
        return Some(Event::Displays);
    }
    if before.windows.len() != now.windows.len()
        || !before
            .windows
            .iter()
            .zip(&now.windows)
            .all(|(a, b)| same_window_ignoring_title(a, b))
    {
        return Some(Event::Windows);
    }
    (before.active != now.active).then_some(Event::Focus)
}

impl Inbox {
    fn want(&self) {
        if self.lock().used.replace(Instant::now()).is_none() {
            self.changed.notify_all();
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn wait_for<T>(&self, limit: Duration, ready: impl Fn(&mut State) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + limit;
        let mut state = self.lock();
        loop {
            if let Some(found) = ready(&mut state) {
                return Some(found);
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    pub(super) fn receive(&self, sender: &str, message: Message, token: &str, json: &str) {
        let mut state = self.lock();
        if state.sender.is_empty() || sender != state.sender {
            return;
        }
        if message == Message::Done {
            if let Some(mut answer) = read::<Answer>(json) {
                state.accept(std::mem::take(&mut answer.snapshot));
                state.answer = Some((token.to_owned(), answer));
            }
        } else if token == state.token {
            match message {
                Message::Snapshot => {
                    if let Some(snapshot) = read(json) {
                        state.accept(snapshot);
                    }
                }
                Message::Resized => {
                    if let Some((id, under_way)) = read::<(WindowId, bool)>(json) {
                        let ended = (!under_way).then(Instant::now);
                        state.by_hand.insert(id, ended);
                    }
                }
                _ => {
                    if let Some((id, frame)) = read(json) {
                        state.moved(id, frame);
                    }
                }
            }
        }
        self.changed.notify_all();
    }
}

impl State {
    fn forget(&mut self) {
        self.snapshot = None;
        self.token.clear();
        self.by_hand.clear();
        self.listener = None;
    }

    fn report(&self, event: Event) {
        if let Some(listener) = &self.listener {
            let _ = listener.send(event);
        }
    }

    fn in_front(&self, now: &Snapshot) -> WindowId {
        let Some(beneath) = now.beneath else {
            return now.active;
        };
        let shown = |id| {
            now.windows
                .iter()
                .any(|window| window.id == id && !window.minimised)
        };
        self.snapshot
            .as_ref()
            .map(|before| before.active)
            .filter(|id| *id == 0 || shown(*id))
            .unwrap_or(beneath)
    }

    fn accept(&mut self, snapshot: Snapshot) {
        let mut snapshot = snapshot.ordered();
        snapshot.active = self.in_front(&snapshot);
        let minimised = |id: &WindowId| {
            snapshot
                .windows
                .iter()
                .any(|window| window.id == *id && window.minimised)
        };
        let hiding = &self.hiding;
        self.hidden
            .retain(|id| hiding.contains(id) || minimised(id));
        let open = |id: &WindowId| snapshot.windows.iter().any(|window| window.id == *id);
        self.refused.retain(|id, _| open(id));
        self.by_hand.retain(|id, _| open(id));
        let event = change(self.snapshot.as_ref(), &snapshot);
        self.snapshot = Some(snapshot);
        if let Some(event) = event {
            self.report(event);
        }
    }

    fn moved(&mut self, id: WindowId, frame: Frame) {
        let Some(window) = self
            .snapshot
            .as_mut()
            .and_then(|snapshot| snapshot.windows.iter_mut().find(|window| window.id == id))
        else {
            return;
        };
        if window.frame != frame {
            window.frame = frame;
            self.report(Event::Moved);
        }
    }

    fn resized_by_hand(&self, id: WindowId) -> bool {
        self.by_hand
            .get(&id)
            .is_some_and(|ended| ended.is_none_or(|at| at.elapsed() < HAND_LIFE))
    }

    fn frame(&self, id: WindowId) -> Option<Frame> {
        self.snapshot
            .as_ref()?
            .windows
            .iter()
            .find(|window| window.id == id)
            .map(|window| window.frame)
    }
}

pub(super) trait KWin: Send + Sync {
    fn name(&self) -> String;
    fn owner(&self) -> Option<(String, i32)>;
    fn about(&self) -> Result<String, String>;
    fn run(&self, script: &str, source: &str) -> Result<(), String>;
    fn unload(&self, script: &str);
    fn loaded(&self, script: &str) -> bool;
}

struct Client {
    kwin: Arc<dyn KWin>,
    inbox: Arc<Inbox>,
    turn: Mutex<()>,
    started: u64,
}

pub(crate) fn connect() -> Result<Arc<dyn Compositor>, Refusal> {
    let inbox = Arc::new(Inbox::default());
    let kwin = bus::SessionBus::open(inbox.clone()).map_err(Refusal::Unreachable)?;
    let client = Client::open(Arc::new(kwin), inbox)?;
    Ok(Arc::new(client))
}

fn version(about: &str) -> Option<(u32, &str)> {
    let version = about
        .lines()
        .find_map(|line| line.trim().strip_prefix("KWin version:"))?
        .trim();
    let major = version.split('.').next()?.parse().ok()?;
    Some((major, version))
}

impl Client {
    fn open(kwin: Arc<dyn KWin>, inbox: Arc<Inbox>) -> Result<Self, Refusal> {
        let (_, pid) = kwin.owner().ok_or_else(|| {
            Refusal::Unreachable(
                "KWin is not answering. Nimble tries again every few seconds.".into(),
            )
        })?;
        let about = kwin.about().map_err(Refusal::Unreachable)?;
        match version(&about) {
            Some((major, _)) if major >= OLDEST => {}
            Some((_, version)) => {
                return Err(Refusal::Unsupported(format!(
                    "Nimble manages windows on KDE Plasma 6 or later. This is KWin {version}."
                )));
            }
            None => {
                return Err(Refusal::Unsupported(
                    "KWin did not report its version. Nimble manages windows on KDE Plasma 6 or later."
                        .into(),
                ));
            }
        }
        kwin.unload(EVENTS);
        kwin.unload(COMMAND);
        Ok(Self {
            kwin,
            inbox,
            turn: Mutex::new(()),
            started: super::connection::session_stamp(pid),
        })
    }

    fn source(&self, token: &str, steps: Option<&[Value]>) -> String {
        let nimble = json!({
            "name": self.kwin.name(),
            "path": bus::PATH,
            "interface": bus::INTERFACE,
            "token": token,
            "pid": std::process::id(),
        });
        let literal = |value: &Value| {
            value
                .to_string()
                .replace('\u{2028}', "\\u2028")
                .replace('\u{2029}', "\\u2029")
        };
        let mut source = format!("const nimble = {};\n", literal(&nimble));
        if let Some(steps) = steps {
            let steps = Value::Array(steps.to_vec());
            source.push_str(&format!("const steps = {};\n", literal(&steps)));
        }
        source.push_str(SHARED);
        source.push_str(if steps.is_some() { RUN } else { FOLLOW });
        source
    }

    fn begin(&self) -> Result<String, String> {
        let (sender, _) = self
            .kwin
            .owner()
            .ok_or("KWin is not answering. Nimble is reconnecting.")?;
        let mut state = self.inbox.lock();
        if state.closing {
            return Err("Nimble is closing.".into());
        }
        state.sender = sender;
        state.turns += 1;
        Ok(state.turns.to_string())
    }

    fn load(&self) -> Result<(), String> {
        let _turn = self.turn.lock().unwrap_or_else(|p| p.into_inner());
        {
            let state = self.inbox.lock();
            if state.snapshot.is_some() {
                return Ok(());
            }
            if let Some((at, error)) = &state.failed
                && at.elapsed() < LOAD_AGAIN
            {
                return Err(error.clone());
            }
        }
        let token = self.begin()?;
        self.inbox.lock().token.clone_from(&token);
        let loaded = self
            .kwin
            .run(EVENTS, &self.source(&token, None))
            .and_then(|()| {
                self.inbox
                    .wait_for(ANSWER, |state| state.snapshot.as_ref().map(drop))
                    .ok_or_else(|| "Nimble's KWin script did not answer.".into())
            });
        let mut state = self.inbox.lock();
        state.failed = loaded
            .as_ref()
            .err()
            .map(|error: &String| (Instant::now(), error.clone()));
        if loaded.is_err() {
            state.token.clear();
            drop(state);
            self.kwin.unload(EVENTS);
        }
        loaded
    }

    fn with<T>(&self, take: impl Fn(&Snapshot, &State) -> T) -> Result<T, String> {
        loop {
            self.inbox.want();
            {
                let state = self.inbox.lock();
                if let Some(snapshot) = &state.snapshot {
                    return Ok(take(snapshot, &state));
                }
            }
            self.load()?;
        }
    }

    fn command(&self, steps: &[Value]) -> Result<Answer, String> {
        self.with(|_, _| ())?;
        let _turn = self.turn.lock().unwrap_or_else(|p| p.into_inner());
        let token = self.begin()?;
        let answer = self
            .kwin
            .run(COMMAND, &self.source(&token, Some(steps)))
            .and_then(|()| {
                self.inbox
                    .wait_for(ANSWER, |state| {
                        state
                            .answer
                            .take_if(|(answered, _)| *answered == token)
                            .map(|(_, answer)| answer)
                    })
                    .ok_or_else(|| "KWin did not answer a command.".into())
            });
        self.kwin.unload(COMMAND);
        answer
    }

    fn one(&self, step: Value) -> Result<(), String> {
        if self.command(&[step])?.missing.is_empty() {
            Ok(())
        } else {
            Err("The window closed.".into())
        }
    }

    fn rest(&self) -> bool {
        let _turn = self.turn.lock().unwrap_or_else(|p| p.into_inner());
        {
            let mut state = self.inbox.lock();
            if state.used.is_some_and(|at| at.elapsed() < IDLE) {
                return false;
            }
            state.used = None;
            state.forget();
        }
        self.kwin.unload(EVENTS);
        true
    }

    fn await_landing(&self, asked: &BTreeMap<WindowId, Frame>) {
        let landed = self.inbox.wait_for(LANDING, |state| {
            asked
                .iter()
                .all(|(id, frame)| {
                    state.refused.get(id) == Some(frame)
                        || state.frame(*id).is_none_or(|now| now == *frame)
                })
                .then_some(())
        });
        if landed.is_none() {
            let mut state = self.inbox.lock();
            let refused: Vec<(WindowId, Frame)> = asked
                .iter()
                .filter(|(id, frame)| state.frame(**id).is_some_and(|now| now != **frame))
                .map(|(id, frame)| (*id, *frame))
                .collect();
            state.refused.extend(refused);
        }
    }
}

impl Compositor for Client {
    fn session(&self) -> Session {
        Session::Kde
    }

    fn displays(&self) -> Result<Vec<Display>, String> {
        self.with(|snapshot, _| snapshot.displays.clone())
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        self.with(|snapshot, state| {
            snapshot
                .windows
                .iter()
                .map(|window| Window {
                    hidden_by_nimble: state.hidden.contains(&window.id),
                    resized_by_hand: Some(state.resized_by_hand(window.id)),
                    ..window.clone()
                })
                .collect()
        })
    }

    fn focused(&self) -> Result<WindowId, String> {
        self.with(|snapshot, _| snapshot.active)
    }

    fn pointer(&self) -> Result<(i32, i32), String> {
        self.command(&[]).map(|answer| answer.pointer)
    }

    fn move_windows(&self, moves: &[Move]) -> Result<(), String> {
        let steps: Vec<Value> = moves
            .iter()
            .map(|change| json!({ "id": change.id, "frame": Frame::from(change.frame) }))
            .collect();
        self.command(&steps)?;
        let asked = moves
            .iter()
            .map(|change| (change.id, change.frame.into()))
            .collect();
        self.await_landing(&asked);
        Ok(())
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        self.one(json!({ "id": id, "focus": true }))
    }

    fn give_focus_back(&self) -> Result<(), String> {
        let beneath = self.with(|snapshot, _| snapshot.beneath.map(|_| snapshot.active))?;
        match beneath {
            Some(id) if id != 0 => self
                .command(&[json!({ "id": id, "handBack": true })])
                .map(drop),
            _ => Ok(()),
        }
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        self.one(json!({ "id": id, "raise": true }))
    }

    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        self.set_all_minimised(&[id], minimised)
    }

    fn set_all_minimised(&self, ids: &[WindowId], minimised: bool) -> Result<(), String> {
        if minimised {
            let mut state = self.inbox.lock();
            state.hidden.extend(ids);
            state.hiding.extend(ids);
        }
        let steps: Vec<Value> = ids
            .iter()
            .map(|id| json!({ "id": id, "minimised": minimised }))
            .collect();
        let answer = self.command(&steps);
        let mut state = self.inbox.lock();
        state.hiding.clear();
        let missing = answer.map(|answer| answer.missing);
        let shown = |id: &WindowId| {
            !minimised
                || missing
                    .as_ref()
                    .map_or(true, |missing| missing.contains(id))
        };
        for id in ids.iter().filter(|id| shown(id)) {
            state.hidden.remove(id);
        }
        if missing?.is_empty() {
            Ok(())
        } else {
            Err("The window closed.".into())
        }
    }

    fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
        self.one(json!({ "id": id, "minimised": true }))?;
        self.inbox.lock().hidden.remove(&id);
        Ok(())
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        self.one(json!({ "id": id, "close": true }))
    }

    fn place_surface(&self, title: &str, frame: Rect) -> Result<(), String> {
        self.one(json!({ "surface": title, "frame": Frame::from(frame) }))
    }

    fn session_started(&self) -> u64 {
        self.started
    }

    fn want(&self) {
        self.inbox.want();
    }

    fn follow(&self, listener: &dyn Fn(Event)) -> Result<(), String> {
        while self
            .inbox
            .wait_for(Duration::from_secs(60), |state| {
                (state.used.is_some() || state.closing).then_some(())
            })
            .is_none()
        {}
        let (send, receive) = mpsc::channel();
        self.load()?;
        self.inbox.lock().listener = Some(send);
        listener(Event::Displays);
        loop {
            match receive.recv_timeout(STILL_LOADED) {
                Ok(event) => listener(event),
                Err(RecvTimeoutError::Timeout) => {
                    if self.rest() {
                        return Ok(());
                    }
                    if !self.kwin.loaded(EVENTS) {
                        self.inbox.lock().forget();
                        return Err("KWin dropped Nimble's script.".into());
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("KWin's window list closed.".into());
                }
            }
        }
    }

    fn leave(&self) {
        self.inbox.lock().closing = true;
        self.inbox.changed.notify_all();
        let _turn = self.turn.lock().unwrap_or_else(|p| p.into_inner());
        self.kwin.unload(EVENTS);
        self.kwin.unload(COMMAND);
    }
}

#[cfg(test)]
mod tests;
