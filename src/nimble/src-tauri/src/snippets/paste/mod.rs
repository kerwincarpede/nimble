mod destination;
#[cfg(target_os = "linux")]
mod keyboard;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "linux", test))]
mod readers;
#[cfg(target_os = "linux")]
mod selection;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

#[cfg(target_os = "linux")]
pub(super) use linux::warm;

use super::text::{Placed, Prepared};
use crate::leader::input::Hold;

pub(crate) const MOST_LEFT: usize = 5_000;
const STEP: Duration = Duration::from_millis(10);
const MODIFIERS_LIMIT: Duration = Duration::from_secs(3);
const FRONT_LIMIT: Duration = Duration::from_millis(500);
const READ_LIMIT: Duration = Duration::from_secs(1);
const SETTLE: Duration = Duration::from_millis(150);
const SETTLE_UNSURE: Duration = Duration::from_millis(400);
const SETTLE_TYPING: Duration = Duration::from_millis(50);
const SLOW_APP: Duration = Duration::from_millis(1_600);
const NO_TEXT: &str = "There is no text on the clipboard to paste.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Pasted,
    Copied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Front {
    App(u64),
    Nimble,
    Unknown,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Start {
    pub front: Front,
    pub held: bool,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub menu_was_open: bool,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub menu_seen_with_keys: bool,
    #[cfg(target_os = "linux")]
    pub left_shift_is_hyper: bool,
}

trait System {
    fn front(&mut self) -> Front;
    fn clipboard_text(&mut self) -> Result<String, String>;
    fn offer(&mut self, text: &str) -> Result<(), String>;
    fn pump(&mut self, time: Duration);
    fn modifiers_down(&mut self) -> bool;
    fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn send_paste(&mut self) -> Result<(), String>;
    fn reads(&self) -> usize;
    #[cfg(target_os = "macos")]
    fn left_leaves_the_text(&mut self, over_lines: bool) -> bool;
    #[cfg(not(target_os = "macos"))]
    fn left_leaves_the_text(&mut self, over_lines: bool) -> bool {
        destination::here().left_leaves_the_text(over_lines, destination::runs_vim)
    }
    fn send_left(&mut self, count: usize) -> Result<(), String>;
    fn hold_typing(&mut self, _: Hold) -> bool {
        false
    }
    fn a_paste_waits(&self) -> bool {
        another_snippet_waits()
    }
    fn owns(&mut self) -> bool;
    fn restore(&mut self);
    fn keep(&mut self);
}

fn wait<S: System>(system: &mut S, limit: Duration, done: impl Fn(&mut S) -> bool) -> bool {
    let steps = limit.as_millis() / STEP.as_millis();
    for _ in 0..steps {
        if done(system) {
            return true;
        }
        system.pump(STEP);
    }
    done(system)
}

fn still_in_front(system: &mut impl System, wanted: Front) -> bool {
    match (wanted, system.front()) {
        (Front::Unknown, now) => now != Front::Nimble,
        (_, Front::Unknown) => true,
        (wanted, now) => wanted == now,
    }
}

fn comes_to_front(system: &mut impl System, wanted: Front) -> bool {
    wait(system, FRONT_LIMIT, |system| {
        wanted == Front::Nimble || system.front() != Front::Nimble
    }) && still_in_front(system, wanted)
}

fn filled(
    snippet: &Prepared,
    clipboard: impl FnOnce() -> Result<String, String>,
) -> Result<Placed, String> {
    if !snippet.uses_clipboard() {
        return Ok(snippet.placed(""));
    }
    let placed = snippet.placed(&clipboard()?);
    if placed.text.is_empty() {
        return Err(NO_TEXT.into());
    }
    Ok(placed)
}

static WAITING: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Waiting;

impl Waiting {
    pub(crate) fn start() -> Self {
        WAITING.fetch_add(1, SeqCst);
        Self
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        WAITING.fetch_sub(1, SeqCst);
    }
}

fn another_snippet_waits() -> bool {
    WAITING.load(SeqCst) > 0
}

fn run(
    system: &mut impl System,
    snippet: &Prepared,
    reads_once: bool,
    start: Start,
) -> Result<Outcome, String> {
    let outcome = offer_and_paste(system, snippet, reads_once, start);
    system.hold_typing(Hold::Nothing);
    outcome
}

fn offer_and_paste(
    system: &mut impl System,
    snippet: &Prepared,
    reads_once: bool,
    Start { front, held, .. }: Start,
) -> Result<Outcome, String> {
    let placed = filled(snippet, || system.clipboard_text())?;
    system.offer(&placed.text)?;
    let ready = !held
        && wait(system, MODIFIERS_LIMIT, |system| !system.modifiers_down())
        && system.prepare().is_ok()
        && comes_to_front(system, front);
    let moves = ready
        && (1..=MOST_LEFT).contains(&placed.left)
        && !system.left_leaves_the_text(placed.over_lines);
    let holds = moves && system.hold_typing(Hold::Everything);
    let before = system.reads();
    let pressed = ready && system.send_paste().is_ok();
    if cfg!(feature = "desktop-tests") {
        eprintln!(
            "Snippet paste: ready {ready}, keys pressed {pressed}, reads before {before}, at {} ms",
            clock()
        );
    }
    if !pressed {
        system.keep();
        return Ok(Outcome::Copied);
    }
    let unsure = reads_once && before > 0;
    if !unsure && !wait(system, READ_LIMIT, |system| system.reads() > before) {
        system.keep();
        return Ok(Outcome::Copied);
    }
    if cfg!(feature = "desktop-tests") && !unsure {
        eprintln!("Snippet paste: read by the app at {} ms", clock());
    }
    let settle = match unsure {
        true => SETTLE_UNSURE,
        false if moves && !holds => SETTLE_TYPING,
        false => SETTLE,
    };
    system.pump(settle);
    if moves && still_in_front(system, front) {
        let _ = system.send_left(placed.left);
        if !reads_once {
            system.pump(SETTLE * 2 - settle);
        }
    }
    if reads_once {
        let paste_can_wait = system.hold_typing(Hold::FromAPaste);
        system.pump(SETTLE_UNSURE.saturating_sub(settle));
        if paste_can_wait {
            wait(system, SLOW_APP, |system| system.a_paste_waits());
        }
    }
    if system.owns() {
        system.restore();
    }
    Ok(Outcome::Pasted)
}

pub(crate) fn clock() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_millis())
}

