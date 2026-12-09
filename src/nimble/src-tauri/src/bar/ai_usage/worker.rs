use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Listener, Manager};

use super::providers::{self, Error, Reading};
use super::schedule::{Job, Schedule, Trigger};
use super::state::{Changes, State, Usage};
use super::{AiUsageSettings, Tracked, WIDGET};

const TICK: Duration = Duration::from_secs(60);
const CLOCK_HEADROOM: Duration = Duration::from_secs(60 * 60);

#[cfg(target_os = "macos")]
use crate::bar::macos as bars;

#[cfg(not(target_os = "macos"))]
mod bars {
    use super::{AppHandle, Changes};
    use crate::bar::panels::PanelId;

    pub(super) fn ai_usage_targets(_: &AppHandle, _: Changes) -> Vec<(String, bool)> {
        Vec::new()
    }

    pub(super) fn has_detail(_: &AppHandle, _: &str, _: PanelId) -> bool {
        false
    }
}

struct Shared {
    state: Mutex<State>,
    visible: AtomicBool,
    messages: Sender<Message>,
}

enum Message {
    Settings,
    Visible,
    Panel,
    Refresh,
    Reconnected(String),
    Checked(Job, Result<Reading, Error>),
}

fn clock() -> Instant {
    Instant::now() + CLOCK_HEADROOM
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
}

fn settings(app: &AppHandle) -> AiUsageSettings {
    app.state::<crate::runtime::RuntimeState>()
        .setting("aiUsage")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn shared(app: &AppHandle) -> Arc<Shared> {
    Arc::clone(&app.state::<Arc<Shared>>())
}

pub(in crate::bar) fn start(app: &AppHandle) {
    let (messages, inbox) = channel();
    let shared = Arc::new(Shared {
        state: Mutex::new(State::default()),
        visible: AtomicBool::new(false),
        messages: messages.clone(),
    });
    app.manage(Arc::clone(&shared));
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::runtime::touches_settings(payload["file"].as_str()) {
            let _ = messages.send(Message::Settings);
        }
    });
    let app = app.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("bar-ai-usage".into())
        .spawn(move || run(&app, &shared, &inbox))
    {
        eprintln!("Could not start the Workspace bar AI usage worker: {error}");
    }
}

