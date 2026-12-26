use std::{
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::{
        OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
use x11rb::{
    connection::Connection,
    errors::{ConnectionError, ReplyError},
    protocol::{
        ErrorKind, Event,
        xkb::EventType,
        xproto::{ConnectionExt as _, GetKeyboardMappingReply, GrabMode, ModMask, Window},
    },
    rust_connection::RustConnection,
};

use crate::x11_keys::Mapping;

#[cfg(test)]
mod fake_server;

type OnKey = Box<dyn Fn(bool) + Send>;

const NUM_LOCK: u16 = 1 << 4;
const CAPS_LOCK: u16 = 1 << 1;
const LOCKS: [u16; 4] = [0, NUM_LOCK, CAPS_LOCK, NUM_LOCK | CAPS_LOCK];
const STOPPED: &str = "Nimble lost its connection to the X11 display.";

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    InNimble(Shortcut),
    Taken(Shortcut),
    Failed(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InNimble(key) | Self::Taken(key) => {
                write!(out, "HotKey already registered: {key:?}")
            }
            Self::Failed(why) => out.write_str(why),
        }
    }
}

enum Request {
    Register(Shortcut, OnKey, Sender<Result<(), Refusal>>),
    Unregister(Shortcut, Sender<()>),
}

pub struct Shortcuts {
    requests: Sender<Request>,
    waker: UnixStream,
}

pub fn shortcuts() -> &'static Shortcuts {
    static SHORTCUTS: OnceLock<Shortcuts> = OnceLock::new();
    SHORTCUTS.get_or_init(|| {
        Shortcuts::start(|| {
            let (connection, root) = crate::x11_client::connect(None)?;
            if crate::leader::input::enable_detectable_repeat(&connection)
                .map_err(|error| error.to_string())?
            {
                crate::leader::input::watch_keymap(
                    &connection,
                    EventType::MAP_NOTIFY | EventType::NEW_KEYBOARD_NOTIFY,
                )
                .map_err(|error| error.to_string())?;
            }
            Ok((connection, root))
        })
    })
}

impl Shortcuts {
    pub fn start(
        connect: impl FnOnce() -> Result<(RustConnection, Window), String> + Send + 'static,
    ) -> Self {
        let (requests, incoming) = channel();
        let (waker, woken) = UnixStream::pair().expect("a pair of sockets");
        waker
            .set_nonblocking(true)
            .expect("a socket that never blocks");
        woken
            .set_nonblocking(true)
            .expect("a socket that never blocks");
        std::thread::Builder::new()
            .name("nimble-shortcuts".into())
            .spawn(move || {
                let listener = connect().map(|(connection, root)| Listener {
                    connection,
                    root,
                    grabs: Vec::new(),
                });
                match listener {
                    Ok(mut listener) => {
                        let _ = listener.run(&incoming, &woken);
                    }
                    Err(error) => refuse_all(&incoming, &error),
                }
            })
            .expect("a thread for shortcuts");
        Self { requests, waker }
    }

    pub fn register(
        &self,
        key: Shortcut,
        on_key: impl Fn(bool) + Send + 'static,
    ) -> Result<(), Refusal> {
        self.ask(|reply| Request::Register(key, Box::new(on_key), reply))
            .unwrap_or_else(|| Err(Refusal::Failed(STOPPED.into())))
    }

    pub fn unregister(&self, key: Shortcut) -> Result<(), String> {
        self.ask(|reply| Request::Unregister(key, reply))
            .ok_or_else(|| STOPPED.into())
    }

    fn ask<T>(&self, request: impl FnOnce(Sender<T>) -> Request) -> Option<T> {
        let (reply, answer) = channel();
        self.requests.send(request(reply)).ok()?;
        let _ = (&self.waker).write(&[1]);
        answer.recv().ok()
    }
}

fn refuse_all(requests: &Receiver<Request>, error: &str) {
    for request in requests {
        match request {
            Request::Register(_, _, reply) => {
                let _ = reply.send(Err(Refusal::Failed(error.to_owned())));
            }
            Request::Unregister(_, reply) => {
                let _ = reply.send(());
            }
        }
    }
}

struct Grab {
    key: Shortcut,
    keycode: Option<u8>,
    mods: u16,
    pressed: bool,
    on_key: OnKey,
}

struct Listener {
    connection: RustConnection,
    root: Window,
    grabs: Vec<Grab>,
}

