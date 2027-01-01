use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, GetPropertyReply,
    KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask, PropMode, Property, SELECTION_NOTIFY_EVENT,
    SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use super::linux::{Content, HINT, Keys, TEXT_TYPES, UNANSWERED, let_others_read, wayland_front};
use super::readers::{Asked, Reads, Watched};
use super::selection::loses_its_selection;
use super::{Front, System};
use crate::x11_client::values;
use crate::x11_keys::Mapping;

x11rb::atom_manager! {
    Atoms: AtomCookies {
        CLIPBOARD,
        TARGETS,
        TIMESTAMP,
        MULTIPLE,
        SAVE_TARGETS,
        DELETE,
        INSERT_SELECTION,
        INSERT_PROPERTY,
        INCR,
        UTF8_STRING,
        TEXT,
        ATOM_PAIR,
        NIMBLE_SNIPPET,
        _NET_ACTIVE_WINDOW,
        _NET_WM_PID,
    }
}

const LEFT_SHIFT: u32 = 0xffe1;
const RIGHT_SHIFT: u32 = 0xffe2;
const INSERT: u32 = 0xff63;
const LEFT: u32 = 0xff51;
const REPLY_LIMIT: Duration = Duration::from_millis(500);
const TAKEN_LIMIT: Duration = Duration::from_secs(1);
const SAVE_LIMIT: Duration = Duration::from_secs(2);
const HELD: [KeyButMask; 5] = [
    KeyButMask::SHIFT,
    KeyButMask::CONTROL,
    KeyButMask::MOD1,
    KeyButMask::MOD4,
    KeyButMask::MOD5,
];

struct Format {
    target: Atom,
    kind: Atom,
    width: u8,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Selection {
    atom: Atom,
    saved: Vec<Format>,
    owned: bool,
}

pub(super) struct Clipboard {
    conn: RustConnection,
    root: Window,
    window: Window,
    atoms: Atoms,
    text_targets: Vec<Atom>,
    hint: Atom,
    selections: [Selection; 2],
    snippet: Option<Vec<u8>>,
    taken_at: u32,
    app: Option<Window>,
    reads: Reads,
    asked: bool,
    keeps_selection: bool,
    offered: Instant,
    keys: Keys,
    shift: u32,
}

struct Unanswered;

struct Answer<'a> {
    kind: Atom,
    width: u8,
    bytes: Cow<'a, [u8]>,
    is_snippet: bool,
}

impl<'a> Answer<'a> {
    fn new(kind: Atom, width: u8, bytes: impl Into<Cow<'a, [u8]>>) -> Self {
        Self {
            kind,
            width,
            bytes: bytes.into(),
            is_snippet: false,
        }
    }
}

static ONLY_PASTE: Mutex<BTreeSet<Window>> = Mutex::new(BTreeSet::new());

fn only_paste() -> MutexGuard<'static, BTreeSet<Window>> {
    ONLY_PASTE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("Nimble couldn't reach the clipboard. {error}")
}

impl Clipboard {
    pub(super) fn connect(keys: Keys) -> Result<Self, String> {
        let (conn, root) = crate::x11_client::connect(None).map_err(failed)?;
        Self::over(conn, root, keys)
    }

