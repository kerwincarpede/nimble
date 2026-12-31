//! Tap, Hold and Hyper on Wayland through the opt-in keyboard helper.
//!
//! The helper grabs the keyboards and tells Nimble only which leader was used.
//! Nimble sends it the keys to match, says when a menu has opened so held keys
//! can be replayed into it, and pings it so a hung Nimble loses the keyboard.

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tauri_plugin_global_shortcut::Code;

use super::super::hyper::{HyperKey, QuickPress as HyperQuickPress};
use super::super::model::TriggerMode;
use super::{Driver, lock};
use crate::keyd::protocol::{
    Config, Event, Hyper, Keys, LeaderKey, Mode, QuickPress, Request, SOCKET, VERSION, decode,
    encode,
};
use crate::keyd::setup::{self, HelperState};

type Answer = std::sync::mpsc::Sender<bool>;

static PRESSES: std::sync::Mutex<Option<std::sync::mpsc::Sender<(Keys, Answer)>>> =
    std::sync::Mutex::new(None);

struct Pressing {
    asked: std::sync::mpsc::Receiver<(Keys, Answer)>,
    waiting: std::collections::HashMap<u64, Answer>,
    last: u64,
}

impl Pressing {
    fn start() -> Self {
        let (send, asked) = std::sync::mpsc::channel();
        *lock(&PRESSES) = Some(send);
        Self {
            asked,
            waiting: std::collections::HashMap::new(),
            last: 0,
        }
    }

    fn next(&mut self) -> Option<Request> {
        let (keys, answer) = self.asked.try_recv().ok()?;
        self.last += 1;
        self.waiting.insert(self.last, answer);
        Some(Request::Press {
            id: self.last,
            keys,
        })
    }

    fn answered(&mut self, id: u64, done: bool) {
        if let Some(answer) = self.waiting.remove(&id) {
            let _ = answer.send(done);
        }
    }
}

impl Drop for Pressing {
    fn drop(&mut self) {
        *lock(&PRESSES) = None;
    }
}

pub(crate) fn helper_connected() -> bool {
    lock(&PRESSES).is_some()
}

pub(crate) fn helper_keys(keys: Keys) -> Result<(), String> {
    let limit = PRESS_LIMIT
        + match keys {
            Keys::Paste => Duration::ZERO,
            Keys::Left { count } => Duration::from_millis(2) * count,
        };
    let (answer, pressed) = std::sync::mpsc::channel();
    lock(&PRESSES)
        .as_ref()
        .and_then(|presses| presses.send((keys, answer)).ok())
        .ok_or("Turn on the keyboard helper to paste snippets.")?;
    match pressed.recv_timeout(limit) {
        Ok(true) => Ok(()),
        _ => Err("The keyboard helper didn't press the keys.".into()),
    }
}

const PRESS_LIMIT: Duration = Duration::from_secs(2);

const PING_EVERY: Duration = Duration::from_millis(100);
const RETRY_EVERY: Duration = Duration::from_secs(2);

/// The Linux input key code for each key Nimble can capture.
pub fn evdev_code(code: Code) -> Option<u16> {
    Some(match code {
        Code::Tab => 15,
        Code::Space => 57,
        Code::MetaRight => 126,
        Code::MetaLeft => 125,
        Code::AltRight => 100,
        Code::AltLeft => 56,
        Code::ControlRight => 97,
        Code::ControlLeft => 29,
        Code::ShiftRight => 54,
        Code::ShiftLeft => 42,
        Code::ContextMenu => 127,
        Code::CapsLock => 58,
        Code::Insert => 110,
        Code::Pause => 119,
        Code::ScrollLock => 70,
        Code::F1 => 59,
        Code::F2 => 60,
        Code::F3 => 61,
        Code::F4 => 62,
        Code::F5 => 63,
        Code::F6 => 64,
        Code::F7 => 65,
        Code::F8 => 66,
        Code::F9 => 67,
        Code::F10 => 68,
        Code::F11 => 87,
        Code::F12 => 88,
        Code::F13 => 183,
        Code::F14 => 184,
        Code::F15 => 185,
        Code::F16 => 186,
        Code::F17 => 187,
        Code::F18 => 188,
        Code::F19 => 189,
        Code::F20 => 190,
        Code::F21 => 191,
        Code::F22 => 192,
        Code::F23 => 193,
        Code::F24 => 194,
        _ => return None,
    })
}