impl Listener {
    fn run(
        &mut self,
        requests: &Receiver<Request>,
        woken: &UnixStream,
    ) -> Result<(), ConnectionError> {
        loop {
            while let Some(event) = self.connection.poll_for_event()? {
                self.handle(&event);
            }
            if let Ok(request) = requests.try_recv() {
                self.answer(request);
                continue;
            }
            let sources = [self.connection.stream().as_raw_fd(), woken.as_raw_fd()];
            crate::leader::input::wait_readable(sources, Duration::MAX);
            let mut woken = woken;
            if woken.read(&mut [0; 64]).is_ok_and(|read| read == 0) {
                return Ok(());
            }
        }
    }

    fn handle(&mut self, event: &Event) {
        match event {
            Event::KeyPress(event) => {
                let mods = u16::from(event.state) & x11_mods(Modifiers::all());
                for grab in &mut self.grabs {
                    if grab.keycode == Some(event.detail) && grab.mods == mods && !grab.pressed {
                        grab.pressed = true;
                        (grab.on_key)(true);
                    }
                }
            }
            Event::KeyRelease(event) => {
                for grab in &mut self.grabs {
                    if grab.keycode == Some(event.detail) && grab.pressed {
                        grab.pressed = false;
                        (grab.on_key)(false);
                    }
                }
            }
            Event::MappingNotify(_) | Event::XkbMapNotify(_) | Event::XkbNewKeyboardNotify(_) => {
                self.follow_keymap()
            }
            _ => {}
        }
    }

    fn follow_keymap(&mut self) {
        let Ok(symbols) = self.symbols() else {
            return;
        };
        let mut moved = Vec::new();
        for (index, grab) in self.grabs.iter().enumerate() {
            let keycode = keysym(grab.key.key).and_then(|symbol| symbols.mapping().keycode(symbol));
            if grab.keycode != keycode {
                if let Some(old) = grab.keycode {
                    self.ungrab(old, grab.mods);
                }
                moved.push((index, keycode));
            }
        }
        for (index, keycode) in moved {
            let mods = self.grabs[index].mods;
            let taken = keycode.filter(|&keycode| {
                let taken = self.grab(keycode, mods).is_ok();
                if !taken {
                    self.ungrab(keycode, mods);
                }
                taken
            });
            let grab = &mut self.grabs[index];
            grab.keycode = taken;
            if std::mem::take(&mut grab.pressed) {
                (grab.on_key)(false);
            }
        }
    }

    fn answer(&mut self, request: Request) {
        match request {
            Request::Register(key, on_key, reply) => {
                let _ = reply.send(self.register(key, on_key));
            }
            Request::Unregister(key, reply) => {
                self.unregister(key);
                let _ = reply.send(());
            }
        }
    }

    fn register(&mut self, key: Shortcut, on_key: OnKey) -> Result<(), Refusal> {
        let failed = |why: String| Refusal::Failed(format!("Unable to register hotkey: {why}"));
        let symbol = keysym(key.key)
            .ok_or_else(|| failed(format!("Unknown scancode for key: {}", key.key)))?;
        let keycode = self
            .symbols()
            .map_err(|error| failed(error.to_string()))?
            .mapping()
            .keycode(symbol)
            .ok_or_else(|| failed(format!("Unable to find keycode for key: {}", key.key)))?;
        let mods = x11_mods(key.mods);
        if self
            .grabs
            .iter()
            .any(|grab| grab.keycode == Some(keycode) && grab.mods == mods)
        {
            return Err(Refusal::InNimble(key));
        }
        if let Err(error) = self.grab(keycode, mods) {
            self.ungrab(keycode, mods);
            return Err(match error {
                ReplyError::X11Error(error) if error.error_kind == ErrorKind::Access => {
                    Refusal::Taken(key)
                }
                error => failed(error.to_string()),
            });
        }
        self.grabs.push(Grab {
            key,
            keycode: Some(keycode),
            mods,
            pressed: false,
            on_key,
        });
        Ok(())
    }

    fn unregister(&mut self, key: Shortcut) {
        if let Some(index) = self.grabs.iter().position(|grab| grab.key == key) {
            let grab = self.grabs.swap_remove(index);
            if let Some(keycode) = grab.keycode {
                self.ungrab(keycode, grab.mods);
            }
        }
    }

