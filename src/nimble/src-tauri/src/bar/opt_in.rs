use std::sync::{
    Mutex, MutexGuard,
    mpsc::{self, Receiver, RecvTimeoutError, Sender},
};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{Display, layout::Layout, panels::PanelId, registry, widgets};

const SETTLE: Duration = Duration::from_millis(50);

pub(super) fn shows(display: &Display, id: &str) -> bool {
    display.layout != Layout::NotchTab.name()
        && display
            .widgets
            .iter()
            .any(|widget| widget.id == id && widget.enabled)
}

pub(super) fn check_panel(display: &Display, panel: PanelId) -> Result<(), String> {
    match widgets::by_panel(panel) {
        Some(widget) if widget.opt_in && !shows(display, widget.id) => Err(show_first(widget)),
        _ => Ok(()),
    }
}

pub(super) fn show_first(widget: widgets::Widget) -> String {
    format!("Show the {} widget on the Widgets page first.", widget.name)
}

pub(super) fn watched() -> impl Iterator<Item = (PanelId, &'static str)> {
    widgets::watched()
}

pub(super) fn reading_event(widget: &str, label: &str) -> String {
    format!("bar://{widget}-reading/{label}")
}

pub(super) fn again_event(widget: &str, label: &str) -> String {
    format!("{}/again", reading_event(widget, label))
}

pub(super) fn emit<T: Clone + Serialize>(
    app: &AppHandle,
    widget: &str,
    panel: PanelId,
    payload: &T,
) {
    for (label, _) in registry::widget_targets(app, widget, panel) {
        let event = reading_event(widget, &label);
        let _ = app.emit_to(&label, &event, payload);
    }
}

pub(super) fn require_bar(window: &WebviewWindow) -> Result<(), String> {
    if window.label().starts_with("bar-") {
        Ok(())
    } else {
        Err("This window has no Workspace bar.".into())
    }
}

pub(super) fn require_panel(
    window: &WebviewWindow,
    panel: PanelId,
    action: &str,
) -> Result<(), String> {
    if registry::has_detail(window.app_handle(), window.label(), panel) {
        Ok(())
    } else {
        let name = widgets::by_panel(panel).map_or("widget", |widget| widget.name);
        Err(format!("Open the {name} panel to {action}."))
    }
}

