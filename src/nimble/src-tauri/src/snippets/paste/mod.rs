#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

use std::time::Duration;

use super::text::{Placed, Prepared};

pub(crate) const MOST_LEFT: usize = 5_000;
const STEP: Duration = Duration::from_millis(10);
const MODIFIERS_LIMIT: Duration = Duration::from_secs(3);
const READ_LIMIT: Duration = Duration::from_secs(1);
const SETTLE: Duration = Duration::from_millis(150);
const SETTLE_UNSURE: Duration = Duration::from_millis(400);
const NO_TEXT: &str = "There is no text on the clipboard to paste.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Pasted,
    Copied,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Start {
    pub held: bool,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub menu_was_open: bool,
}

trait System {
    fn front(&mut self) -> Option<u64>;
    fn clipboard_text(&mut self) -> Result<String, String>;
    fn offer(&mut self, text: &str) -> Result<(), String>;
    fn pump(&mut self, time: Duration);
    fn modifiers_down(&mut self) -> bool;
    fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn send_paste(&mut self) -> Result<(), String>;
    fn reads(&self) -> usize;
    fn send_left(&mut self, count: usize) -> Result<(), String>;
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

fn still_in_front(system: &mut impl System, wanted: Option<u64>) -> bool {
    match (wanted, system.front()) {
        (Some(wanted), Some(now)) => wanted == now,
        _ => true,
    }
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

fn run(
    system: &mut impl System,
    snippet: &Prepared,
    reads_once: bool,
    held: bool,
) -> Result<Outcome, String> {
    let front = system.front();
    let placed = filled(snippet, || system.clipboard_text())?;
    system.offer(&placed.text)?;
    let ready = !held
        && wait(system, MODIFIERS_LIMIT, |system| !system.modifiers_down())
        && system.prepare().is_ok()
        && still_in_front(system, front);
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
    system.pump(if unsure { SETTLE_UNSURE } else { SETTLE });
    if (1..=MOST_LEFT).contains(&placed.left) && still_in_front(system, front) {
        let _ = system.send_left(placed.left);
        system.pump(SETTLE);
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

#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub(crate) fn paste(
    app: &tauri::AppHandle,
    snippet: Prepared,
    start: Start,
) -> Result<Outcome, String> {
    #[cfg(target_os = "linux")]
    return linux::paste(snippet, start.held);
    #[cfg(target_os = "macos")]
    return run(
        &mut macos::Mac::new(app, start.menu_was_open),
        &snippet,
        true,
        start.held,
    );
    #[cfg(target_os = "windows")]
    return windows::paste(snippet, start.held);
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    Err("Snippets can't be pasted on this system.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        clipboard: String,
        reads: usize,
        reads_after_keys: bool,
        held_for: usize,
        refuses_keys: bool,
        unprepared: bool,
        read_while_preparing: bool,
        replaced: bool,
        front: Option<u64>,
        next_app_after: Option<&'static str>,
        log: Vec<String>,
    }

    impl System for Fake {
        fn front(&mut self) -> Option<u64> {
            let left = self
                .next_app_after
                .is_some_and(|step| self.log.iter().any(|done| done == step));
            self.front.map(|app| app + u64::from(left))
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
        fn pump(&mut self, _: Duration) {
            self.held_for = self.held_for.saturating_sub(1);
        }
        fn modifiers_down(&mut self) -> bool {
            self.held_for > 0
        }
        fn prepare(&mut self) -> Result<(), String> {
            self.reads += usize::from(self.read_while_preparing);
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
            self.reads += usize::from(self.reads_after_keys);
            Ok(())
        }
        fn reads(&self) -> usize {
            self.reads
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
            run(&mut system, &snippet("A{clipboard}{cursor}!"), false, false),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.clipboard, "A{cursor} B!");
        assert_eq!(system.log, ["read", "offer", "paste", "left 1", "restore"]);
    }

    #[test]
    fn a_snippet_of_only_an_empty_clipboard_says_so_and_takes_nothing() {
        let mut system = Fake::default();
        assert_eq!(
            run(&mut system, &snippet("{clipboard}"), false, false),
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
            run(&mut system, &hello(3), false, false),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.clipboard, "Hello");
        assert_eq!(system.log, ["offer", "paste", "left 3", "restore"]);
    }

    #[test]
    fn a_snippet_nobody_reads_presses_nothing_and_stays_copied() {
        let mut system = Fake {
            reads: 1,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, false),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "paste", "keep"]);
    }

    #[test]
    fn a_system_that_only_tells_of_the_first_read_waits_instead() {
        let mut system = Fake {
            reads: 1,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(0), true, false),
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
                run(&mut system, &hello(3), false, false),
                Ok(Outcome::Copied)
            );
            assert_eq!(system.log, ["offer", "keep"]);
        }
    }

    #[test]
    fn a_modifier_held_while_the_menu_was_open_leaves_it_copied() {
        let mut system = Fake::default();
        assert_eq!(
            run(&mut system, &hello(3), false, true),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "keep"]);
    }

    #[test]
    fn a_snippet_is_never_typed_into_an_app_that_came_to_the_front_meanwhile() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(7),
            next_app_after: Some("offer"),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, false),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "keep"]);
    }

    #[test]
    fn the_cursor_is_not_moved_in_an_app_that_came_to_the_front_after_the_paste() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(7),
            next_app_after: Some("paste"),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, false),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste", "restore"]);
    }

    #[test]
    fn an_app_that_stays_in_front_gets_the_snippet_and_the_cursor() {
        let mut system = Fake {
            reads_after_keys: true,
            front: Some(7),
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, false),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste", "left 3", "restore"]);
    }

    #[test]
    fn a_read_before_the_keys_is_not_taken_for_the_paste() {
        let mut system = Fake {
            read_while_preparing: true,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(3), false, false),
            Ok(Outcome::Copied)
        );
        assert_eq!(system.log, ["offer", "paste", "keep"]);
    }

    #[test]
    fn something_copied_meanwhile_is_left_alone() {
        let mut system = Fake {
            reads_after_keys: true,
            replaced: true,
            ..Fake::default()
        };
        assert_eq!(
            run(&mut system, &hello(0), false, false),
            Ok(Outcome::Pasted)
        );
        assert_eq!(system.log, ["offer", "paste"]);
    }
}