    fn over(conn: RustConnection, root: Window, keys: Keys) -> Result<Self, String> {
        let atoms = Atoms::new(&conn).map_err(failed)?.reply().map_err(failed)?;
        let intern = |name: &str| -> Result<Atom, String> {
            Ok(conn
                .intern_atom(false, name.as_bytes())
                .map_err(failed)?
                .reply()
                .map_err(failed)?
                .atom)
        };
        let mut text_targets = vec![atoms.UTF8_STRING];
        for name in TEXT_TYPES {
            text_targets.push(intern(name)?);
        }
        let hint = intern(HINT)?;
        let window = conn.generate_id().map_err(failed)?;
        conn.create_window(
            0,
            window,
            root,
            -10,
            -10,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .map_err(failed)?
        .check()
        .map_err(failed)?;
        let selection = |atom| Selection {
            atom,
            ..Selection::default()
        };
        Ok(Self {
            selections: [
                selection(atoms.CLIPBOARD),
                selection(AtomEnum::PRIMARY.into()),
            ],
            conn,
            root,
            window,
            atoms,
            text_targets,
            hint,
            snippet: None,
            taken_at: 0,
            app: None,
            reads: Reads::default(),
            asked: false,
            keeps_selection: false,
            offered: Instant::now(),
            keys,
            shift: LEFT_SHIFT,
        })
    }

    pub(super) fn away_from_hyper(self, left_shift_is_hyper: bool) -> Self {
        Self {
            shift: if left_shift_is_hyper {
                RIGHT_SHIFT
            } else {
                LEFT_SHIFT
            },
            ..self
        }
    }

    pub(super) fn keeping_selection(self, keeps_selection: bool) -> Self {
        Self {
            keeps_selection,
            ..self
        }
    }

    fn app_keeps_selection(&self) -> bool {
        let owner = self
            .conn
            .get_selection_owner(AtomEnum::PRIMARY.into())
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map_or(x11rb::NONE, |reply| reply.owner);
        if self.keys != Keys::X11 {
            return self.keeps_selection && owner != x11rb::NONE;
        }
        self.app
            .filter(|_| self.reads.is_app(owner))
            .and_then(|app| {
                let pid = self.atoms._NET_WM_PID;
                values(&self.conn, app, pid, AtomEnum::CARDINAL).ok()?.pop()
            })
            .is_some_and(loses_its_selection)
    }

    pub(super) fn for_app(mut self, front: Front) -> Self {
        self.app = match front {
            Front::App(window) if self.keys == Keys::X11 => Window::try_from(window).ok(),
            _ => None,
        };
        let client = !self.conn.setup().resource_id_mask;
        self.reads = Reads::of(
            self.app.map(|app| (app, client)),
            self.app.is_some_and(|app| only_paste().contains(&app)),
        );
        self
    }

    fn offered_now(&mut self) {
        self.offered = Instant::now();
        self.reads.offered();
    }

    fn next_event(&mut self, until: Instant) -> Option<Event> {
        loop {
            if let Ok(Some(event)) = self.conn.poll_for_event() {
                return Some(event);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || self.conn.flush().is_err() {
                return None;
            }
            super::linux::readable(self.conn.stream(), left);
        }
    }

    fn wait_for<T>(&mut self, pick: impl Fn(&Event) -> Option<T>) -> Option<T> {
        self.wait_until(Instant::now() + REPLY_LIMIT, pick)
    }

    fn wait_until<T>(&mut self, until: Instant, pick: impl Fn(&Event) -> Option<T>) -> Option<T> {
        while let Some(event) = self.next_event(until) {
            if let Some(found) = pick(&event) {
                return Some(found);
            }
            self.handle(event);
        }
        None
    }

    fn take_property(&self) -> Option<GetPropertyReply> {
        self.conn
            .get_property(
                true,
                self.window,
                self.atoms.NIMBLE_SNIPPET,
                AtomEnum::ANY,
                0,
                u32::MAX / 4,
            )
            .ok()?
            .reply()
            .ok()
    }

    fn convert(
        &mut self,
        selection: Atom,
        target: Atom,
        limit: Duration,
    ) -> Result<Option<Format>, Unanswered> {
        let property = self.atoms.NIMBLE_SNIPPET;
        let asked = self.conn.delete_property(self.window, property).is_ok()
            && self
                .conn
                .convert_selection(self.window, selection, target, property, self.taken_at)
                .is_ok();
        if !asked {
            return Err(Unanswered);
        }
        let given = self
            .wait_until(Instant::now() + limit, |event| match event {
                Event::SelectionNotify(event)
                    if event.selection == selection && event.target == target =>
                {
                    Some(event.property)
                }
                _ => None,
            })
            .ok_or(Unanswered)?;
        if given == x11rb::NONE {
            return Ok(None);
        }
        self.receive(target).map(Some).ok_or(Unanswered)
    }

    fn receive(&mut self, target: Atom) -> Option<Format> {
        let property = self.atoms.NIMBLE_SNIPPET;
        let reply = self.take_property()?;
        if reply.type_ != self.atoms.INCR {
            return Some(Format {
                target,
                kind: reply.type_,
                width: reply.format,
                bytes: reply.value,
            });
        }
        let mut whole = Format {
            target,
            kind: x11rb::NONE,
            width: 8,
            bytes: Vec::new(),
        };
        loop {
            self.wait_for(|event| match event {
                Event::PropertyNotify(event)
                    if event.atom == property && event.state == Property::NEW_VALUE =>
                {
                    Some(())
                }
                _ => None,
            })?;
            let part = self.take_property()?;
            whole.kind = part.type_;
            whole.width = part.format;
            if part.value.is_empty() {
                return Some(whole);
            }
            whole.bytes.extend(part.value);
        }
    }

    fn save(&mut self, selection: Atom) -> Result<Vec<Format>, Unanswered> {
        let until = Instant::now() + SAVE_LIMIT;
        let Some(offered) = self.convert(selection, self.atoms.TARGETS, SAVE_LIMIT)? else {
            return Ok(Vec::new());
        };
        let skipped = [
            self.atoms.TARGETS,
            self.atoms.TIMESTAMP,
            self.atoms.MULTIPLE,
            self.atoms.SAVE_TARGETS,
            self.atoms.DELETE,
            self.atoms.INSERT_SELECTION,
            self.atoms.INSERT_PROPERTY,
        ];
        let targets: Vec<Atom> = offered
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| Atom::from_ne_bytes(*bytes))
            .filter(|target| !skipped.contains(target))
            .collect();
        let mut saved = Vec::new();
        let mut unanswered = false;
        for target in targets {
            if Instant::now() >= until {
                break;
            }
            match self.convert(selection, target, REPLY_LIMIT) {
                Ok(format) => saved.extend(format),
                Err(Unanswered) => unanswered = true,
            }
        }
        if saved.is_empty() && unanswered {
            return Err(Unanswered);
        }
        Ok(saved)
    }

    fn server_time(&mut self) -> Option<u32> {
        let property = self.atoms.NIMBLE_SNIPPET;
        self.conn
            .change_property(
                PropMode::APPEND,
                self.window,
                property,
                AtomEnum::STRING,
                8,
                0,
                &[],
            )
            .ok()?;
        self.wait_for(|event| match event {
            Event::PropertyNotify(event) if event.atom == property => Some(event.time),
            _ => None,
        })
    }

    fn give(&self, request: &SelectionRequestEvent, answer: &Answer) -> bool {
        let property = property_of(request);
        let width = answer.width.max(8);
        let unit = usize::from(width / 8);
        let most = (self.conn.maximum_request_bytes().saturating_sub(256) / 4 * 4).max(1024);
        let mut mode = PropMode::REPLACE;
        let mut rest = &answer.bytes[..];
        loop {
            let (part, after) = rest.split_at(rest.len().min(most));
            let put = self.conn.change_property(
                mode,
                request.requestor,
                property,
                answer.kind,
                width,
                (part.len() / unit) as u32,
                part,
            );
            if after.is_empty() {
                self.tell(request, property);
                return put.is_ok_and(|cookie| cookie.check().is_ok());
            }
            if !put.is_ok_and(|cookie| cookie.check().is_ok()) {
                self.tell(request, x11rb::NONE);
                return false;
            }
            mode = PropMode::APPEND;
            rest = after;
        }
    }

    fn tell(&self, request: &SelectionRequestEvent, property: Atom) {
        let _ = self.conn.send_event(
            false,
            request.requestor,
            EventMask::NO_EVENT,
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: request.time,
                requestor: request.requestor,
                selection: request.selection,
                target: request.target,
                property,
            },
        );
        let _ = self.conn.flush();
    }