fn run(app: &AppHandle, shared: &Shared, inbox: &Receiver<Message>) {
    let mut schedule = Schedule::default();
    let mut interval = Duration::ZERO;
    let mut accounts: Vec<Tracked> = Vec::new();
    let mut next_tick = clock() + TICK;
    let mut message = Ok(Message::Settings);
    shared
        .state
        .lock()
        .unwrap()
        .restore(load_saved(&saved_path(app)));
    loop {
        let now = clock();
        let unix = unix_now();
        let mut changes = Changes::default();
        let trigger = match message {
            Ok(Message::Settings) => {
                let settings = settings(app);
                accounts = settings.tracked();
                interval = Duration::from_secs(u64::from(settings.interval_minutes) * 60);
                schedule.configure(
                    &accounts
                        .iter()
                        .map(|account| (account.id.clone(), account.provider))
                        .collect::<Vec<_>>(),
                );
                let mut state = shared.state.lock().unwrap();
                changes.include(state.configure(&settings, unix));
                for account in &accounts {
                    let id = account.id.as_str();
                    if let Some(at) = state.checked_at(id)
                        && let Ok(age) = u64::try_from(unix - at)
                        && let Some(checked) = now.checked_sub(Duration::from_secs(age))
                    {
                        schedule.checked_before(id, checked);
                    }
                }
                drop(state);
                Trigger::Interval
            }
            Ok(Message::Panel) => Trigger::Panel,
            Ok(Message::Refresh) => Trigger::Refresh,
            Ok(Message::Reconnected(account)) => {
                schedule.forget(&account);
                changes.include(shared.state.lock().unwrap().reconnected(&account, unix));
                Trigger::Panel
            }
            Ok(Message::Checked(job, result)) => {
                let limited = matches!(result, Err(Error::RateLimited));
                let succeeded = result.is_ok();
                if schedule.finish(&job, limited, now) {
                    let retry = schedule.resting_until(&job.account).map(|until| {
                        unix + until.saturating_duration_since(now).as_secs().cast_signed()
                    });
                    let mut state = shared.state.lock().unwrap();
                    changes.include(state.checked(&job.account, result, unix));
                    changes.include(state.set_retry(&job.account, retry, unix));
                    if succeeded {
                        save(&saved_path(app), &state.saved());
                    }
                }
                Trigger::Interval
            }
            Ok(Message::Visible) | Err(RecvTimeoutError::Timeout) => Trigger::Interval,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let visible = shared.visible.load(Ordering::Relaxed);
        if visible && now >= next_tick {
            changes.include(shared.state.lock().unwrap().recompute(unix));
            next_tick = now + TICK;
        }
        for job in schedule.start(trigger, visible, interval, now) {
            let profile = accounts
                .iter()
                .find(|account| account.id == job.account)
                .and_then(|account| account.profile.clone());
            start_check(shared, job, profile);
        }
        changes.include(shared.state.lock().unwrap().set_running(schedule.running()));
        if changes.any() {
            deliver(app, changes);
        }
        message = if visible && !accounts.is_empty() {
            let deadline = schedule
                .next(interval, now)
                .map_or(next_tick, |at| at.min(next_tick));
            inbox.recv_timeout(deadline.saturating_duration_since(clock()))
        } else {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
    }
}

fn saved_path(app: &AppHandle) -> PathBuf {
    app.state::<crate::runtime::RuntimeState>()
        .data_folder()
        .join("ai-usage.json")
}

fn load_saved(path: &Path) -> super::model::Readings {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(path: &Path, readings: &super::model::Readings) {
    let temporary = path.with_extension("json.tmp");
    let Ok(bytes) = serde_json::to_vec(readings) else {
        return;
    };
    if std::fs::write(&temporary, bytes).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
}

const CHECK_LIMIT: Duration = Duration::from_secs(45);

fn wait_for_check(
    finished: &Receiver<Result<Reading, Error>>,
    limit: Duration,
) -> Result<Reading, Error> {
    match finished.recv_timeout(limit) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(Error::TimedOut),
        Err(RecvTimeoutError::Disconnected) => Err(Error::Unavailable),
    }
}

fn start_check(shared: &Shared, job: Job, profile: Option<PathBuf>) {
    let sender = shared.messages.clone();
    let failed = job.clone();
    if std::thread::Builder::new()
        .name(format!("bar-ai-{}", job.provider.id()))
        .spawn(move || {
            let (done, finished) = channel();
            let id = job.provider;
            let _ = std::thread::Builder::new()
                .name(format!("bar-ai-{}-check", id.id()))
                .spawn(move || {
                    let _ = done.send(providers::check(id, profile.as_deref()));
                });
            let result = wait_for_check(&finished, CHECK_LIMIT);
            let _ = sender.send(Message::Checked(job, result));
        })
        .is_err()
    {
        let _ = shared
            .messages
            .send(Message::Checked(failed, Err(Error::Unavailable)));
    }
}

fn deliver(app: &AppHandle, changes: Changes) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let targets = bars::ai_usage_targets(&handle, changes);
        if targets.is_empty() {
            return;
        }
        let shared = shared(&handle);
        let state = shared.state.lock().unwrap();
        for (label, detail) in targets {
            send(&handle, &label, &state.usage(detail));
        }
    });
}

fn send(app: &AppHandle, label: &str, usage: &Usage) {
    let event = format!("bar://ai-usage/{label}");
    let _ = app.emit_to(label, &event, usage);
}

pub(in crate::bar) fn set_visible(app: &AppHandle, visible: bool) {
    let shared = shared(app);
    if shared.visible.swap(visible, Ordering::Relaxed) != visible {
        let _ = shared.messages.send(Message::Visible);
    }
}