    fn grab(&self, keycode: u8, mods: u16) -> Result<(), ReplyError> {
        let mut sent = Vec::with_capacity(LOCKS.len());
        for locks in LOCKS {
            sent.push(self.connection.grab_key(
                false,
                self.root,
                ModMask::from(mods | locks),
                keycode,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )?);
        }
        sent.into_iter().try_for_each(|grab| grab.check())
    }

    fn ungrab(&self, keycode: u8, mods: u16) {
        let sent = LOCKS.map(|locks| {
            self.connection
                .ungrab_key(keycode, self.root, ModMask::from(mods | locks))
        });
        for ungrab in sent.into_iter().flatten() {
            let _ = ungrab.check();
        }
    }

    fn symbols(&self) -> Result<Symbols, ReplyError> {
        let setup = self.connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        Ok(Symbols {
            first,
            reply: self
                .connection
                .get_keyboard_mapping(first, last - first + 1)?
                .reply()?,
        })
    }
}

struct Symbols {
    first: u8,
    reply: GetKeyboardMappingReply,
}

impl Symbols {
    fn mapping(&self) -> Mapping<'_> {
        Mapping {
            first_keycode: self.first,
            keysyms: &self.reply.keysyms,
            columns: usize::from(self.reply.keysyms_per_keycode),
        }
    }
}

fn x11_mods(modifiers: Modifiers) -> u16 {
    [
        (Modifiers::SHIFT, ModMask::SHIFT),
        (Modifiers::CONTROL, ModMask::CONTROL),
        (Modifiers::ALT, ModMask::M1),
        (Modifiers::SUPER | Modifiers::META, ModMask::M4),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers.intersects(*modifier))
    .fold(0, |mods, (_, mask)| mods | u16::from(mask))
}

pub(crate) fn keysym(code: Code) -> Option<u32> {
    let name = code.to_string();
    let numbered = |prefix: &str, first: u32, numbers: std::ops::RangeInclusive<u32>| {
        let number = name.strip_prefix(prefix)?.parse().ok()?;
        numbers
            .contains(&number)
            .then(|| first + number - numbers.start())
    };
    if let Some(&[letter @ b'A'..=b'Z']) = name.strip_prefix("Key").map(str::as_bytes) {
        return Some(letter.into());
    }
    numbered("Digit", 0x30, 0..=9)
        .or_else(|| numbered("Numpad", 0xffb0, 0..=9))
        .or_else(|| numbered("F", 0xffbe, 1..=24))
        .or_else(|| {
            Some(match code {
                Code::Backslash => 0x5c,
                Code::BracketLeft => 0x5b,
                Code::BracketRight => 0x5d,
                Code::Backquote => 0x60,
                Code::Comma => 0x2c,
                Code::Equal => 0x3d,
                Code::Minus => 0x2d,
                Code::Period => 0x2e,
                Code::Quote => 0x27,
                Code::Semicolon => 0x3b,
                Code::Slash => 0x2f,
                Code::Space => 0x20,
                Code::Backspace => 0xff08,
                Code::Tab => 0xff09,
                Code::Enter => 0xff0d,
                Code::Pause => 0xff13,
                Code::ScrollLock => 0xff14,
                Code::Escape => 0xff1b,
                Code::Home => 0xff50,
                Code::ArrowLeft => 0xff51,
                Code::ArrowUp => 0xff52,
                Code::ArrowRight => 0xff53,
                Code::ArrowDown => 0xff54,
                Code::PageUp => 0xff55,
                Code::PageDown => 0xff56,
                Code::End => 0xff57,
                Code::PrintScreen => 0xff61,
                Code::Insert => 0xff63,
                Code::NumpadMultiply => 0xffaa,
                Code::NumpadAdd => 0xffab,
                Code::NumpadSubtract => 0xffad,
                Code::NumpadDecimal => 0xffae,
                Code::NumpadDivide => 0xffaf,
                Code::NumLock => 0xff7f,
                Code::CapsLock => 0xffe5,
                Code::Delete => 0xffff,
                Code::AudioVolumeDown => 0x1008_ff11,
                Code::AudioVolumeMute => 0x1008_ff12,
                Code::AudioVolumeUp => 0x1008_ff13,
                Code::MediaPlay => 0x1008_ff14,
                Code::MediaStop => 0x1008_ff15,
                Code::MediaTrackPrevious => 0x1008_ff16,
                Code::MediaTrackNext => 0x1008_ff17,
                Code::MediaPause => 0x1008_ff31,
                _ => return None,
            })
        })
}

