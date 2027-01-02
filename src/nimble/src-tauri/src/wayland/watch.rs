use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use tauri::AppHandle;

use super::{Compositor, Event, Refusal, Session, model::Window};
use crate::{
    highlight::{self, Focused, x11::Drag},
    tiling::x11::Quiet,
};

const RECONNECT: Duration = Duration::from_secs(1);
const SLOWEST_RECONNECT: Duration = Duration::from_secs(5);
const ASLEEP: Duration = Duration::from_millis(500);
const WATCHING: Duration = Duration::from_millis(100);
const FOLLOWING: Duration = Duration::from_millis(16);
const FOLLOW_FOR: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Signal {
    Changed(Event),
    Lost,
}

pub(crate) fn start(app: &AppHandle) {
    match super::session() {
        None => {}
        Some(Session::Gnome) => crate::gnome::start(),
        Some(_) => {
            let app = app.clone();
            let _ = thread::Builder::new()
                .name("nimble-wayland-events".into())
                .spawn(move || connect(&app));
        }
    }
}

fn connect(app: &AppHandle) {
    let compositor = loop {
        match super::reconnect() {
            Some(Ok(found)) => break found,
            Some(Err(Refusal::Unreachable(_))) => thread::sleep(RECONNECT),
            Some(Err(Refusal::Unsupported(reason))) => {
                eprintln!("{reason}");
                return;
            }
            None => return,
        }
    };
    let (send, receive) = mpsc::channel();
    let watched = compositor.clone();
    let app = app.clone();
    let _ = thread::Builder::new()
        .name("nimble-wayland-watch".into())
        .spawn(move || Watcher::new(app, watched).run(&receive));
    follow(compositor.as_ref(), &send, thread::sleep);
}