pub(super) fn follow<R, S>(
    app: &AppHandle,
    widget: &str,
    description: &str,
    wanted: Wanted,
    start: impl FnOnce(AppHandle, Changed) -> S + Send + 'static,
    publish: impl Fn(&AppHandle, Option<&R>) + Send + 'static,
) where
    R: Clone + PartialEq + Send + Sync + 'static,
    S: Source<Reading = R>,
{
    let Some(watch) = app.try_state::<Watch<R>>() else {
        return;
    };
    let Some(worker) = watch.follow(wanted) else {
        return;
    };
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("bar-{widget}"))
        .spawn(move || {
            let watch = handle.state::<Watch<R>>();
            watch.run(
                worker,
                |changed| start(handle.clone(), changed),
                |before| publish(&handle, before),
            );
        });
    if let Err(error) = spawned {
        eprintln!("Could not {description} for the Workspace bar: {error}");
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Wanted {
    pub shown: bool,
    pub detail: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    Change,
    Tick,
}

pub(super) trait Source: Sized {
    type Reading: Clone + PartialEq;

    const DETAIL_EVERY: Duration;
    const IDLE_EVERY: Option<Duration>;

    fn read(&mut self, cause: Cause, detail: bool) -> Self::Reading;
}

enum Message {
    Changed,
    Follow,
    Stop,
}

#[derive(Clone)]
pub(super) struct Changed(Sender<Message>, u64);

impl Changed {
    pub fn notify(&self) {
        let _ = self.0.send(Message::Changed);
    }

    /// The session this worker reads for; a reading from an older one is dropped.
    pub fn generation(&self) -> u64 {
        self.1
    }
}

pub(super) struct Watch<R>(Mutex<State<R>>);

struct State<R> {
    revision: u64,
    generation: u64,
    wanted: Wanted,
    reading: Option<R>,
    worker: Option<Changed>,
}

impl<R> Default for Watch<R> {
    fn default() -> Self {
        Self(Mutex::new(State {
            revision: 0,
            generation: 0,
            wanted: Wanted::default(),
            reading: None,
            worker: None,
        }))
    }
}

pub(super) struct Worker {
    generation: u64,
    changed: Changed,
    messages: Receiver<Message>,
}

impl<R: Clone + PartialEq> Watch<R> {
    fn state(&self) -> MutexGuard<'_, State<R>> {
        self.0.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    pub fn follow(&self, wanted: Wanted) -> Option<Worker> {
        let mut state = self.state();
        if state.wanted == wanted {
            return None;
        }
        state.wanted = wanted;
        if !wanted.shown {
            state.generation += 1;
            state.revision += 1;
            state.reading = None;
            if let Some(worker) = state.worker.take() {
                let _ = worker.0.send(Message::Stop);
            }
            return None;
        }
        if let Some(worker) = &state.worker {
            let _ = worker.0.send(Message::Follow);
            return None;
        }
        let (sender, messages) = mpsc::channel();
        state.generation += 1;
        let changed = Changed(sender, state.generation);
        state.worker = Some(changed.clone());
        Some(Worker {
            generation: state.generation,
            changed,
            messages,
        })
    }

    pub fn current(&self) -> (u64, Option<R>) {
        let state = self.state();
        (state.revision, state.reading.clone())
    }

    pub fn poke(&self) {
        if let Some(worker) = &self.state().worker {
            worker.notify();
        }
    }

    pub fn poke_later_session(&self, generation: u64) {
        let state = self.state();
        if state.generation != generation
            && let Some(worker) = &state.worker
        {
            worker.notify();
        }
    }

    /// Shows an interim reading, unless the bar stopped showing the widget
    /// since `generation`'s worker started, even when it shows it again.
    pub fn show(&self, generation: u64, reading: R) -> bool {
        let mut state = self.state();
        if state.worker.is_none()
            || state.generation != generation
            || state.reading.as_ref() == Some(&reading)
        {
            return false;
        }
        state.revision += 1;
        state.reading = Some(reading);
        true
    }

    fn detail(&self, generation: u64) -> Option<bool> {
        let state = self.state();
        (state.generation == generation).then_some(state.wanted.detail)
    }

    fn keep(&self, generation: u64, reading: R) -> Option<Option<R>> {
        let mut state = self.state();
        if state.generation != generation || state.reading.as_ref() == Some(&reading) {
            return None;
        }
        state.revision += 1;
        Some(state.reading.replace(reading))
    }

    pub fn run<S: Source<Reading = R>>(
        &self,
        worker: Worker,
        start: impl FnOnce(Changed) -> S,
        publish: impl Fn(Option<&R>),
    ) {
        let Worker {
            generation,
            changed,
            messages,
        } = worker;
        let mut source = start(changed);
        let mut cause = Cause::Change;
        while let Some(detail) = self.detail(generation) {
            let reading = source.read(cause, detail);
            if let Some(before) = self.keep(generation, reading) {
                publish(before.as_ref());
            }
            let wait = if detail {
                Some(S::DETAIL_EVERY)
            } else {
                S::IDLE_EVERY
            };
            let Some(next) = next_cause(&messages, wait) else {
                return;
            };
            cause = next;
        }
    }
}

fn next_cause(messages: &Receiver<Message>, wait: Option<Duration>) -> Option<Cause> {
    let first = match wait {
        Some(wait) => match messages.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => return Some(Cause::Tick),
            received => received.ok()?,
        },
        None => messages.recv().ok()?,
    };
    match first {
        Message::Stop => return None,
        Message::Follow => return Some(Cause::Change),
        Message::Changed => std::thread::sleep(SETTLE),
    }
    while let Ok(message) = messages.try_recv() {
        if matches!(message, Message::Stop) {
            return None;
        }
    }
    Some(Cause::Change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::{registry::test_panel, settings::WidgetSetting};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    const SHOWN: Wanted = Wanted {
        shown: true,
        detail: false,
    };
    const OPEN: Wanted = Wanted {
        shown: true,
        detail: true,
    };

    struct Counter(Arc<AtomicUsize>);

    impl Source for Counter {
        type Reading = (usize, bool);

        const DETAIL_EVERY: Duration = Duration::from_millis(5);
        const IDLE_EVERY: Option<Duration> = None;

        fn read(&mut self, _: Cause, detail: bool) -> Self::Reading {
            (self.0.fetch_add(1, Ordering::SeqCst) + 1, detail)
        }
    }

    #[test]
    fn a_widget_nobody_added_stays_hidden_and_its_panel_says_where_to_add_it() {
        let (_, panel) = test_panel("a", true, 32);
        let mut display = panel.display;
        assert!(!shows(&display, "network"));
        assert_eq!(
            check_panel(&display, PanelId::Network),
            Err("Show the Network widget on the Widgets page first.".into())
        );
        assert_eq!(check_panel(&display, PanelId::Cpu), Ok(()));
        display.widgets.push(WidgetSetting {
            id: "network".into(),
            enabled: true,
            zone: None,
        });
        assert!(shows(&display, "network"));
        assert_eq!(check_panel(&display, PanelId::Network), Ok(()));
        display.layout = Layout::NotchTab.name();
        display.shape = None;
        assert!(!shows(&display, "network"), "a Workspace tab draws none");
    }

    #[test]
    fn a_hidden_widget_starts_no_work_and_forgets_its_reading() {
        let watch = Watch::<u8>::default();
        assert!(watch.follow(Wanted::default()).is_none());
        let worker = watch.follow(SHOWN).expect("the first bar starts it");
        assert!(watch.follow(SHOWN).is_none(), "a second bar shares it");
        assert!(watch.keep(worker.generation, 7).is_some());
        assert!(watch.keep(worker.generation, 7).is_none(), "no change");
        assert_eq!(watch.current().1, Some(7));
        assert!(watch.follow(Wanted::default()).is_none());
        assert_eq!(watch.current().1, None);
        assert!(
            watch.keep(worker.generation, 8).is_none(),
            "a reading that finishes after the widget goes is dropped"
        );
        assert_eq!(next_cause(&worker.messages, None), None);
    }

    #[test]
    fn reads_on_changes_ticks_only_with_a_panel_open_and_stops_when_hidden() {
        let watch = Arc::new(Watch::default());
        let reads = Arc::new(AtomicUsize::new(0));
        let (published, seen) = mpsc::channel();
        let worker = watch.follow(SHOWN).unwrap();
        let thread = std::thread::spawn({
            let (watch, reads) = (Arc::clone(&watch), Arc::clone(&reads));
            move || {
                watch.run(
                    worker,
                    |_| Counter(reads),
                    |_| published.send(watch.current().1.unwrap()).unwrap(),
                );
            }
        });
        let next = || seen.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(next(), (1, false));
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(reads.load(Ordering::SeqCst), 1, "nothing polls at rest");
        watch.poke();
        assert_eq!(next(), (2, false));
        watch.follow(OPEN);
        assert_eq!(next(), (3, true));
        assert_eq!(next(), (4, true), "an open panel keeps reading");
        watch.follow(Wanted::default());
        thread.join().unwrap();
        let stopped = reads.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(reads.load(Ordering::SeqCst), stopped);
    }

    #[test]
    fn an_interim_reading_gets_its_own_revision_only_while_watched() {
        let watch = Watch::<u8>::default();
        assert!(!watch.show(0, 1), "nothing watches it");
        let worker = watch.follow(SHOWN).unwrap();
        let (before, _) = watch.current();
        assert!(watch.show(worker.generation, 1));
        assert_eq!(watch.current(), (before + 1, Some(1)));
        assert!(!watch.show(worker.generation, 1), "no change");
        assert!(
            watch.keep(worker.generation, 2).is_some(),
            "the result follows"
        );
        assert_eq!(watch.current(), (before + 2, Some(2)));
    }

    #[test]
    fn a_reading_started_before_the_bar_hid_stays_out_of_the_next_session() {
        let watch = Watch::<u8>::default();
        let old = watch.follow(SHOWN).unwrap();
        assert_eq!(old.changed.generation(), old.generation);
        watch.follow(Wanted::default());
        let new = watch.follow(SHOWN).unwrap();
        let (before, _) = watch.current();
        assert!(!watch.show(old.generation, 1), "the old check is dropped");
        assert_eq!(watch.current(), (before, None));
        assert!(watch.show(new.changed.generation(), 2));
    }

    #[test]
    fn a_burst_of_changes_becomes_one_read() {
        let (sender, messages) = mpsc::channel();
        for _ in 0..4 {
            sender.send(Message::Changed).unwrap();
        }
        assert_eq!(next_cause(&messages, None), Some(Cause::Change));
        assert_eq!(
            next_cause(&messages, Some(Duration::ZERO)),
            Some(Cause::Tick)
        );
    }
}