    fn owned(&self, atom: Atom) -> Option<&Selection> {
        self.selections
            .iter()
            .find(|selection| selection.atom == atom && selection.owned)
    }

    fn answer(&self, request: &SelectionRequestEvent) -> Option<Answer<'_>> {
        let selection = self.owned(request.selection)?;
        if request.target == self.atoms.TIMESTAMP {
            let time = self.taken_at.to_ne_bytes().to_vec();
            return Some(Answer::new(AtomEnum::INTEGER.into(), 32, time));
        }
        if request.target == self.atoms.TARGETS {
            let mut targets = vec![self.atoms.TARGETS, self.atoms.TIMESTAMP];
            if self.snippet.is_some() {
                targets.extend(&self.text_targets);
                targets.push(self.hint);
            } else {
                targets.extend(selection.saved.iter().map(|saved| saved.target));
            }
            let bytes: Vec<u8> = targets
                .into_iter()
                .flat_map(|target| target.to_ne_bytes())
                .collect();
            return Some(Answer::new(AtomEnum::ATOM.into(), 32, bytes));
        }
        let Some(snippet) = &self.snippet else {
            let saved = selection
                .saved
                .iter()
                .find(|saved| saved.target == request.target)?;
            return Some(Answer::new(saved.kind, saved.width, &saved.bytes));
        };
        if request.target == self.hint {
            return Some(Answer::new(self.hint, 8, &b"secret"[..]));
        }
        if !self.text_targets.contains(&request.target) {
            return None;
        }
        let latin = AtomEnum::STRING.into();
        let text = if request.target == latin {
            let bytes = String::from_utf8_lossy(snippet)
                .chars()
                .map(|character| u8::try_from(u32::from(character)).ok())
                .collect::<Option<Vec<u8>>>()?;
            Answer::new(latin, 8, bytes)
        } else if request.target == self.atoms.TEXT {
            Answer::new(self.atoms.UTF8_STRING, 8, snippet)
        } else {
            Answer::new(request.target, 8, snippet)
        };
        Some(Answer {
            is_snippet: true,
            ..text
        })
    }

    fn note(&mut self, request: &SelectionRequestEvent) {
        if self.owned(request.selection).is_none() {
            return;
        }
        if request.target == self.atoms.TARGETS {
            self.asked |= request.selection == self.atoms.CLIPBOARD;
        } else if request.target != self.atoms.TIMESTAMP {
            self.reads.asked(request.requestor);
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::SelectionRequest(request) => {
                self.note(&request);
                let got_the_text = match self.answer(&request) {
                    Some(answer) => self.give(&request, &answer) && answer.is_snippet,
                    None => {
                        self.tell(&request, x11rb::NONE);
                        false
                    }
                };
                if got_the_text {
                    self.reads.got_the_text(request.requestor);
                }
            }
            Event::SelectionClear(cleared) => {
                for selection in &mut self.selections {
                    if selection.atom == cleared.selection {
                        selection.owned = false;
                    }
                }
            }
            _ => {}
        }
    }

    fn press(&self, keycode: u8, down: bool) -> Result<(), String> {
        let kind = if down {
            KEY_PRESS_EVENT
        } else {
            KEY_RELEASE_EVENT
        };
        self.conn
            .xtest_fake_input(kind, keycode, x11rb::CURRENT_TIME, self.root, 0, 0, 0)
            .map_err(failed)?
            .check()
            .map_err(failed)
    }

    fn keycodes<const N: usize>(&self, symbols: [u32; N]) -> Result<[u8; N], String> {
        let setup = self.conn.setup();
        let reply = self
            .conn
            .get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)
            .map_err(failed)?
            .reply()
            .map_err(failed)?;
        let mapping = Mapping {
            first_keycode: setup.min_keycode,
            keysyms: &reply.keysyms,
            columns: usize::from(reply.keysyms_per_keycode),
        };
        let mut found = [0; N];
        for (key, symbol) in found.iter_mut().zip(symbols) {
            *key = mapping
                .keycode(symbol)
                .ok_or("The keyboard has no key to paste with.")?;
        }
        Ok(found)
    }
}