fn follow(compositor: &dyn Compositor, send: &Sender<Signal>, pause: impl Fn(Duration)) {
    let mut wait = RECONNECT;
    let mut reported = false;
    loop {
        let began = Instant::now();
        let ended = compositor.follow(&|event| {
            let _ = send.send(Signal::Changed(event));
        });
        if send.send(Signal::Lost).is_err() {
            return;
        }
        if began.elapsed() > SLOWEST_RECONNECT {
            wait = RECONNECT;
            reported = false;
        }
        if let Err(error) = ended
            && !reported
        {
            eprintln!("{error} Nimble is reconnecting.");
            reported = true;
        }
        pause(wait);
        wait = (wait * 2).min(SLOWEST_RECONNECT);
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Batch {
    wake: bool,
    moved: bool,
    read: bool,
    lost: bool,
}

impl Batch {
    fn note(&mut self, signal: Signal) {
        match signal {
            Signal::Lost => self.lost = true,
            Signal::Changed(event) => {
                self.lost = false;
                self.read = true;
                match event {
                    Event::Moved => self.moved = true,
                    Event::Windows | Event::Focus | Event::Displays => self.wake = true,
                }
            }
        }
    }
}

struct Watcher {
    app: AppHandle,
    compositor: Arc<dyn Compositor>,
    quiet: Quiet,
    drag: Drag,
    shown: Option<Focused>,
    changed: Option<Instant>,
    connected: bool,
    covers: bool,
    restacked: Option<Instant>,
}

impl Watcher {
    fn new(app: AppHandle, compositor: Arc<dyn Compositor>) -> Self {
        Self {
            app,
            compositor,
            quiet: Quiet::default(),
            drag: Drag::default(),
            shown: None,
            changed: None,
            connected: false,
            covers: false,
            restacked: None,
        }
    }

    fn run(mut self, receive: &Receiver<Signal>) {
        let mut used = false;
        let mut drawing = false;
        loop {
            let now = Instant::now();
            let polls = drawing && self.connected && !self.compositor.reports_moves();
            let wait = [
                self.quiet.wait(now),
                self.drag.due_in(now),
                self.covers.then(|| restack_in(self.restacked, now)),
            ]
            .into_iter()
            .flatten()
            .fold(pace(polls, self.changed, now), Duration::min);
            let mut batch = Batch::default();
            match receive.recv_timeout(wait) {
                Ok(signal) => {
                    batch.note(signal);
                    receive.try_iter().for_each(|signal| batch.note(signal));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if batch.lost {
                self.covers = false;
                self.connected = false;
                self.show(None);
            } else if batch.read {
                self.connected = true;
            }
            drawing = highlight::drawing();
            let uses = drawing || crate::bar::shows_front_app(&self.app);
            let woke = uses && !used;
            used = uses;
            if uses {
                self.compositor.want();
            }
            if self.connected && (batch.read || woke || polls) {
                self.read();
            }
            let due = self.covers && restack_in(self.restacked, Instant::now()).is_zero();
            let restack = self.connected && (batch.read || due);
            self.settle(batch);
            if restack {
                self.covers = self.compositor.keep_above_tiles().unwrap_or(false);
                self.restacked = Some(Instant::now());
            }
        }
    }

    fn settle(&mut self, batch: Batch) {
        let now = Instant::now();
        if batch.moved {
            self.quiet.note(now);
        }
        if let Some(dragging) = self.drag.tick(now) {
            highlight::report_drag(&self.app, dragging);
        }
        if self.quiet.due(now) || batch.wake {
            crate::manager::window_settled();
        }
    }

    fn read(&mut self) {
        let Ok(window) = self.compositor.focused_window() else {
            return;
        };
        crate::bar::report_front_app(&self.app, window.as_ref());
        self.show(window.as_ref().map(focused));
    }

    fn show(&mut self, next: Option<Focused>) {
        if next == self.shown {
            return;
        }
        let now = Instant::now();
        if moved(self.shown.as_ref(), next.as_ref()) {
            self.changed = Some(now);
            self.quiet.note(now);
            if let Some(dragging) = self.drag.moved(now) {
                highlight::report_drag(&self.app, dragging);
            }
        } else if let Some(dragging) = self.drag.reset() {
            highlight::report_drag(&self.app, dragging);
        }
        self.shown.clone_from(&next);
        highlight::report_frame(&self.app, next);
    }
}

fn pace(polls: bool, changed: Option<Instant>, now: Instant) -> Duration {
    if !polls {
        ASLEEP
    } else if changed.is_some_and(|at| now.duration_since(at) < FOLLOW_FOR) {
        FOLLOWING
    } else {
        WATCHING
    }
}

fn restack_in(last: Option<Instant>, now: Instant) -> Duration {
    last.map_or(Duration::ZERO, |last| {
        WATCHING.saturating_sub(now.duration_since(last))
    })
}

fn moved(before: Option<&Focused>, now: Option<&Focused>) -> bool {
    before
        .zip(now)
        .is_some_and(|(before, now)| before.window == now.window && before.rect != now.rect)
}

fn focused(window: &Window) -> Focused {
    Focused {
        rect: highlight::Rect {
            x: f64::from(window.frame.x),
            y: f64::from(window.frame.y),
            width: f64::from(window.frame.width),
            height: f64::from(window.frame.height),
        },
        app: window.app_name(),
        app_name: String::new(),
        title: window.title.clone(),
        full_screen: window.fullscreen,
        pid: u32::try_from(window.pid).unwrap_or_default(),
        window: window.id,
        corner_radius: None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::{
        tiling::{Move, WindowId},
        wayland::model::{Display, Frame},
    };

    #[derive(Default)]
    struct Dropping {
        connections: AtomicUsize,
    }

    impl Compositor for Dropping {
        fn session(&self) -> Session {
            Session::Sway
        }
        fn displays(&self) -> Result<Vec<Display>, String> {
            Ok(Vec::new())
        }
        fn windows(&self) -> Result<Vec<Window>, String> {
            Ok(Vec::new())
        }
        fn focused(&self) -> Result<WindowId, String> {
            Ok(0)
        }
        fn pointer(&self) -> Result<(i32, i32), String> {
            Ok((0, 0))
        }
        fn move_windows(&self, _: &[Move]) -> Result<(), String> {
            Ok(())
        }
        fn focus(&self, _: WindowId) -> Result<(), String> {
            Ok(())
        }
        fn raise(&self, _: WindowId) -> Result<(), String> {
            Ok(())
        }
        fn set_minimised(&self, _: WindowId, _: bool) -> Result<(), String> {
            Ok(())
        }
        fn hide_for_user(&self, _: WindowId) -> Result<(), String> {
            Ok(())
        }
        fn close(&self, _: WindowId) -> Result<(), String> {
            Ok(())
        }
        fn follow(&self, listener: &dyn Fn(Event)) -> Result<(), String> {
            self.connections.fetch_add(1, Ordering::SeqCst);
            listener(Event::Displays);
            Err("The connection closed.".into())
        }
    }

    #[test]
    fn a_window_over_a_tile_is_checked_at_the_slow_pace_even_while_the_focus_moves() {
        let now = Instant::now();
        assert_eq!(restack_in(None, now), Duration::ZERO);
        assert_eq!(restack_in(Some(now), now), WATCHING);
        assert_eq!(restack_in(Some(now), now + FOLLOWING), WATCHING - FOLLOWING);
        assert_eq!(restack_in(Some(now), now + WATCHING), Duration::ZERO);
    }

    #[test]
    fn a_dropped_connection_is_followed_again_with_growing_pauses() {
        let compositor = Dropping::default();
        let (send, receive) = mpsc::channel();
        let receive = std::sync::Mutex::new(Some(receive));
        let pauses = std::sync::Mutex::new(Vec::new());
        let heard = std::sync::Mutex::new(Vec::new());
        follow(&compositor, &send, |wait| {
            let mut pauses = pauses.lock().unwrap();
            pauses.push(wait.as_secs());
            let mut receive = receive.lock().unwrap();
            heard
                .lock()
                .unwrap()
                .extend(receive.as_ref().unwrap().try_iter());
            if pauses.len() == 4 {
                receive.take();
            }
        });
        assert_eq!(*pauses.lock().unwrap(), vec![1, 2, 4, 5]);
        assert_eq!(compositor.connections.load(Ordering::SeqCst), 5);
        assert_eq!(
            heard.lock().unwrap()[..3],
            [
                Signal::Changed(Event::Displays),
                Signal::Lost,
                Signal::Changed(Event::Displays)
            ]
        );
    }

    #[test]
    fn a_burst_of_events_becomes_one_batch() {
        let mut batch = Batch::default();
        batch.note(Signal::Changed(Event::Moved));
        assert_eq!(
            batch,
            Batch {
                moved: true,
                read: true,
                ..Batch::default()
            }
        );
        batch.note(Signal::Changed(Event::Focus));
        assert!(batch.wake && batch.moved);
        batch.note(Signal::Lost);
        assert!(batch.lost);
        batch.note(Signal::Changed(Event::Displays));
        assert!(!batch.lost);
    }

    #[test]
    fn frames_are_read_often_only_while_the_window_moves() {
        let now = Instant::now();
        assert_eq!(pace(false, Some(now), now), ASLEEP);
        assert_eq!(pace(true, None, now), WATCHING);
        assert_eq!(pace(true, Some(now), now), FOLLOWING);
        assert_eq!(pace(true, Some(now), now + FOLLOW_FOR), WATCHING);
    }

    #[test]
    fn only_the_same_window_changing_place_counts_as_a_move() {
        let window = |id, x| {
            focused(&Window {
                id,
                frame: Frame {
                    x,
                    y: 0,
                    width: 10,
                    height: 10,
                },
                ..Window::default()
            })
        };
        assert!(moved(Some(&window(1, 0)), Some(&window(1, 5))));
        assert!(!moved(Some(&window(1, 0)), Some(&window(1, 0))));
        assert!(!moved(Some(&window(1, 0)), Some(&window(2, 5))));
        assert!(!moved(None, Some(&window(2, 5))));
    }
}
