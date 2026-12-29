//! The session bus connection to the extension. Nimble owns [`OWNER`] on this
//! connection; the extension refuses callers that do not own it.

use std::sync::{Arc, Mutex};

use futures_util::StreamExt;
use serde::{Serialize, de::DeserializeOwned};
use zbus::Connection;

use super::{INTERFACE, OWNER, PATH, SHELL, parse_displays, parse_windows};
use crate::tiling::{Move, Rect, WindowId};
use crate::wayland::{
    Compositor, Session,
    model::{Display, Window},
    runtime::{RUNTIME, wait},
};

/// A change the extension reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    WindowsChanged,
    DisplaysChanged,
    FocusChanged(WindowId),
    /// The screen was unlocked; Nimble puts the current layout back.
    Unlocked,
    ExtensionChanged,
}

pub(super) fn sign_out() -> Result<(), String> {
    const ASK_FIRST: u32 = 0;
    wait(async {
        zbus::connection::Builder::session()?
            .method_timeout(CALL_TIMEOUT)
            .build()
            .await?
            .call_method(
                Some("org.gnome.SessionManager"),
                "/org/gnome/SessionManager",
                Some("org.gnome.SessionManager"),
                "Logout",
                &(ASK_FIRST,),
            )
            .await
    })
    .map(drop)
    .map_err(|error| format!("Could not open the sign-out window. {error}"))
}

impl Event {
    pub fn from_signal(member: &str, focus: impl FnOnce() -> WindowId) -> Option<Self> {
        match member {
            "WindowsChanged" => Some(Self::WindowsChanged),
            "DisplaysChanged" => Some(Self::DisplaysChanged),
            "FocusChanged" => Some(Self::FocusChanged(focus())),
            "Unlocked" => Some(Self::Unlocked),
            _ => None,
        }
    }
}

/// How long Nimble waits for the extension, which answers at once.
const CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// Runs `listener` for every event on a thread of its own, while this thread
/// keeps taking events from `source` whatever the listener does.
///
/// zbus holds every message on the connection, method replies included,
/// while a signal stream's queue is full. Following the signals on the same
/// thread as the listener would let one slow listener stop every reply to
/// Nimble, and with it any caller holding a lock, such as the manager.
pub(crate) fn forward<I>(source: I, listener: impl Fn(Event) + Send + 'static)
where
    I: IntoIterator<Item = Event>,
{
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for event in receive {
            listener(event);
        }
    });
    for event in source {
        if send.send(event).is_err() {
            return;
        }
    }
}

#[derive(Clone)]
pub struct Shell {
    connection: Connection,
}

static SHARED: Mutex<Option<Arc<Shell>>> = Mutex::new(None);

impl Shell {
    /// The one connection that owns Nimble's bus name, opened on first use.
    pub fn shared() -> Result<Arc<Self>, String> {
        let mut shared = SHARED.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(shell) = shared.as_ref() {
            return Ok(shell.clone());
        }
        let connection = wait(async {
            let unreachable = |error| format!("Could not reach the session bus. {error}");
            // A reply that never comes must not hold Nimble's locks for good.
            let connection = zbus::connection::Builder::session()
                .map_err(unreachable)?
                .method_timeout(CALL_TIMEOUT)
                .build()
                .await
                .map_err(unreachable)?;
            connection
                .request_name(OWNER)
                .await
                .map_err(|error| format!("Another program owns {OWNER}. {error}"))?;
            Ok::<_, String>(connection)
        })?;
        let shell = Arc::new(Self { connection });
        *shared = Some(shell.clone());
        Ok(shell)
    }

    fn call<B, R>(&self, method: &str, body: &B) -> Result<R, String>
    where
        B: Serialize + zbus::zvariant::DynamicType + Sync,
        R: DeserializeOwned + zbus::zvariant::Type,
    {
        let reply = wait(self.connection.call_method(
            Some(SHELL),
            PATH,
            Some(INTERFACE),
            method,
            body,
        ))
        .map_err(|error| format!("Nimble's GNOME extension did not answer {method}. {error}"))?;
        reply.body().deserialize().map_err(|error| {
            format!("Nimble's GNOME extension sent an unreadable {method} reply. {error}")
        })
    }

    /// The extension's protocol and `metadata.json` version.
    pub fn version(&self) -> Result<(u32, u32), String> {
        self.call("Version", &())
    }

    pub fn protocol(&self) -> Result<u32, String> {
        Ok(self.version()?.0)
    }

