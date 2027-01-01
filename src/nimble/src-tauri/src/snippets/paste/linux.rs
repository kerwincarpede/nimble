use std::os::fd::{AsFd, AsRawFd};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use super::readers::{Readers, Watched, last_read_of_the_clipboard_given_back};
use super::{Front, MODIFIERS_LIMIT, Outcome, Start, System, filled, run};
use crate::keyd::protocol::Keys as Press;
use crate::snippets::text::Prepared;
use crate::wayland::Session;

pub(super) const HINT: &str = "x-kde-passwordManagerHint";
pub(super) const TEXT_TYPES: [&str; 4] =
    ["text/plain;charset=utf-8", "text/plain", "STRING", "TEXT"];
pub(super) const UNANSWERED: &str =
    "The last app you copied from isn't answering. Copy something, then try again.";
const ANSWER_EVERY: Duration = Duration::from_millis(1);
const HELD_EVERY: Duration = Duration::from_millis(50);
const SERVE_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keys {
    X11,
    Gnome,
    Helper,
    Virtual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Safe {
    With(Keys),
    CopyOnly,
}

impl Keys {
    fn here() -> Self {
        if !crate::wayland::wayland_session() {
            return Self::X11;
        }
        match crate::wayland::session() {
            Some(Session::Gnome) => Self::Gnome,
            Some(Session::Kde) => Self::Helper,
            Some(Session::Sway | Session::Hyprland) | None => Self::Virtual,
        }
    }

    fn after(self, menu_was_open: bool, helper: bool, mixes: impl FnOnce() -> bool) -> Safe {
        if self != Self::Virtual || menu_was_open || !mixes() {
            Safe::With(self)
        } else if helper {
            Safe::With(Self::Helper)
        } else {
            Safe::CopyOnly
        }
    }

    fn press_now(self, keys: Press) -> Result<(), String> {
        match (self, keys) {
            (Self::Gnome, Press::Paste) => crate::gnome::client::Shell::shared()?.paste_keys(),
            (Self::Gnome, Press::Left { count }) => {
                crate::gnome::client::Shell::shared()?.left_keys(count)
            }
            (Self::Helper, keys) => crate::leader::input::helper_keys(keys),
            (Self::X11 | Self::Virtual, _) => Err(NO_KEYS.into()),
        }
    }

    pub(super) fn press(self, system: &mut impl System, keys: Press) -> Result<(), String> {
        let (send, pressed) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(self.press_now(keys));
        });
        loop {
            match pressed.try_recv() {
                Ok(outcome) => return outcome,
                Err(TryRecvError::Empty) => system.pump(ANSWER_EVERY),
                Err(TryRecvError::Disconnected) => return Err(NO_KEYS.into()),
            }
        }
    }

    pub(super) fn paste(self, system: &mut impl System) -> Result<(), String> {
        self.press(system, Press::Paste)
    }

    pub(super) fn left(self, system: &mut impl System, count: usize) -> Result<(), String> {
        let count = u32::try_from(count).map_err(|error| error.to_string())?;
        self.press(system, Press::Left { count })
    }

    pub(super) fn get_ready(self, system: &mut impl System) -> Result<(), String> {
        let until = Instant::now() + MODIFIERS_LIMIT;
        while let Err(error) = self.press(system, Press::Left { count: 0 }) {
            let may_be_held = self == Self::Helper && crate::leader::input::helper_connected();
            if !may_be_held || Instant::now() >= until {
                return Err(error);
            }
            system.pump(HELD_EVERY);
        }
        Ok(())
    }
}

pub(super) fn waits_for_the_app() -> bool {
    Keys::here() != Keys::X11
}

pub(in crate::snippets) fn warm() {
    match Keys::here() {
        Keys::Virtual => drop(super::keyboard::get_ready()),
        Keys::Helper => drop(Keys::Helper.press_now(Press::Left { count: 0 })),
        Keys::X11 | Keys::Gnome => {}
    }
}

pub(super) fn wayland_front() -> Front {
    let window = crate::wayland::compositor()
        .and_then(|compositor| compositor.focused_window().ok())
        .flatten();
    match window {
        Some(window) if window.nimble => Front::Nimble,
        Some(window) => Front::App(window.id),
        None => Front::Unknown,
    }
}

fn wayland_app_loses_its_selection(front: Front) -> bool {
    let Front::App(id) = front else {
        return false;
    };
    crate::wayland::compositor()
        .and_then(|compositor| compositor.windows().ok())
        .and_then(|windows| windows.into_iter().find(|window| window.id == id))
        .and_then(|window| u32::try_from(window.pid).ok())
        .is_some_and(super::selection::loses_its_selection)
}

pub(super) fn front() -> Front {
    if Keys::here() == Keys::X11 {
        super::x11::Clipboard::connect(Keys::X11)
            .map_or(Front::Unknown, |mut clipboard| clipboard.front())
    } else {
        wayland_front()
    }
}

const NO_KEYS: &str = "This desktop doesn't let Nimble press keys.";

pub(super) fn let_others_read(clipboard: &mut impl Watched) {
    Readers::here().let_read(clipboard).remember();
}

pub(super) trait Content: Watched {
    fn serving(&self) -> bool;
    fn learn(&mut self) {}
}

