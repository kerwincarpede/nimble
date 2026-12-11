//! The session bus connection to the extension. Nimble owns [`OWNER`] on this
//! connection; the extension refuses callers that do not own it.

use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};

use futures_util::StreamExt;
use serde::{Serialize, de::DeserializeOwned};
use tokio::runtime::Runtime;
use zbus::Connection;

use super::{Display, INTERFACE, OWNER, PATH, SHELL, Window, parse_displays, parse_windows};
use crate::tiling::{Rect, WindowId};

/// A change the extension reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    WindowsChanged,
    DisplaysChanged,
    FocusChanged(WindowId),
    /// The screen was unlocked; Nimble puts the current layout back.
    Unlocked,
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

/// Reads the extension's replies. zbus's blocking API shares one runtime with
/// every other user in the process, and `nimble --leader` arrives on it: the
/// single-instance plugin calls Nimble from a worker there. Were the extension
/// on it too, a Leader Cut could wait on the very thread that reads its reply,
/// and Nimble would stop for good.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("nimble-gnome")
        .enable_all()
        .build()
        .expect("the GNOME extension's runtime starts")
});

/// Waits for `work` on the extension's runtime. It waits on a thread of its
/// own, as tokio refuses to block a thread already inside an async runtime and
/// Nimble's callers may be async commands or D-Bus callbacks.
fn wait<F>(work: F) -> F::Output
where
    F: Future + Send,
    F::Output: Send,
{
    std::thread::scope(|scope| {
        scope
            .spawn(|| RUNTIME.block_on(work))
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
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

/// What the GNOME backend needs from the extension, so tests can use a fake.
pub trait Extension: Send + Sync {
    fn displays(&self) -> Result<Vec<Display>, String>;
    fn windows(&self) -> Result<Vec<Window>, String>;
    fn focused(&self) -> Result<WindowId, String>;
    fn pointer(&self) -> Result<(i32, i32), String>;
    fn button_held(&self) -> Result<bool, String>;
    fn locked(&self) -> Result<bool, String>;
    fn move_window(&self, id: WindowId, frame: Rect) -> Result<(), String>;
    fn focus(&self, id: WindowId) -> Result<(), String>;
    fn raise(&self, id: WindowId) -> Result<(), String>;
    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String>;
    fn close(&self, id: WindowId) -> Result<(), String>;
    /// Minimises a window for the user without marking it hidden by Nimble.
    fn hide_for_user(&self, id: WindowId) -> Result<(), String>;
    /// The start time of a process, which tells a recovered window from a
    /// new one that reused its process id.
    fn process_start(&self, pid: i32) -> Option<u64> {
        super::stat_start(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
    }
}

impl Extension for Shell {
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
    fn locked(&self) -> Result<bool, String> {
        Shell::locked(self)
    }
    fn move_window(&self, id: WindowId, frame: Rect) -> Result<(), String> {
        Shell::move_window(self, id, frame)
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
    fn a_busy_zbus_runtime_does_not_hold_up_the_extension() {
        // `nimble --leader` runs on a worker of zbus's shared runtime. Wait for
        // the extension from more tasks there than it has workers.
        let (done, finished) = std::sync::mpsc::channel();
        let tasks = 2 * std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::spawn(move || {
            zbus::block_on(async move {
                for _ in 0..tasks {
                    let done = done.clone();
                    tokio::spawn(async move {
                        // Like a call's timeout, the timer starts where it is awaited.
                        wait(async {
                            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        });
                        let _ = done.send(());
                    });
                }
            });
        });
        for _ in 0..tasks {
            finished
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("the extension's reply waited for a busy zbus worker");
        }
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