/// The helper's config for the current rules, and each leader id's menu path.
pub(super) fn config(
    bindings: &[super::LeaderTrigger],
    hyper: Option<super::HyperRuntime>,
    paused: bool,
    menu_open: bool,
) -> (Config, Vec<Vec<String>>) {
    let hyper_key = hyper.and_then(|hyper| evdev_code(hyper.key.code()));
    let mut paths = Vec::new();
    let mut leaders = Vec::new();
    let mut tap_leader = None;
    for trigger in bindings {
        let Some(key) = super::native_code(&trigger.key).and_then(evdev_code) else {
            continue;
        };
        let id = paths.len() as u32;
        paths.push(trigger.path.clone());
        if Some(key) == hyper_key {
            if trigger.mode == TriggerMode::Tap {
                tap_leader = Some(id);
            }
            continue;
        }
        leaders.push(LeaderKey {
            id,
            key,
            mode: if trigger.mode == TriggerMode::Hold {
                Mode::Hold
            } else {
                Mode::Tap
            },
            hold_ms: trigger.hold_ms,
        });
    }
    let hyper = hyper.zip(hyper_key).map(|(hyper, key)| Hyper {
        key,
        quick_press: match hyper.quick_press {
            HyperQuickPress::None => QuickPress::None,
            HyperQuickPress::Escape => QuickPress::Escape,
            HyperQuickPress::CapsLock => QuickPress::CapsLock,
        },
        include_shift: hyper.include_shift,
        tap_leader: (hyper.key == HyperKey::CapsLock)
            .then_some(tap_leader)
            .flatten(),
    });
    leaders.sort_by_key(|leader| leader.id);
    (
        Config {
            leaders,
            hyper,
            paused,
            menu_open,
        },
        paths,
    )
}

fn unavailable_reason() -> String {
    match setup::state() {
        HelperState::Unavailable { reason } => reason,
        HelperState::Off => {
            "Wayland doesn't let apps capture key holds. Turn on the keyboard helper in Settings → Permissions to use Tap, Hold and Hyper.".into()
        }
        HelperState::On => "The keyboard helper isn't answering yet.".into(),
    }
}

type MainThread = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// When Nimble's main thread last answered. While connected, `run` asks the
/// main thread to beat every `PING_EVERY` and pings the helper only while the
/// last beat is recent, so a hung Nimble loses the keyboard within a second:
/// at most `MAIN_THREAD_LIMIT_MS` of pings after the hang, then the helper's
/// `QUIET_LIMIT_MS`, then its 100 ms poll.
#[derive(Clone)]
pub(super) struct Heartbeat {
    epoch: Instant,
    last: Arc<AtomicU64>,
    main_thread: MainThread,
}

impl Heartbeat {
    /// `main_thread` runs a closure on Nimble's main thread.
    pub(super) fn new(
        main_thread: impl Fn(Box<dyn FnOnce() + Send>) + Send + Sync + 'static,
    ) -> Self {
        Self {
            epoch: Instant::now(),
            last: Arc::new(AtomicU64::new(u64::MAX)),
            main_thread: Arc::new(main_thread),
        }
    }

    fn request(&self) {
        let (epoch, last) = (self.epoch, self.last.clone());
        (self.main_thread)(Box::new(move || {
            last.store(epoch.elapsed().as_millis() as u64, Ordering::Relaxed);
        }));
    }

    fn alive(&self) -> bool {
        let last = self.last.load(Ordering::Relaxed);
        let now = self.epoch.elapsed().as_millis() as u64;
        last != u64::MAX && now.saturating_sub(last) <= MAIN_THREAD_LIMIT_MS
    }
}

/// The main thread must have answered within this long for Nimble to ping.
const MAIN_THREAD_LIMIT_MS: u64 = 250;

pub(super) fn start(driver: Driver, heartbeat: Heartbeat) {
    super::x11::observe_session_lock(driver.clone());
    std::thread::spawn(move || {
        loop {
            match UnixStream::connect(SOCKET) {
                Ok(stream) => {
                    let reason = run(&driver, &heartbeat, stream);
                    driver.capability(false, Some(reason));
                }
                Err(_) => driver.capability(false, Some(unavailable_reason())),
            }
            std::thread::sleep(RETRY_EVERY);
        }
    });
}

