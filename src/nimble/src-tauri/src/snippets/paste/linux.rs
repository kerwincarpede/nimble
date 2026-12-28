use std::os::fd::{AsFd, AsRawFd};
use std::time::Duration;

use super::{Outcome, System, run};
use crate::snippets::text::Placed;
use crate::wayland::Session;

pub(super) const HINT: &str = "x-kde-passwordManagerHint";
pub(super) const TEXT_TYPES: [&str; 4] =
    ["text/plain;charset=utf-8", "text/plain", "STRING", "TEXT"];
const SERVE_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keys {
    X11,
    Gnome,
    Helper,
    Virtual,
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

    pub(super) fn paste(self) -> Result<(), String> {
        match self {
            Self::Gnome => crate::gnome::client::Shell::shared()?.paste_keys(),
            Self::Helper => crate::leader::input::helper_keys(crate::keyd::protocol::Keys::Paste),
            Self::X11 | Self::Virtual => Err(NO_KEYS.into()),
        }
    }

    pub(super) fn left(self, count: usize) -> Result<(), String> {
        let count = u32::try_from(count).map_err(|error| error.to_string())?;
        match self {
            Self::Gnome => crate::gnome::client::Shell::shared()?.left_keys(count),
            Self::Helper => {
                crate::leader::input::helper_keys(crate::keyd::protocol::Keys::Left { count })
            }
            Self::X11 | Self::Virtual => Err(NO_KEYS.into()),
        }
    }
}

const NO_KEYS: &str = "This desktop doesn't let Nimble press keys.";

pub(super) trait Content: System {
    fn serving(&self) -> bool;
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

fn serve(
    connect: impl FnOnce() -> Result<Box<dyn FnOnce(&Reply)>, String> + Send + 'static,
) -> Result<Outcome, String> {
    let (reply, outcome) = std::sync::mpsc::channel();
    std::thread::spawn(move || match connect() {
        Ok(work) => work(&reply),
        Err(error) => {
            let _ = reply.send(Err(error));
        }
    });
    outcome
        .recv()
        .unwrap_or_else(|_| Err("Nimble couldn't use the clipboard.".into()))
}

type Reply = std::sync::mpsc::Sender<Result<Outcome, String>>;

fn work(mut clipboard: impl Content + 'static, placed: Placed) -> Box<dyn FnOnce(&Reply)> {
    Box::new(move |reply| {
        let outcome = run(&mut clipboard, &placed, false);
        let done = outcome.is_err();
        let _ = reply.send(outcome);
        while !done && clipboard.serving() {
            clipboard.pump(SERVE_EVERY);
        }
    })
}

pub(super) fn paste(placed: Placed) -> Result<Outcome, String> {
    let keys = Keys::here();
    serve(move || {
        if keys != Keys::X11
            && let Some(clipboard) = super::wayland::Clipboard::connect(keys)
        {
            return Ok(work(clipboard, placed));
        }
        super::x11::Clipboard::connect(keys).map(|clipboard| work(clipboard, placed))
    })
}