fn property_of(request: &SelectionRequestEvent) -> Atom {
    if request.property == x11rb::NONE {
        request.target
    } else {
        request.property
    }
}

impl Watched for Clipboard {
    fn asked(&self) -> Asked {
        Asked {
            since_offer: self.offered.elapsed(),
            times: self.reads.times,
        }
    }
}

impl Content for Clipboard {
    fn serving(&self) -> bool {
        self.selections.iter().any(|selection| selection.owned)
    }

    fn learn(&mut self) {
        let Some(app) = self.app else {
            return;
        };
        if self.reads.only_pastes() && self.serving() {
            only_paste().insert(app);
        } else {
            only_paste().remove(&app);
        }
    }
}

impl System for Clipboard {
    fn front(&mut self) -> Front {
        if self.keys != Keys::X11 {
            return wayland_front();
        }
        let one = |window, property, kind| {
            values(&self.conn, window, property, kind)
                .ok()?
                .first()
                .copied()
        };
        let active = one(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)
            .filter(|window| *window != x11rb::NONE);
        let Some(window) = active else {
            return Front::Unknown;
        };
        let process = one(window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL);
        if process == Some(std::process::id()) {
            Front::Nimble
        } else {
            Front::App(window.into())
        }
    }

    fn clipboard_text(&mut self) -> Result<String, String> {
        self.taken_at = self.server_time().unwrap_or(x11rb::CURRENT_TIME);
        let clipboard = self.atoms.CLIPBOARD;
        let latin = AtomEnum::STRING.into();
        for target in [self.atoms.UTF8_STRING, latin] {
            let given = self
                .convert(clipboard, target, SAVE_LIMIT)
                .map_err(|Unanswered| UNANSWERED.to_owned())?;
            if let Some(given) = given {
                return Ok(if given.kind == latin {
                    given.bytes.into_iter().map(char::from).collect()
                } else {
                    String::from_utf8_lossy(&given.bytes).into_owned()
                });
            }
        }
        Ok(String::new())
    }