pub(crate) fn how_to_paste() -> &'static str {
    if cfg!(target_os = "macos") {
        "Copied. Press ⌘ V to paste it."
    } else {
        "Copied. Press Ctrl V to paste it, or Ctrl Shift V in a terminal."
    }
}

pub(crate) fn waits_for_the_app() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::waits_for_the_app()
    }
    #[cfg(not(target_os = "linux"))]
    {
        cfg!(target_os = "macos")
    }
}

pub(crate) fn menu_seen_with_keys() -> bool {
    #[cfg(target_os = "macos")]
    return macos::menu_seen_with_keys();
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub(crate) fn front(app: &tauri::AppHandle) -> Front {
    #[cfg(target_os = "linux")]
    let front = linux::front();
    #[cfg(target_os = "macos")]
    let front = macos::front(app);
    #[cfg(target_os = "windows")]
    let front = windows::front();
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let front = Front::Unknown;
    if front == Front::Nimble && !crate::main_window::focused(app) {
        return Front::Unknown;
    }
    front
}

#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    allow(unused_variables)
)]
pub(crate) fn paste(
    app: &tauri::AppHandle,
    snippet: Prepared,
    start: Start,
) -> Result<Outcome, String> {
    #[cfg(target_os = "linux")]
    return linux::paste(snippet, start);
    #[cfg(target_os = "macos")]
    return run(&mut macos::Mac::new(app, start), &snippet, true, start);
    #[cfg(target_os = "windows")]
    return windows::paste(app, snippet, start);
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    Err("Snippets can't be pasted on this system.".into())
}