    /// Calls `listener` from a background thread for every signal the
    /// extension sends Nimble.
    pub fn listen(&self, listener: impl Fn(Event) + Send + 'static) -> Result<(), String> {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(INTERFACE)
            .and_then(|rule| rule.path(PATH))
            .map_err(|error| error.to_string())?
            .build();
        let mut messages = wait(zbus::MessageStream::for_match_rule(
            rule,
            &self.connection,
            Some(64),
        ))
        .map_err(|error| format!("Could not follow GNOME's changes. {error}"))?;
        std::thread::spawn(move || {
            let messages = std::iter::from_fn(|| RUNTIME.block_on(messages.next()));
            let events = messages.flatten().filter_map(|message| {
                let header = message.header();
                let member = header.member()?;
                let focus = || message.body().deserialize::<WindowId>().unwrap_or(0);
                Event::from_signal(member.as_str(), focus)
            });
            forward(events, listener);
        });
        Ok(())
    }

    pub fn follow_extension(&self, changed: impl Fn() + Send + 'static) -> Result<(), String> {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.gnome.Shell.Extensions")
            .and_then(|rule| rule.member("ExtensionStateChanged"))
            .and_then(|rule| rule.arg(0, super::UUID))
            .map_err(|error| error.to_string())?
            .build();
        let mut messages = wait(zbus::MessageStream::for_match_rule(
            rule,
            &self.connection,
            Some(8),
        ))
        .map_err(|error| format!("Could not follow GNOME's extensions. {error}"))?;
        std::thread::spawn(move || {
            while RUNTIME.block_on(messages.next()).is_some() {
                changed();
            }
        });
        Ok(())
    }

    pub fn displays(&self) -> Result<Vec<Display>, String> {
        parse_displays(&self.call::<_, String>("Displays", &())?)
    }

    pub fn windows(&self) -> Result<Vec<Window>, String> {
        parse_windows(&self.call::<_, String>("Windows", &())?)
    }

    pub fn focused(&self) -> Result<WindowId, String> {
        self.call("Focused", &())
    }

    pub fn pointer(&self) -> Result<(i32, i32), String> {
        self.call("Pointer", &())
    }

    /// A mouse button is held. An extension from before Scrolling does not
    /// know this call; Nimble then acts as if none is.
    pub fn button_held(&self) -> Result<bool, String> {
        self.call("ButtonHeld", &())
    }

    pub fn move_pointer(&self, (x, y): (i32, i32)) -> Result<(), String> {
        self.call("MovePointer", &(x, y))
    }

    pub fn paste_keys(&self) -> Result<(), String> {
        self.call("PasteKeys", &())
    }

    pub fn copy_text(&self, text: &str) -> Result<(), String> {
        self.call("CopyText", &(text,))
    }

    pub fn left_keys(&self, count: u32) -> Result<(), String> {
        self.call("LeftKeys", &(count,))
    }

    /// The lock screen is up.
    pub fn locked(&self) -> Result<bool, String> {
        self.call("Locked", &())
    }

    pub fn move_window(&self, id: WindowId, frame: Rect) -> Result<(), String> {
        self.call("Move", &(id, frame.x, frame.y, frame.width, frame.height))
    }

    pub fn focus(&self, id: WindowId) -> Result<(), String> {
        self.call("Focus", &(id,))
    }

    pub fn raise(&self, id: WindowId) -> Result<(), String> {
        self.call("Raise", &(id,))
    }

    pub fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        self.call("SetMinimised", &(id, minimised))
    }

    /// Minimises a window for the user, as a Leader Cut does, without
    /// marking it as hidden by Nimble.
    pub fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
        self.call("HideForUser", &(id,))
    }

    pub fn close(&self, id: WindowId) -> Result<(), String> {
        self.call("Close", &(id,))
    }

    /// Places one of Nimble's own windows by title. `reserve` keeps maximised
    /// windows out of its space; `focusable` false hands focus straight back.
    pub fn place_surface(
        &self,
        title: &str,
        frame: Rect,
        reserve: bool,
        focusable: bool,
    ) -> Result<(), String> {
        self.call(
            "PlaceSurface",
            &(
                title,
                frame.x,
                frame.y,
                frame.width,
                frame.height,
                reserve,
                focusable,
            ),
        )
    }

    /// Places a Workspace bar by its window's title, now or when that window
    /// opens. `strip` is kept clear of other windows, and stays the bar's row
    /// while `frame` grows for an open panel. `keyboard` gives the bar the
    /// keyboard once; without it the previous window gets it back.
    pub fn place_bar(
        &self,
        title: &str,
        frame: Rect,
        strip: Option<Rect>,
        keyboard: bool,
    ) -> Result<(), String> {
        let parts = |rect: Rect| (rect.x, rect.y, rect.width, rect.height);
        let strip = parts(strip.unwrap_or_default());
        self.call("PlaceBar", &(title, parts(frame), strip, keyboard))
    }

    pub fn release_surface(&self, title: &str) -> Result<(), String> {
        self.call("ReleaseSurface", &(title,))
    }

    pub fn highlight(
        &self,
        frame: Option<Rect>,
        thickness: i32,
        radius: i32,
        colour: &str,
    ) -> Result<(), String> {
        let frame = frame.unwrap_or_default();
        self.call(
            "Highlight",
            &(
                frame != Rect::default(),
                frame.x,
                frame.y,
                frame.width,
                frame.height,
                thickness,
                radius,
                colour,
            ),
        )
    }

    /// Puts back every window the extension moved or minimised.
    pub fn restore(&self) -> Result<(), String> {
        self.call("Restore", &())
    }
}