    fn offer(&mut self, text: &str) -> Result<(), String> {
        self.taken_at = self.server_time().unwrap_or(x11rb::CURRENT_TIME);
        let [clipboard, primary] = [0, 1].map(|index| self.selections[index].atom);
        let taken = if self.app_keeps_selection() { 1 } else { 2 };
        self.selections[0].saved = self
            .save(clipboard)
            .map_err(|Unanswered| UNANSWERED.to_owned())?;
        if taken == 2 {
            self.selections[1].saved = self.save(primary).unwrap_or_default();
        }
        self.taken_at = self.server_time().unwrap_or(x11rb::CURRENT_TIME);
        self.snippet = Some(text.as_bytes().to_vec());
        self.asked = false;
        self.offered_now();
        for selection in &mut self.selections[..taken] {
            self.conn
                .set_selection_owner(self.window, selection.atom, self.taken_at)
                .map_err(failed)?;
            selection.owned = self
                .conn
                .get_selection_owner(selection.atom)
                .map_err(failed)?
                .reply()
                .map_err(failed)?
                .owner
                == self.window;
        }
        if self.selections[0].owned {
            Ok(())
        } else {
            Err("Another app is keeping the clipboard. Try again.".into())
        }
    }

    fn pump(&mut self, time: Duration) {
        let until = Instant::now() + time;
        while let Some(event) = self.next_event(until) {
            self.handle(event);
        }
        std::thread::sleep(until.saturating_duration_since(Instant::now()));
    }

    fn modifiers_down(&mut self) -> bool {
        if self.keys != Keys::X11 {
            return false;
        }
        self.conn
            .query_pointer(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|pointer| HELD.iter().any(|held| pointer.mask.contains(*held)))
    }

    fn prepare(&mut self) -> Result<(), String> {
        if self.keys == Keys::X11 {
            if !self.reads.known() {
                let_others_read(self);
            }
            return Ok(());
        }
        let until = Instant::now() + TAKEN_LIMIT;
        while !self.asked {
            let Some(event) = self.next_event(until) else {
                return Err("The desktop didn't take the snippet.".into());
            };
            self.handle(event);
        }
        self.keys.get_ready(self)?;
        let_others_read(self);
        Ok(())
    }

    fn send_paste(&mut self) -> Result<(), String> {
        if self.keys != Keys::X11 {
            return self.keys.paste(self);
        }
        let [shift, insert] = self.keycodes([self.shift, INSERT])?;
        self.reads.keys_pressed();
        self.press(shift, true)?;
        let pressed = self
            .press(insert, true)
            .and_then(|()| self.press(insert, false));
        self.press(shift, false)?;
        pressed
    }

    fn reads(&self) -> usize {
        self.reads.pasted
    }

    fn send_left(&mut self, count: usize) -> Result<(), String> {
        if self.keys != Keys::X11 {
            return self.keys.left(self, count);
        }
        let [left] = self.keycodes([LEFT])?;
        for _ in 0..count {
            self.press(left, true)?;
            self.press(left, false)?;
        }
        Ok(())
    }

    fn owns(&mut self) -> bool {
        self.selections.iter().any(|selection| selection.owned)
    }

    fn restore(&mut self) {
        self.snippet = None;
        self.offered_now();
        for selection in &mut self.selections {
            if selection.owned && selection.saved.is_empty() {
                let _ = self
                    .conn
                    .set_selection_owner(x11rb::NONE, selection.atom, self.taken_at);
                selection.owned = false;
            }
        }
        if let Some(now) = self.server_time() {
            for index in 0..self.selections.len() {
                let selection = &self.selections[index];
                if selection.owned {
                    let _ = self
                        .conn
                        .set_selection_owner(self.window, selection.atom, now);
                }
            }
            self.taken_at = now;
        }
        let _ = self.conn.flush();
    }