/// Talks to the helper until it goes away, then says why.
fn run(driver: &Driver, heartbeat: &Heartbeat, stream: UnixStream) -> String {
    let _ = stream.set_read_timeout(Some(PING_EVERY));
    let Ok(mut writer) = stream.try_clone() else {
        return unavailable_reason();
    };
    let mut reader = BufReader::new(stream);
    let mut send = |request: &Request| writer.write_all(&encode(request)).is_ok();
    if !send(&Request::Hello {
        version: VERSION.into(),
    }) {
        return unavailable_reason();
    }
    let mut sent: Option<Config> = None;
    let mut menu_open = false;
    let mut pinged = Instant::now();
    let mut ready = false;
    let mut line = Vec::new();
    let mut pressing: Option<Pressing> = None;
    loop {
        if let Some(pressing) = &mut pressing {
            while let Some(request) = pressing.next() {
                if !send(&request) {
                    return unavailable_reason();
                }
            }
        }
        let (mut bindings, hyper, paused, open) = {
            let rules = lock(&driver.input.rules);
            (
                rules.bindings.values().cloned().collect::<Vec<_>>(),
                rules.hyper,
                rules.paused || driver.input.screen_locked.load(Ordering::Relaxed),
                rules.menu_open,
            )
        };
        bindings.sort_by(|a, b| a.key.cmp(&b.key));
        let (next, next_paths) = config(&bindings, hyper, paused, open);
        // Paths are not part of the config, so a leader replaced on the same
        // key still opens its own menu.
        let paths = next_paths;
        if open && !menu_open && !send(&Request::MenuOpen) {
            return unavailable_reason();
        }
        menu_open = open;
        if ready && sent.as_ref() != Some(&next) {
            if !send(&Request::Configure {
                config: next.clone(),
            }) {
                return unavailable_reason();
            }
            sent = Some(next);
        }
        if pinged.elapsed() >= PING_EVERY {
            if heartbeat.alive() && !send(&Request::Ping) {
                return unavailable_reason();
            }
            // Beats are asked for only while connected.
            heartbeat.request();
            pinged = Instant::now();
        }
        // A read that times out keeps what it got, so `line` lives across turns.
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return unavailable_reason(),
            Ok(_) if line.last() != Some(&b'\n') => continue,
            Ok(_) => {}
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                continue;
            }
            Err(_) => return unavailable_reason(),
        }
        let event = decode::<Event>(line.trim_ascii_end());
        line.clear();
        match event {
            Some(Event::Ready { .. }) => {
                ready = true;
                pressing = Some(Pressing::start());
                driver.capability(true, None);
            }
            Some(Event::Pressed { id, done }) => {
                if let Some(pressing) = &mut pressing {
                    pressing.answered(id, done);
                }
            }
            Some(Event::Restarting { .. }) => return "The keyboard helper is restarting.".into(),
            Some(Event::Leader { id }) => {
                // Read now: the menu may have closed while this thread waited.
                let generation = lock(&driver.input.rules).cancelled;
                if let Some(path) = paths.get(id as usize) {
                    driver.open(Some(path.clone()), generation);
                }
            }
            Some(Event::Released { reason }) if !ready => return reason,
            Some(Event::Released { .. } | Event::Captured) | None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::hyper::{HyperKey, QuickPress as HyperQuickPress};
    use super::super::super::model::{LeaderTrigger, NATIVE_CODES, TriggerMode};
    use super::super::HyperRuntime;
    use super::*;

    #[test]
    fn every_capturable_key_has_a_linux_key_code() {
        for &code in NATIVE_CODES {
            assert!(evdev_code(code).is_some(), "{code}");
        }
        for key in [
            HyperKey::CapsLock,
            HyperKey::RightCommand,
            HyperKey::RightOption,
            HyperKey::RightControl,
            HyperKey::RightShift,
            HyperKey::LeftControl,
            HyperKey::LeftOption,
            HyperKey::LeftCommand,
            HyperKey::LeftShift,
        ] {
            assert!(evdev_code(key.code()).is_some(), "{key:?}");
        }
    }

    #[test]
    fn the_helper_matches_leaders_by_key_and_a_caps_lock_tap_through_hyper() {
        let trigger = |key: &str, mode, path: &str| LeaderTrigger {
            key: key.into(),
            mode,
            path: vec![path.into()],
            hold_ms: 250,
        };
        let bindings = [
            trigger("Tab", TriggerMode::Hold, "tab"),
            trigger("CapsLock", TriggerMode::Tap, "caps"),
        ];
        let hyper = HyperRuntime {
            key: HyperKey::CapsLock,
            quick_press: HyperQuickPress::None,
            include_shift: true,
            secure_input: false,
        };
        let (config, paths) = config(&bindings, Some(hyper), false, false);
        assert_eq!(
            config.leaders,
            [LeaderKey {
                id: 0,
                key: 15,
                mode: Mode::Hold,
                hold_ms: 250
            }]
        );
        let hyper = config.hyper.expect("hyper");
        assert_eq!((hyper.key, hyper.tap_leader), (58, Some(1)));
        assert_eq!(paths[1], ["caps"]);

        let (plain, _) = config_without_hyper(&bindings);
        assert_eq!(plain.leaders.len(), 2);
        assert!(plain.hyper.is_none());
    }

    fn config_without_hyper(bindings: &[LeaderTrigger]) -> (Config, Vec<Vec<String>>) {
        config(bindings, None, false, false)
    }

    type Opened = Arc<std::sync::Mutex<Vec<(Vec<String>, u64)>>>;

    fn driver() -> (Driver, Opened) {
        let opened: Opened = Arc::default();
        let record = opened.clone();
        let driver = Driver {
            input: super::super::NativeInput::default(),
            activate: Arc::new(move |path, generation, _| lock(&record).push((path, generation))),
            choose: Arc::new(|_, _, _| {}),
            notify: Arc::new(|| {}),
            menu_input: Arc::new(|_, _| {}),
            menu_close: Arc::new(|_| {}),
        };
        (driver, opened)
    }

    fn leader(path: &str) -> LeaderTrigger {
        LeaderTrigger {
            key: "Tab".into(),
            mode: TriggerMode::Hold,
            path: vec![path.into()],
            hold_ms: 300,
        }
    }

    struct FakeHelper {
        reader: BufReader<UnixStream>,
        writer: UnixStream,
    }

    impl FakeHelper {
        fn new(stream: UnixStream) -> Self {
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            Self {
                writer: stream.try_clone().unwrap(),
                reader: BufReader::new(stream),
            }
        }

        /// The next request that is not a ping.
        fn next(&mut self) -> Request {
            loop {
                let mut line = Vec::new();
                self.reader.read_until(b'\n', &mut line).expect("a request");
                match decode::<Request>(line.trim_ascii_end()).expect("valid") {
                    Request::Ping => {}
                    request => return request,
                }
            }
        }

        fn send(&mut self, event: &Event) {
            self.writer.write_all(&encode(event)).unwrap();
        }
    }

    fn wait_for(mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(3), "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn nimble_configures_the_helper_and_opens_the_leader_it_reports_now() {
        let (driver, opened) = driver();
        driver.input.configure(&[leader("old")]);
        let (nimble, helper) = UnixStream::pair().unwrap();
        let heartbeat = Heartbeat::new(|beat| beat());
        let running = {
            let driver = driver.clone();
            let heartbeat = heartbeat.clone();
            std::thread::spawn(move || run(&driver, &heartbeat, nimble))
        };
        let mut helper = FakeHelper::new(helper);
        assert_eq!(
            helper.next(),
            Request::Hello {
                version: VERSION.into()
            }
        );
        helper.send(&Event::Ready {
            version: VERSION.into(),
        });
        let Request::Configure { config } = helper.next() else {
            panic!("expected a config");
        };
        assert_eq!(config.leaders[0].key, 15);
        assert!(!config.menu_open);

        // The same key and timing with a new menu sends no new config, but the
        // leader still opens the new menu, with the generation of the moment.
        driver.input.configure(&[leader("new")]);
        std::thread::sleep(PING_EVERY * 2);
        helper.send(&Event::Leader { id: 0 });
        wait_for(|| !lock(&opened).is_empty());
        let generation = lock(&driver.input.rules).cancelled;
        assert_eq!(*lock(&opened), [(vec!["new".to_owned()], generation)]);

        // An open menu takes leader keys, and its held keys are replayed.
        driver.input.menu(true);
        let mut requests = Vec::new();
        while requests.len() < 2 {
            requests.push(helper.next());
        }
        assert!(requests.contains(&Request::MenuOpen));
        assert!(requests.iter().any(|request| matches!(
            request,
            Request::Configure { config } if config.menu_open
        )));

        drop(helper);
        let reason = running.join().unwrap();
        assert!(!reason.is_empty());
    }

    #[test]
    fn a_late_answer_never_reaches_a_later_paste() {
        let (send, asked) = std::sync::mpsc::channel();
        let mut pressing = Pressing {
            asked,
            waiting: std::collections::HashMap::new(),
            last: 0,
        };
        let mut ask = |keys| {
            let (answer, pressed) = std::sync::mpsc::channel();
            send.send((keys, answer)).unwrap();
            let Some(Request::Press { id, .. }) = pressing.next() else {
                panic!("expected a press");
            };
            (id, pressed)
        };
        let (late, given_up) = ask(Keys::Paste);
        drop(given_up);
        let (first, paste) = ask(Keys::Paste);
        let (second, left) = ask(Keys::Left { count: 1 });
        pressing.answered(late, true);
        assert!(paste.try_recv().is_err() && left.try_recv().is_err());
        pressing.answered(second, false);
        assert!(paste.try_recv().is_err());
        assert_eq!(left.try_recv(), Ok(false));
        pressing.answered(first, true);
        assert_eq!(paste.try_recv(), Ok(true));
    }

    #[test]
    fn a_refusal_before_ready_is_the_reason_shown() {
        let (driver, _) = driver();
        let (nimble, helper) = UnixStream::pair().unwrap();
        let running =
            std::thread::spawn(move || run(&driver, &Heartbeat::new(|beat| beat()), nimble));
        let mut helper = FakeHelper::new(helper);
        helper.next();
        helper.send(&Event::Released {
            reason: "Only Nimble can use the keyboard helper.".into(),
        });
        assert_eq!(
            running.join().unwrap(),
            "Only Nimble can use the keyboard helper."
        );
    }

    #[test]
    fn a_hung_main_thread_loses_the_keyboard_within_a_second() {
        use crate::keyd::protocol::QUIET_LIMIT_MS;
        let (driver, _) = driver();
        let (nimble, helper) = UnixStream::pair().unwrap();
        let hung = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let asked = Arc::new(AtomicU64::new(0));
        let heartbeat = {
            let hung = hung.clone();
            let asked = asked.clone();
            Heartbeat::new(move |beat| {
                asked.fetch_add(1, Ordering::Relaxed);
                if !hung.load(Ordering::Relaxed) {
                    beat();
                }
            })
        };
        let running = std::thread::spawn(move || run(&driver, &heartbeat, nimble));
        helper
            .set_read_timeout(Some(Duration::from_millis(600)))
            .unwrap();
        let mut reader = BufReader::new(helper.try_clone().unwrap());
        let mut read = || {
            let mut line = Vec::new();
            reader
                .read_until(b'\n', &mut line)
                .ok()
                .and_then(|_| decode::<Request>(line.trim_ascii_end()))
        };
        assert!(matches!(read(), Some(Request::Hello { .. })));
        assert_eq!(
            read(),
            Some(Request::Ping),
            "pings while the main thread answers"
        );

        hung.store(true, Ordering::Relaxed);
        let start = Instant::now();
        let mut last_ping = start;
        while let Some(request) = read() {
            assert_eq!(request, Request::Ping);
            last_ping = Instant::now();
        }
        // The helper lets go `QUIET_LIMIT_MS` after the last ping, and its
        // loop wakes at least every 100 ms.
        let total = last_ping.duration_since(start) + Duration::from_millis(QUIET_LIMIT_MS + 100);
        assert!(total < Duration::from_secs(1), "{total:?}");
        assert!(asked.load(Ordering::Relaxed) > 0);
        drop(reader);
        drop(helper);
        running.join().unwrap();
    }
}