#[cfg(test)]
mod tests {
    use super::readers::{Asked, Readers, Reads, Watched, last_read_of_the_clipboard_given_back};
    use super::*;

    #[derive(Default)]
    struct Fake {
        clipboard: String,
        reads: Reads,
        reads_after_keys: bool,
        held_for: usize,
        refuses_keys: bool,
        in_a_spreadsheet: bool,
        unprepared: bool,
        readers: Option<Readers>,
        managers_read_after: Vec<Duration>,
        since_offer: Duration,
        replaced: bool,
        front: Option<Front>,
        next: Option<(&'static str, Front)>,
        menu_leaves_after: usize,
        log: Vec<String>,
    }

    impl System for Fake {
        fn front(&mut self) -> Front {
            if self.menu_leaves_after > 0 {
                return Front::Nimble;
            }
            self.next
                .filter(|(step, _)| self.log.iter().any(|done| done == step))
                .map(|(_, front)| front)
                .or(self.front)
                .unwrap_or(Front::Unknown)
        }
        fn clipboard_text(&mut self) -> Result<String, String> {
            self.log.push("read".into());
            Ok(self.clipboard.clone())
        }
        fn offer(&mut self, text: &str) -> Result<(), String> {
            self.clipboard = text.into();
            self.log.push("offer".into());
            Ok(())
        }
        fn pump(&mut self, time: Duration) {
            let before = self.since_offer;
            self.since_offer += time;
            for after in &self.managers_read_after {
                if before < *after && *after <= self.since_offer {
                    self.reads.asked(MANAGER);
                    self.reads.got_the_text(MANAGER);
                }
            }
            self.held_for = self.held_for.saturating_sub(1);
            self.menu_leaves_after = self.menu_leaves_after.saturating_sub(1);
        }
        fn modifiers_down(&mut self) -> bool {
            self.held_for > 0
        }
        fn prepare(&mut self) -> Result<(), String> {
            if let Some(readers) = self.readers
                && !self.reads.known()
            {
                self.readers = Some(readers.let_read(self));
            }
            if self.unprepared {
                Err("not taken".into())
            } else {
                Ok(())
            }
        }
        fn send_paste(&mut self) -> Result<(), String> {
            assert_eq!(self.held_for, 0, "a modifier was still held");
            if self.refuses_keys {
                return Err("no keys".into());
            }
            self.log.push("paste".into());
            self.reads.keys_pressed();
            if self.reads_after_keys {
                self.reads.asked(APP_WINDOW + 1);
                self.reads.got_the_text(APP_WINDOW + 1);
            }
            Ok(())
        }
        fn reads(&self) -> usize {
            self.reads.pasted
        }
        fn left_leaves_the_text(&mut self, _: bool) -> bool {
            self.in_a_spreadsheet
        }
        fn send_left(&mut self, count: usize) -> Result<(), String> {
            self.log.push(format!("left {count}"));
            Ok(())
        }
        fn owns(&mut self) -> bool {
            !self.replaced
        }
        fn restore(&mut self) {
            self.log.push("restore".into());
        }
        fn keep(&mut self) {
            self.log.push("keep".into());
        }
    }

    impl Watched for Fake {
        fn asked(&self) -> Asked {
            Asked {
                since_offer: self.since_offer,
                times: self.reads.times,
            }
        }
    }

    const CLIENT: u32 = !0x001f_ffff;
    const APP_WINDOW: u32 = 0x0040_0003;
    const MANAGER: u32 = 0x0060_0001;
    fn read_once() -> Reads {
        let mut reads = Reads::default();
        reads.got_the_text(MANAGER);
        reads
    }

    const APP: Front = Front::App(7);
    const AT_APP: Start = from(APP);

    const fn from(front: Front) -> Start {
        Start {
            front,
            held: false,
            menu_was_open: false,
            menu_seen_with_keys: false,
            #[cfg(target_os = "linux")]
            left_shift_is_hyper: false,
        }
    }

    fn snippet(text: &str) -> Prepared {
        crate::snippets::text::prepared(text, None)
    }