impl Compositor for Shell {
    fn session(&self) -> Session {
        Session::Gnome
    }
    fn displays(&self) -> Result<Vec<Display>, String> {
        Shell::displays(self)
    }
    fn windows(&self) -> Result<Vec<Window>, String> {
        Shell::windows(self)
    }
    fn focused(&self) -> Result<WindowId, String> {
        Shell::focused(self)
    }
    fn pointer(&self) -> Result<(i32, i32), String> {
        Shell::pointer(self)
    }
    fn button_held(&self) -> Result<bool, String> {
        Shell::button_held(self)
    }
    fn pointer_moves(&self) -> Result<bool, String> {
        Ok(super::moves_pointer(self.version()?))
    }
    fn move_pointer(&self, at: (i32, i32)) -> Result<(), String> {
        Shell::move_pointer(self, at)
    }
    fn locked(&self) -> Result<bool, String> {
        Shell::locked(self)
    }
    fn move_windows(&self, moves: &[Move]) -> Result<(), String> {
        let mut result = Ok(());
        for change in moves {
            if let Err(error) = self.move_window(change.id, change.frame) {
                result = Err(error);
            }
        }
        result
    }
    fn focus(&self, id: WindowId) -> Result<(), String> {
        Shell::focus(self, id)
    }
    fn raise(&self, id: WindowId) -> Result<(), String> {
        Shell::raise(self, id)
    }
    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        Shell::set_minimised(self, id, minimised)
    }
    fn close(&self, id: WindowId) -> Result<(), String> {
        Shell::close(self, id)
    }
    fn hide_for_user(&self, id: WindowId) -> Result<(), String> {
        Shell::hide_for_user(self, id)
    }
    fn extension_version(&self) -> Result<(u32, u32), String> {
        self.version()
    }
    fn place_bar(
        &self,
        title: &str,
        frame: Rect,
        strip: Option<Rect>,
        keyboard: bool,
    ) -> Result<(), String> {
        Shell::place_bar(self, title, frame, strip, keyboard)
    }
    fn release_bar(&self, title: &str) -> Result<(), String> {
        self.release_surface(title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stuck_listener_does_not_stop_the_signal_reader() {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
            mpsc,
        };
        // The listener waits, as one waiting on the manager's lock would.
        let (release, stuck) = mpsc::channel::<()>();
        let stuck = Mutex::new(stuck);
        let read = Arc::new(AtomicUsize::new(0));
        let counted = read.clone();
        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            // Far more than zbus's 64-message queue.
            let source = (0..1000).map(move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
                Event::WindowsChanged
            });
            forward(source, move |_| {
                let _ = stuck.lock().unwrap().recv();
            });
            let _ = done.send(());
        });
        finished
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the reader stopped behind a stuck listener");
        assert_eq!(read.load(Ordering::SeqCst), 1000);
        drop(release);
    }

    #[test]
    fn signals_become_events() {
        assert_eq!(
            Event::from_signal("WindowsChanged", || 0),
            Some(Event::WindowsChanged)
        );
        assert_eq!(
            Event::from_signal("DisplaysChanged", || 0),
            Some(Event::DisplaysChanged)
        );
        assert_eq!(
            Event::from_signal("FocusChanged", || 7),
            Some(Event::FocusChanged(7))
        );
        assert_eq!(Event::from_signal("Unlocked", || 0), Some(Event::Unlocked));
        assert_eq!(Event::from_signal("Other", || 0), None);
    }
}