#[cfg(test)]
mod tests {
    use super::{
        fake_server::{FakeServer, ROOT},
        *,
    };
    use std::sync::mpsc::RecvTimeoutError;

    const SYMBOLS: &[u32] = &[0x41, 0x48, 0x4c, 0xffbe];
    const CONTROL_ALT: u16 = 0b1100;
    const LONG: Duration = Duration::from_secs(10);

    fn start(taken: Vec<(u8, u16)>) -> (FakeServer, Shortcuts) {
        let (server, connection) = FakeServer::start(SYMBOLS, taken);
        (server, Shortcuts::start(move || Ok((connection, ROOT))))
    }

    fn key(text: &str) -> Shortcut {
        crate::leader::shortcut::parse(text).unwrap()
    }

    fn listen(shortcuts: &Shortcuts, text: &'static str) -> Receiver<(&'static str, bool)> {
        let (seen, events) = channel();
        shortcuts
            .register(key(text), move |pressed| {
                seen.send((text, pressed)).unwrap()
            })
            .unwrap();
        events
    }

    fn with_locks(keycode: u8, mods: u16) -> Vec<(u8, u16)> {
        let mut all = LOCKS.map(|locks| (keycode, mods | locks)).to_vec();
        all.sort_unstable();
        all
    }

    #[test]
    fn a_held_shortcut_reports_one_press_and_one_release() {
        let (server, shortcuts) = start(Vec::new());
        let events = listen(&shortcuts, "Control+Alt+H");
        let h = server.keycode(0x48);
        for down in [true, true, true, false] {
            server.key(h, CONTROL_ALT, down);
        }
        server.key(h, CONTROL_ALT, true);
        let seen: Vec<_> = (0..3)
            .map(|_| events.recv_timeout(LONG).unwrap().1)
            .collect();
        assert_eq!(seen, [true, false, true]);
    }

    #[test]
    fn a_release_counts_after_the_modifiers_are_let_go() {
        let (server, shortcuts) = start(Vec::new());
        let events = listen(&shortcuts, "Control+Alt+H");
        let h = server.keycode(0x48);
        server.key(h, CONTROL_ALT, true);
        server.key(h, 0, false);
        assert!(events.recv_timeout(LONG).unwrap().1);
        assert!(!events.recv_timeout(LONG).unwrap().1);
    }

    #[test]
    fn a_shortcut_works_with_caps_lock_and_num_lock_on() {
        let (server, shortcuts) = start(Vec::new());
        let events = listen(&shortcuts, "Control+Alt+L");
        let l = server.keycode(0x4c);
        assert_eq!(server.grabbed(), with_locks(l, CONTROL_ALT));
        for locks in LOCKS {
            server.key(l, CONTROL_ALT | locks, true);
            assert!(events.recv_timeout(LONG).unwrap().1);
            server.key(l, CONTROL_ALT | locks, false);
            assert!(!events.recv_timeout(LONG).unwrap().1);
        }
    }

    #[test]
    fn each_shortcut_on_a_key_answers_only_its_own_modifiers() {
        let (server, shortcuts) = start(Vec::new());
        let plain = listen(&shortcuts, "Control+Alt+A");
        let shifted = listen(&shortcuts, "Control+Alt+Shift+A");
        let a = server.keycode(0x41);
        server.key(a, CONTROL_ALT | 1, true);
        server.key(a, CONTROL_ALT | 1, false);
        assert_eq!(
            shifted.recv_timeout(LONG).unwrap(),
            ("Control+Alt+Shift+A", true)
        );
        assert!(!shifted.recv_timeout(LONG).unwrap().1);
        assert_eq!(plain.try_recv().ok(), None);
    }

    #[test]
    fn a_shortcut_another_app_holds_is_refused_and_leaves_nothing_grabbed() {
        let l = 10;
        let (server, shortcuts) = start(vec![(l, CONTROL_ALT | CAPS_LOCK)]);
        assert_eq!(server.keycode(0x4c), l);
        let refused = shortcuts
            .register(key("Control+Alt+L"), |_| {})
            .unwrap_err();
        assert_eq!(refused, Refusal::Taken(key("Control+Alt+L")));
        assert!(refused.to_string().starts_with("HotKey already registered"));
        listen(&shortcuts, "F1");
        assert_eq!(server.grabbed(), with_locks(server.keycode(0xffbe), 0));
    }