    fn hello(left: usize) -> Prepared {
        let (before, after) = "Hello".split_at(5 - left);
        snippet(&format!("{before}{{cursor}}{after}"))
    }

    #[test]
    fn the_clipboard_is_read_only_for_a_snippet_that_uses_it_and_before_it_is_taken() {
        let mut system = Fake {
            clipboard: "{cursor} B".into(),
            reads_after_keys: true,
            ..Fake::default()
        };
        assert_eq!(
            run(
                &mut system,
                &snippet("A{clipboard}{cursor}!"),
                false,
                AT_APP
            ),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.clipboard, "A{cursor} B!");
        assert_eq!(system.log, ["read", "offer", "paste", "left 1", "restore"]);
    }

    #[test]
    fn a_snippet_of_only_an_empty_clipboard_says_so_and_takes_nothing() {
        let mut system = Fake::default();
        assert_eq!(
            run(&mut system, &snippet("{clipboard}"), false, AT_APP),
            Err(NO_TEXT.into())
        );
        assert_eq!(system.log, ["read"]);
    }

    #[test]
    fn a_read_snippet_moves_the_cursor_then_gives_the_clipboard_back() {
        let mut system = Fake {
            reads_after_keys: true,
            held_for: 20,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.clipboard, "Hello");
        assert_eq!(system.log, ["offer", "paste", "left 3", "restore"]);
    }

    #[test]
    fn a_snippet_in_a_spreadsheet_is_pasted_without_moving_to_another_cell() {
        let mut system = Fake {
            reads_after_keys: true,
            in_a_spreadsheet: true,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste", "restore"]);
    }

    #[test]
    fn a_snippet_nobody_reads_presses_nothing_and_stays_copied() {
        let mut system = Fake {
            reads: read_once(),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, AT_APP),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "paste", "keep"]);
    }

    #[test]
    fn a_system_that_only_tells_of_the_first_read_waits_instead() {
        let mut system = Fake {
            reads: read_once(),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(0), true, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste", "restore"]);
    }

    #[test]
    fn keys_that_cannot_be_sent_or_a_held_modifier_leave_it_copied() {
        for mut system in [
            Fake {
                refuses_keys: true,
                ..Fake::default()
            },
            Fake {
                held_for: usize::MAX,
                ..Fake::default()
            },
            Fake {
                unprepared: true,
                ..Fake::default()
            },
        ] {
            assert_eq!(
                run(&mut system, &hello(3), false, AT_APP),
                Ok(Outcome::Copied)
            );
            assert_eq!(system.log, ["offer", "keep"]);
        }
    }

    #[test]
    fn a_modifier_held_while_the_menu_was_open_leaves_it_copied() {
        let mut system = Fake::default();
        assert_eq!(
            run(
                &mut system,
                &hello(3),
                false,
                Start {
                    held: true,
                    ..AT_APP
                }
            ),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "keep"]);
    }