pub(in crate::bar) fn configured(app: &AppHandle) -> bool {
    !settings(app).tracked().is_empty()
}

pub(in crate::bar) fn shows_widget(display: &crate::bar::Display) -> bool {
    display.layout != crate::bar::layout::Layout::NotchTab.name()
        && display
            .widgets
            .iter()
            .any(|widget| widget.id == WIDGET && widget.enabled)
}

pub(in crate::bar) fn needs_catch_up(
    before: Option<&crate::bar::Display>,
    after: &crate::bar::Display,
) -> bool {
    before.is_none_or(|display| !shows_widget(display)) && shows_widget(after)
}

pub(super) fn current(app: &AppHandle, label: &str) -> Usage {
    let detail = bars::has_detail(app, label, crate::bar::panels::PanelId::AiUsage);
    shared(app).state.lock().unwrap().usage(detail)
}

pub(super) fn current_with_providers(app: &AppHandle) -> Usage {
    shared(app).state.lock().unwrap().usage(true)
}

pub(in crate::bar) fn send_current(app: &AppHandle, label: &str) {
    send(app, label, &current(app, label));
}

pub(in crate::bar) fn catch_up_panel(app: &AppHandle, label: &str) {
    send_current(app, label);
    let _ = shared(app).messages.send(Message::Panel);
}

/// Checks an account again right after the user reconnects it, and stops
/// asking for sign-in in the meantime.
pub(super) fn reconnected(app: &AppHandle, account: &str) {
    if let Some(shared) = app.try_state::<Arc<Shared>>() {
        let _ = shared
            .messages
            .send(Message::Reconnected(account.to_owned()));
    }
}

pub(super) fn refresh(app: &AppHandle) -> Result<(), String> {
    shared(app)
        .messages
        .send(Message::Refresh)
        .map_err(|_| "Could not start the AI usage check.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::ai_usage::ProviderId;
    use crate::bar::ai_usage::model::{Limit, Provider, Readings};

    #[test]
    fn readings_are_replaced_on_disk_and_loaded_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ai-usage.json");
        assert!(load_saved(&path).is_empty());
        for remaining in [80.0, 35.0] {
            let provider = Provider {
                checked_at: Some(1000),
                limits: vec![Limit {
                    name: "Weekly".into(),
                    group: None,
                    remaining,
                    resets_at: Some(2000),
                    window_seconds: None,
                }],
                ..Provider::default()
            };
            let readings = Readings::from([("claude".to_owned(), provider)]);
            save(&path, &readings);
            assert_eq!(load_saved(&path), readings);
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_recent_check_is_remembered_even_just_after_the_computer_starts() {
        assert!(clock().checked_sub(Duration::from_secs(30 * 60)).is_some());
    }

    #[test]
    fn a_check_that_never_answers_times_out_and_frees_its_provider() {
        let (_hung, finished) = channel::<Result<Reading, Error>>();
        let result = wait_for_check(&finished, Duration::from_millis(10));
        assert!(matches!(result, Err(Error::TimedOut)));

        let mut schedule = Schedule::default();
        schedule.configure(&[("claude".to_owned(), ProviderId::Claude)]);
        let now = Instant::now();
        let jobs = schedule.start(Trigger::Refresh, true, Duration::from_secs(300), now);
        assert_eq!(jobs.len(), 1);
        assert!(schedule.running());
        assert!(schedule.finish(&jobs[0], false, now));
        assert!(!schedule.running());
    }

    #[test]
    fn a_check_that_vanishes_is_unavailable_and_an_answer_passes_through() {
        let (gone, finished) = channel::<Result<Reading, Error>>();
        drop(gone);
        assert!(matches!(
            wait_for_check(&finished, Duration::from_secs(1)),
            Err(Error::Unavailable)
        ));
        let (answer, finished) = channel::<Result<Reading, Error>>();
        answer.send(Err(Error::SignIn)).unwrap();
        assert!(matches!(
            wait_for_check(&finished, Duration::from_secs(1)),
            Err(Error::SignIn)
        ));
    }
}