    #[test]
    fn a_shortcut_follows_its_letter_to_another_key_when_the_layout_changes() {
        let (server, shortcuts) = start(Vec::new());
        let events = listen(&shortcuts, "Control+Alt+H");
        let steady = listen(&shortcuts, "F1");
        let old = server.keycode(0x48);
        server.remap(&[0x48, 0x41, 0x4c, 0xffbe]);
        let new = server.keycode(0x48);
        assert_ne!(old, new);
        listen(&shortcuts, "Control+Alt+L");
        server.key(old, CONTROL_ALT, true);
        server.key(new, CONTROL_ALT, true);
        server.key(new, CONTROL_ALT, false);
        assert!(events.recv_timeout(LONG).unwrap().1);
        assert!(!events.recv_timeout(LONG).unwrap().1);
        assert!(server.grabbed().contains(&(new, CONTROL_ALT)));
        assert!(!server.grabbed().contains(&(old, CONTROL_ALT)));
        server.key(server.keycode(0xffbe), 0, true);
        assert!(steady.recv_timeout(LONG).unwrap().1);

        server.remap(&[0x41, 0x4c, 0xffbe, 0x27]);
        server.remap(SYMBOLS);
        shortcuts.unregister(key("Control+Alt+L")).unwrap();
        server.key(old, CONTROL_ALT, true);
        assert!(events.recv_timeout(LONG).unwrap().1);
    }

    #[test]
    fn a_shortcut_nimble_already_holds_is_refused_and_still_works() {
        let (server, shortcuts) = start(Vec::new());
        let events = listen(&shortcuts, "F1");
        assert_eq!(
            shortcuts.register(key("F1"), |_| {}),
            Err(Refusal::InNimble(key("F1")))
        );
        server.key(server.keycode(0xffbe), 0, true);
        assert!(events.recv_timeout(LONG).unwrap().1);
    }

    #[test]
    fn a_shortcut_the_keyboard_lacks_is_refused() {
        let (_server, shortcuts) = start(Vec::new());
        for text in ["Control+Alt+Z", "Control+Alt+NumpadEnter"] {
            let refused = shortcuts.register(key(text), |_| {}).unwrap_err();
            assert!(matches!(refused, Refusal::Failed(_)), "{refused}");
        }
    }

    #[test]
    fn a_shortcut_on_the_apostrophe_key_works() {
        let (server, connection) = FakeServer::start(&[0x27], Vec::new());
        let shortcuts = Shortcuts::start(move || Ok((connection, ROOT)));
        let events = listen(&shortcuts, "Control+Alt+Quote");
        server.key(server.keycode(0x27), CONTROL_ALT, true);
        assert!(events.recv_timeout(LONG).unwrap().1);
    }

    #[test]
    fn a_shortcut_on_num_lock_takes_the_num_lock_key() {
        let (server, connection) = FakeServer::start(&[0xff7f], Vec::new());
        let shortcuts = Shortcuts::start(move || Ok((connection, ROOT)));
        let events = listen(&shortcuts, "Control+Alt+NumLock");
        server.key(server.keycode(0xff7f), CONTROL_ALT, true);
        assert!(events.recv_timeout(LONG).unwrap().1);
    }

    #[test]
    fn an_unregistered_shortcut_is_let_go_and_can_be_registered_again() {
        let (server, shortcuts) = start(Vec::new());
        let events = listen(&shortcuts, "F1");
        shortcuts.unregister(key("F1")).unwrap();
        assert_eq!(
            events.recv_timeout(LONG),
            Err(RecvTimeoutError::Disconnected)
        );
        let again = listen(&shortcuts, "F1");
        let f1 = server.keycode(0xffbe);
        assert_eq!(server.grabbed(), with_locks(f1, 0));
        server.key(f1, 0, true);
        assert!(again.recv_timeout(LONG).unwrap().1);
    }

    #[test]
    fn another_client_can_take_a_shortcut_as_soon_as_it_is_unregistered() {
        let (server, shortcuts) = start(Vec::new());
        listen(&shortcuts, "F1");
        shortcuts.unregister(key("F1")).unwrap();
        assert_eq!(server.grabbed(), []);
    }

    #[test]
    fn a_display_that_cannot_be_reached_refuses_shortcuts() {
        let shortcuts = Shortcuts::start(|| Err("No display.".into()));
        for _ in 0..2 {
            assert_eq!(
                shortcuts.register(key("F1"), |_| {}),
                Err(Refusal::Failed("No display.".into()))
            );
        }
        shortcuts.unregister(key("F1")).unwrap();
    }
}