pub(super) fn readable(source: &impl AsFd, limit: Duration) -> bool {
    let mut poll = libc::pollfd {
        fd: source.as_fd().as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let limit = i32::try_from(limit.as_millis()).unwrap_or(i32::MAX).max(1);
    unsafe { libc::poll(&raw mut poll, 1, limit) > 0 }
}

type Reply = std::sync::mpsc::Sender<Result<Outcome, String>>;

fn serve(work: impl FnOnce(&Reply) + Send + 'static) -> Result<Outcome, String> {
    let (reply, outcome) = std::sync::mpsc::channel();
    std::thread::spawn(move || work(&reply));
    outcome
        .recv()
        .unwrap_or_else(|_| Err("Nimble couldn't use the clipboard.".into()))
}

static TURN: AtomicUsize = AtomicUsize::new(0);

fn work(mut clipboard: impl Content, snippet: &Prepared, start: Start, reply: &Reply) {
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    let outcome = run(&mut clipboard, snippet, false, start);
    let done = outcome.is_err();
    let nobody_pasted = outcome == Ok(Outcome::Copied);
    let given_back = outcome == Ok(Outcome::Pasted) && clipboard.serving();
    let _ = reply.send(outcome);
    if given_back {
        let seen = last_read_of_the_clipboard_given_back(&mut clipboard);
        if TURN.load(SeqCst) == turn {
            if let Some(seen) = seen {
                Readers::here().or_later(seen).remember();
            }
            clipboard.learn();
        }
    } else if nobody_pasted {
        clipboard.learn();
    }
    while !done && clipboard.serving() {
        clipboard.pump(SERVE_EVERY);
    }
}

const NO_READING: &str = "This desktop doesn't let Nimble read the clipboard.";
const UPDATE_EXTENSION: &str = "Update Nimble's GNOME extension in Settings → Permissions, then sign out and in again to use snippets.";

fn copy_only(keys: Keys, snippet: &Prepared) -> Result<Outcome, String> {
    if keys != Keys::Gnome {
        return Err("This desktop doesn't let Nimble copy the snippet.".into());
    }
    let shell = crate::gnome::client::Shell::shared()?;
    let by_shell =
        filled(snippet, || Err(NO_READING.into())).and_then(|placed| shell.copy_text(&placed.text));
    copied(by_shell, || shell.version())
}

fn copied(
    by_shell: Result<(), String>,
    running: impl FnOnce() -> Result<(u32, u32), String>,
) -> Result<Outcome, String> {
    by_shell
        .map(|()| Outcome::Copied)
        .map_err(|error| match running() {
            Ok((_, version)) if version < crate::gnome::SNIPPETS_VERSION => UPDATE_EXTENSION.into(),
            Ok(_) => error,
            Err(_) => crate::gnome::EXTENSION_OFF.into(),
        })
}

pub(super) fn paste(snippet: Prepared, mut start: Start) -> Result<Outcome, String> {
    let here = Keys::here();
    let helper = crate::leader::input::helper_connected();
    let keys = match here.after(start.menu_was_open, helper, || {
        crate::wayland::compositor().is_some_and(|compositor| compositor.mixes_in_held_modifiers())
    }) {
        Safe::With(keys) => keys,
        Safe::CopyOnly => {
            start.held = true;
            here
        }
    };
    let locks_to_give_back =
        here == Keys::Virtual && keys == Keys::Helper && super::keyboard::get_ready().is_ok();
    let keeps_selection = keys != Keys::X11 && wayland_app_loses_its_selection(start.front);
    let outcome = serve(move |reply| {
        if keys != Keys::X11
            && let Some(clipboard) = super::wayland::Clipboard::connect(keys, keeps_selection)
        {
            return work(clipboard, &snippet, start, reply);
        }
        match super::x11::Clipboard::connect(keys) {
            Ok(clipboard) => work(
                clipboard
                    .away_from_hyper(start.left_shift_is_hyper)
                    .keeping_selection(keeps_selection)
                    .for_app(start.front),
                &snippet,
                start,
                reply,
            ),
            Err(_) if keys != Keys::X11 => {
                let _ = reply.send(copy_only(keys, &snippet));
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    });
    if locks_to_give_back {
        let _ = super::keyboard::press(super::keyboard::Keyboard::give_back_locks);
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_s_own_modifiers_never_reach_the_paste() {
        let keys = Keys::Virtual;
        assert_eq!(keys.after(true, false, || true), Safe::With(keys));
        assert_eq!(keys.after(false, false, || false), Safe::With(keys));
        assert_eq!(keys.after(false, true, || true), Safe::With(Keys::Helper));
        assert_eq!(keys.after(false, false, || true), Safe::CopyOnly);
        for waits in [Keys::X11, Keys::Gnome, Keys::Helper] {
            assert_eq!(waits.after(false, false, || true), Safe::With(waits));
        }
    }

    #[test]
    fn a_snippet_is_called_copied_only_when_the_extension_copied_it() {
        let failed = || Err("no answer".to_owned());
        assert_eq!(copied(Ok(()), || Ok((1, 6))), Ok(Outcome::Copied));
        assert_eq!(
            copied(failed(), || Ok((1, 5))),
            Err(UPDATE_EXTENSION.into())
        );
        assert_eq!(copied(failed(), || Ok((1, 6))), Err("no answer".into()));
        assert_eq!(
            copied(failed(), || Err("off".into())),
            Err(crate::gnome::EXTENSION_OFF.into())
        );
    }
}