    #[test]
    fn a_snippet_is_never_typed_into_an_app_that_came_to_the_front_meanwhile() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(APP),
            next: Some(("offer", Front::App(8))),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, AT_APP),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "keep"]);
    }

    #[test]
    fn the_cursor_is_not_moved_in_an_app_that_came_to_the_front_after_the_paste() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(APP),
            next: Some(("paste", Front::App(8))),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste", "restore"]);
    }

    #[test]
    fn an_app_that_stays_in_front_gets_the_snippet_and_the_cursor() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(APP),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste", "left 3", "restore"]);
    }

    #[test]
    fn a_clipboard_manager_s_read_is_not_taken_for_the_paste() {
        let ms = Duration::from_millis;
        for readers in [Readers::NotKnown, Readers::After(ms(60))] {
            for managers in [vec![ms(60)], vec![ms(10), ms(60)]] {
                for (app_reads, outcome, last) in [
                    (false, Outcome::Copied, "keep"),
                    (true, Outcome::Pasted, "restore"),
                ] {
                    let mut system = Fake {
                        readers: Some(readers),
                        managers_read_after: managers.clone(),
                        reads_after_keys: app_reads,
                        ..Fake::default()
                    };
                    assert_eq!(run(&mut system, &hello(0), false, AT_APP), Ok(outcome));
                    assert_eq!(system.log, ["offer", "paste", last]);
                }
            }
        }
    }

    #[test]
    fn a_paste_waits_for_a_clipboard_manager_only_where_one_may_read() {
        let ms = Duration::from_millis;
        let wait = |readers: Readers, managers: &[u64]| {
            let mut system = Fake {
                managers_read_after: managers.iter().copied().map(ms).collect(),
                ..Fake::default()
            };
            let found = readers.let_read(&mut system);
            (found, system.since_offer)
        };
        let after = |time| Readers::After(ms(time));
        assert_eq!(wait(Readers::NotKnown, &[]), (Readers::Nobody, ms(100)));
        assert_eq!(wait(Readers::Nobody, &[]), (Readers::Nobody, ms(20)));
        assert_eq!(wait(Readers::NotKnown, &[5]), (after(5), ms(100)));
        assert_eq!(wait(Readers::NotKnown, &[5, 90]), (after(90), ms(110)));
        assert_eq!(wait(after(5), &[5]), (after(5), ms(25)));
        assert_eq!(wait(after(90), &[5, 95]), (after(95), ms(115)));
        assert_eq!(wait(after(150), &[200]), (after(200), ms(220)));
        assert_eq!(wait(after(90), &[5]), (after(5), ms(110)));
        assert_eq!(wait(after(5), &[]), (Readers::Nobody, ms(105)));
    }

    #[test]
    fn a_clipboard_manager_started_later_is_seen_when_the_clipboard_is_given_back() {
        let ms = Duration::from_millis;
        for (managers, last) in [
            (vec![ms(200)], Some(ms(200))),
            (vec![ms(10), ms(120)], Some(ms(120))),
            (vec![ms(10), ms(400)], Some(ms(10))),
            (vec![ms(400)], None),
            (vec![], None),
        ] {
            let mut system = Fake {
                managers_read_after: managers,
                ..Fake::default()
            };
            assert_eq!(last_read_of_the_clipboard_given_back(&mut system), last);
        }
        let after = |time| Readers::After(ms(time));
        assert_eq!(Readers::Nobody.or_later(ms(40)), after(40));
        assert_eq!(after(60).or_later(ms(40)), after(60));
        assert_eq!(after(60).or_later(ms(80)), after(80));
    }

    #[test]
    fn an_app_known_by_its_own_reads_is_not_kept_waiting_for_a_clipboard_manager() {
        for (app_reads, outcome) in [(true, Outcome::Pasted), (false, Outcome::Copied)] {
            let mut system = Fake {
                readers: Some(Readers::NotKnown),
                reads: Reads::of(Some((APP_WINDOW, CLIENT)), true),
                managers_read_after: vec![Duration::from_millis(40)],
                reads_after_keys: app_reads,
                ..Fake::default()
            };
            assert_eq!(run(&mut system, &hello(0), false, AT_APP), Ok(outcome));
            assert_eq!(system.readers, Some(Readers::NotKnown), "it waited");
        }
    }

    #[test]
    fn an_app_is_known_only_after_it_alone_read_the_paste_and_nothing_else() {
        let paste = |before: &[u32], pasted_by: u32, given_back: &[u32]| {
            let mut reads = Reads::of(Some((APP_WINDOW, CLIENT)), false);
            reads.offered();
            for by in before {
                reads.asked(*by);
                reads.got_the_text(*by);
            }
            reads.keys_pressed();
            reads.asked(pasted_by);
            reads.got_the_text(pasted_by);
            reads.offered();
            for by in given_back {
                reads.asked(*by);
            }
            reads.only_pastes()
        };
        let app = APP_WINDOW + 9;
        assert!(paste(&[], app, &[]));
        assert!(paste(&[MANAGER], app, &[MANAGER]));
        assert!(!paste(&[], MANAGER, &[]));
        assert!(!paste(&[app], app, &[]));
        assert!(!paste(&[], app, &[app]));
    }

    #[test]
    fn something_copied_meanwhile_is_left_alone() {
        let mut system = Fake {
            reads_after_keys: true,
            replaced: true,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(0), false, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste"]);
    }

    #[test]
    fn a_snippet_goes_into_nimble_only_when_it_was_asked_for_there() {
        for (asked_in, now, outcome) in [
            (APP, Front::Nimble, Outcome::Copied),
            (Front::Unknown, Front::Nimble, Outcome::Copied),
            (Front::Nimble, APP, Outcome::Copied),
            (Front::Nimble, Front::Nimble, Outcome::Pasted),
            (Front::Unknown, APP, Outcome::Pasted),
            (APP, Front::Unknown, Outcome::Pasted),
        ] {
            let mut system = Fake {
                reads_after_keys: true,
                front: Some(now),
                ..Fake::default()
            };
            assert_eq!(
                run(&mut system, &hello(3), false, from(asked_in)),
                Ok(outcome),
                "{asked_in:?} then {now:?}"
            );
        }
    }

    #[test]
    fn a_snippet_waits_for_a_menu_that_is_slow_to_leave() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(APP),
            menu_leaves_after: 20,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(0), false, AT_APP),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.menu_leaves_after, 0);
    }

    const USER_PASTES: char = 'V';

    #[derive(Default)]
    struct Editor {
        now: u64,
        clipboard: String,
        ours: bool,
        tells_first_read_only: bool,
        reads: usize,
        manager_reads_at: Option<u64>,
        pastes_after: u64,
        lefts_take: u64,
        pressed: Option<u64>,
        pasted: bool,
        typing: Vec<(u64, char)>,
        can_hold: bool,
        hold: Hold,
        held: Vec<char>,
        text: Vec<char>,
        cursor: usize,
        given_back_at: Option<u64>,
    }

    impl Editor {
        fn insert(&mut self, text: &str) {
            for character in text.chars() {
                self.text.insert(self.cursor, character);
                self.cursor += 1;
            }
        }

        fn paste(&mut self) {
            self.read();
            let text = self.clipboard.clone();
            self.insert(&text);
        }

        fn read(&mut self) {
            if self.ours && !(self.tells_first_read_only && self.reads > 0) {
                self.reads += 1;
            }
        }

        fn types(&mut self, key: char) {
            let waits = match self.hold {
                Hold::Nothing => false,
                Hold::FromAPaste => key == USER_PASTES,
                Hold::Everything => true,
            };
            if waits || !self.held.is_empty() {
                self.held.push(key);
            } else if key == USER_PASTES {
                self.paste();
            } else {
                self.insert(&key.to_string());
            }
        }

        fn since_keys(&self) -> Option<u64> {
            Some(self.now - self.pressed?)
        }

        fn text(&self) -> String {
            self.text.iter().collect()
        }

        fn after(mut self, text: &str) -> Self {
            self.clipboard = "old".into();
            let (reads_once, can_hold) = (self.tells_first_read_only, self.can_hold);
            assert!(!can_hold || reads_once);
            run(&mut self, &snippet(text), reads_once, AT_APP).unwrap();
            self.pump(Duration::from_secs(5));
            assert!(self.held.is_empty(), "{:?} never arrived", self.held);
            self
        }
    }

    impl System for Editor {
        fn front(&mut self) -> Front {
            APP
        }
        fn clipboard_text(&mut self) -> Result<String, String> {
            Ok(self.clipboard.clone())
        }
        fn offer(&mut self, text: &str) -> Result<(), String> {
            self.clipboard = text.into();
            self.ours = true;
            Ok(())
        }
        fn pump(&mut self, time: Duration) {
            for _ in 0..time.as_millis() {
                self.now += 1;
                if self.manager_reads_at == Some(self.now) {
                    self.read();
                }
                let since_keys = self.since_keys();
                if !self.pasted && since_keys.is_some_and(|since| since >= self.pastes_after) {
                    self.pasted = true;
                    self.paste();
                }
                let typed: Vec<char> = self
                    .typing
                    .iter()
                    .filter(|(at, _)| since_keys == Some(*at))
                    .map(|(_, key)| *key)
                    .collect();
                typed.into_iter().for_each(|key| self.types(key));
            }
        }
        fn modifiers_down(&mut self) -> bool {
            false
        }
        fn prepare(&mut self) -> Result<(), String> {
            self.pump(Duration::from_millis(100));
            Ok(())
        }
        fn send_paste(&mut self) -> Result<(), String> {
            self.pressed = Some(self.now);
            Ok(())
        }
        fn reads(&self) -> usize {
            self.reads
        }
        fn left_leaves_the_text(&mut self, _: bool) -> bool {
            false
        }
        fn send_left(&mut self, count: usize) -> Result<(), String> {
            self.pump(Duration::from_millis(self.lefts_take));
            self.cursor -= count;
            Ok(())
        }
        fn hold_typing(&mut self, hold: Hold) -> bool {
            if !self.can_hold {
                return false;
            }
            self.hold = hold;
            for key in std::mem::take(&mut self.held) {
                self.types(key);
            }
            true
        }
        fn a_paste_waits(&self) -> bool {
            self.held.contains(&USER_PASTES)
        }
        fn owns(&mut self) -> bool {
            self.ours
        }
        fn restore(&mut self) {
            self.clipboard = "old".into();
            self.ours = false;
            self.given_back_at = self.since_keys();
        }
        fn keep(&mut self) {}
    }

    #[test]
    fn typing_on_after_a_snippet_goes_where_its_cursor_is() {
        for manager_reads_at in [None, Some(50), Some(110)] {
            for lefts_take in [0, 300, 2_700] {
                for first in (20..4_000).step_by(35) {
                    let editor = Editor {
                        tells_first_read_only: true,
                        can_hold: true,
                        manager_reads_at,
                        pastes_after: 20,
                        lefts_take,
                        typing: vec![(first, 'S'), (first + 80, 'a'), (first + 160, 'm')],
                        ..Editor::default()
                    };
                    assert_eq!(
                        editor.after("Hi {cursor}, thanks").text(),
                        "Hi Sam, thanks",
                        "typed {first} ms after the keys, lefts take {lefts_take} ms"
                    );
                }
            }
        }
    }

    #[test]
    fn the_cursor_moves_soon_after_the_paste_where_typing_cannot_be_held() {
        for tells_first_read_only in [false, true] {
            let editor = Editor {
                tells_first_read_only,
                pastes_after: 20,
                typing: vec![(90, 'S'), (170, 'a'), (250, 'm')],
                ..Editor::default()
            };
            assert_eq!(editor.after("Hi {cursor}, thanks").text(), "Hi Sam, thanks");
        }
    }

    #[test]
    fn a_slow_app_gets_the_snippet_even_if_a_clipboard_manager_read_it_first() {
        for manager_reads_at in [None, Some(2), Some(60), Some(110), Some(350), Some(700)] {
            for pastes_after in (0..=1_500).step_by(50) {
                let editor = Editor {
                    tells_first_read_only: true,
                    can_hold: true,
                    manager_reads_at,
                    pastes_after,
                    ..Editor::default()
                };
                assert_eq!(
                    editor.after("Kind regards").text(),
                    "Kind regards",
                    "pasted after {pastes_after} ms, a manager read at {manager_reads_at:?}"
                );
            }
        }
    }

    #[test]
    fn pasting_by_hand_right_after_a_snippet_pastes_what_was_copied_before() {
        for first in (20..2_500).step_by(35) {
            let editor = Editor {
                tells_first_read_only: true,
                can_hold: true,
                pastes_after: 20,
                typing: vec![(first, USER_PASTES), (first + 30, '!')],
                ..Editor::default()
            }
            .after("Hi {cursor}, thanks");
            assert_eq!(editor.text(), "Hi old!, thanks", "pasted {first} ms after");
            let given_back = editor.given_back_at.unwrap();
            assert!(
                given_back <= 450.max(first + 20),
                "it waited until {given_back}"
            );
        }
    }
}