    fn keep(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use x11rb::rust_connection::DefaultStream;

    use super::*;

    struct SlowServer {
        answers: Arc<AtomicBool>,
    }

    impl SlowServer {
        fn connect() -> Option<(Self, RustConnection, Window)> {
            let (_, screen) = x11rb::connect(None).ok()?;
            let number: String = std::env::var("DISPLAY")
                .ok()?
                .strip_prefix(':')?
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let server = UnixStream::connect(format!("/tmp/.X11-unix/X{number}")).ok()?;
            let (ours, theirs) = UnixStream::pair().unwrap();
            let answers = Arc::new(AtomicBool::new(true));
            let always = Arc::new(AtomicBool::new(true));
            for (from, to, open) in [
                (&theirs, &server, always),
                (&server, &theirs, answers.clone()),
            ] {
                let (mut from, mut to) = (from.try_clone().unwrap(), to.try_clone().unwrap());
                std::thread::spawn(move || {
                    let mut bytes = vec![0; 64 * 1024];
                    while let Ok(read @ 1..) = from.read(&mut bytes) {
                        while !open.load(Ordering::SeqCst) {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        if to.write_all(&bytes[..read]).is_err() {
                            return;
                        }
                    }
                });
            }
            let (stream, _) = DefaultStream::from_unix_stream(ours).unwrap();
            let conn = RustConnection::connect_to_stream(stream, screen).ok()?;
            let root = conn.setup().roots[screen].root;
            Some((Self { answers }, conn, root))
        }
    }

    #[test]
    fn an_app_is_told_the_text_is_ready_without_waiting_for_the_x_server() {
        let Some((server, conn, root)) = SlowServer::connect() else {
            return;
        };
        let mut clipboard = Clipboard::over(conn, root, Keys::X11).unwrap();
        clipboard.snippet = Some(b"the snippet".to_vec());
        clipboard.selections[0].owned = true;

        let (app, _) = crate::x11_client::connect(None).unwrap();
        let window = app.generate_id().unwrap();
        app.create_window(
            0,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new(),
        )
        .unwrap()
        .check()
        .unwrap();
        let request = SelectionRequestEvent {
            response_type: 30,
            sequence: 0,
            time: 7,
            owner: clipboard.window,
            requestor: window,
            selection: clipboard.atoms.CLIPBOARD,
            target: clipboard.atoms.UTF8_STRING,
            property: clipboard.atoms.NIMBLE_SNIPPET,
        };

        server.answers.store(false, Ordering::SeqCst);
        let answering = std::thread::spawn(move || {
            clipboard.handle(Event::SelectionRequest(request));
            clipboard.reads.pasted
        });
        let until = Instant::now() + Duration::from_secs(2);
        let mut told = None;
        while told.is_none() && Instant::now() < until {
            told = app.poll_for_event().unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
        server.answers.store(true, Ordering::SeqCst);
        assert_eq!(answering.join().unwrap(), 1, "the paste is counted");
        let Some(Event::SelectionNotify(told)) = told else {
            panic!("The app waits for the X server to answer Nimble.");
        };
        assert_eq!(told.property, request.property);
        let text = app
            .get_property(false, window, told.property, AtomEnum::ANY, 0, 100)
            .unwrap()
            .reply()
            .unwrap();
        assert_eq!(text.value, b"the snippet");
    }

    #[test]
    fn text_given_to_a_window_that_is_gone_is_not_counted_as_pasted() {
        let Some((_, conn, root)) = SlowServer::connect() else {
            return;
        };
        let mut clipboard = Clipboard::over(conn, root, Keys::X11).unwrap();
        clipboard.snippet = Some(b"the snippet".to_vec());
        clipboard.selections[0].owned = true;
        let gone = clipboard.conn.generate_id().unwrap();
        let request = SelectionRequestEvent {
            response_type: 30,
            sequence: 0,
            time: 7,
            owner: clipboard.window,
            requestor: gone,
            selection: clipboard.atoms.CLIPBOARD,
            target: clipboard.atoms.UTF8_STRING,
            property: clipboard.atoms.NIMBLE_SNIPPET,
        };
        clipboard.handle(Event::SelectionRequest(request));
        assert_eq!(clipboard.reads.pasted, 0);
    }
}
