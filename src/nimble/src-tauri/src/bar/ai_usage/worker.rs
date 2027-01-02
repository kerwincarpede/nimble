use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Listener, Manager};

use super::providers::{self, Error, Reading};
use super::schedule::{Job, Schedule, Trigger};
use super::state::{Changes, State, Usage};
use super::{AiUsageSettings, Tracked, WIDGET};

const TICK: Duration = Duration::from_secs(60);
const CLOCK_HEADROOM: Duration = Duration::from_secs(60 * 60);

use crate::bar::registry as bars;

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

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn elapsed_with_sleep() -> Duration {
    #[cfg(target_os = "linux")]
    const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;
    #[cfg(target_os = "macos")]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC_RAW;
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid timespec for the call to fill in.
    if unsafe { libc::clock_gettime(CLOCK, &raw mut time) } != 0 {
        return Duration::ZERO;
    }
    Duration::new(
        u64::try_from(time.tv_sec).unwrap_or_default(),
        u32::try_from(time.tv_nsec).unwrap_or_default(),
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn elapsed_with_sleep() -> Duration {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed()
}

pub(in crate::bar) fn clock() -> Instant {
    static START: LazyLock<(Instant, Duration)> =
        LazyLock::new(|| (Instant::now() + CLOCK_HEADROOM, elapsed_with_sleep()));
    let (start, at) = *START;
    start + elapsed_with_sleep().saturating_sub(at)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
}

pub(super) fn settings(app: &AppHandle) -> AiUsageSettings {
    app.state::<crate::runtime::RuntimeState>()
        .setting("aiUsage")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn shared(app: &AppHandle) -> Arc<Shared> {
    Arc::clone(&app.state::<Arc<Shared>>())
}

#[cfg(target_os = "linux")]
pub(super) fn started(app: &AppHandle) -> bool {
    app.try_state::<Arc<Shared>>().is_some()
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
                changes.include(apply_settings(
                    app,
                    shared,
                    &mut schedule,
                    (&mut accounts, &mut interval),
                    (now, unix),
                ));
                Some(Trigger::Interval)
            }
            Ok(Message::Panel) => Some(Trigger::Panel),
            Ok(Message::Refresh) => Some(Trigger::Refresh),
            Ok(Message::Reconnected(account)) => {
                // Read the settings again first, so the check uses the profile
                // the settings page just saved.
                changes.include(apply_settings(
                    app,
                    shared,
                    &mut schedule,
                    (&mut accounts, &mut interval),
                    (now, unix),
                ));
                changes.include(shared.state.lock().unwrap().reconnected(&account, unix));
                if let Some((job, profile)) =
                    reconnect_check(&mut schedule, &accounts, &account, now)
                {
                    start_check(shared, job, profile);
                }
                None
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
                    if succeeded || limited {
                        save(&saved_path(app), &state.saved());
                    }
                }
                Some(Trigger::Interval)
            }
            Ok(Message::Visible) | Err(RecvTimeoutError::Timeout) => Some(Trigger::Interval),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let visible = shared.visible.load(Ordering::Relaxed);
        if visible && now >= next_tick {
            changes.include(shared.state.lock().unwrap().recompute(unix));
            next_tick = now + TICK;
        }
        let jobs = trigger.map_or_else(Vec::new, |trigger| {
            schedule.start(trigger, visible, interval, now)
        });
        for job in jobs {
            let profile = profile_of(&accounts, &job.account);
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

fn apply_settings(
    app: &AppHandle,
    shared: &Shared,
    schedule: &mut Schedule,
    (accounts, interval): (&mut Vec<Tracked>, &mut Duration),
    (now, unix): (Instant, i64),
) -> Changes {
    let settings = settings(app);
    *accounts = tracked_on(
        app.state::<crate::runtime::RuntimeState>().data_folder(),
        &settings,
    );
    *interval = Duration::from_secs(u64::from(settings.interval_minutes) * 60);
    configure(
        schedule,
        &mut shared.state.lock().unwrap(),
        &settings,
        (now, unix),
    )
}

fn tracked_on(data: &Path, settings: &AiUsageSettings) -> Vec<Tracked> {
    let mut accounts = settings.tracked();
    for account in &mut accounts {
        if let Some(profile) = &mut account.profile {
            *profile = super::accounts::folder_of(data, profile);
        }
    }
    accounts
}

fn configure(
    schedule: &mut Schedule,
    state: &mut State,
    settings: &AiUsageSettings,
    (now, unix): (Instant, i64),
) -> Changes {
    let accounts = settings.tracked();
    schedule.configure(
        &accounts
            .iter()
            .map(|account| (account.id.clone(), account.provider))
            .collect::<Vec<_>>(),
    );
    let changes = state.configure(settings, unix);
    for account in &accounts {
        let id = account.id.as_str();
        if let Some(at) = state.checked_at(id)
            && let Ok(age) = u64::try_from(unix - at)
            && let Some(checked) = now.checked_sub(Duration::from_secs(age))
        {
            schedule.checked_before(id, checked);
        }
        if let Some(at) = state.retry_at(id)
            && let Ok(left @ 1..) = u64::try_from(at - unix)
        {
            schedule.rest_before(id, now, left);
        }
    }
    changes
}

fn profile_of(accounts: &[Tracked], id: &str) -> Option<PathBuf> {
    accounts
        .iter()
        .find(|account| account.id == id)
        .and_then(|account| account.profile.clone())
}

/// The one check a reconnect asks for: only that account, with the profile
/// it now uses, and not while it waits after a 429.
fn reconnect_check(
    schedule: &mut Schedule,
    accounts: &[Tracked],
    account: &str,
    now: Instant,
) -> Option<(Job, Option<PathBuf>)> {
    let job = schedule.start_one(account, now)?;
    Some((job, profile_of(accounts, account)))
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
    let Some(shared) = app.try_state::<Arc<Shared>>() else {
        return;
    };
    if shared.visible.swap(visible, Ordering::Relaxed) != visible {
        let _ = shared.messages.send(Message::Visible);
    }
}

pub(in crate::bar) fn configured(app: &AppHandle) -> bool {
    !settings(app).tracked().is_empty()
}

pub(in crate::bar) fn shows_widget(display: &crate::bar::Display) -> bool {
    crate::bar::opt_in::shows(display, WIDGET)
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

/// Checks an account once after the user reconnects it and the settings
/// page has saved its new profile.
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
    fn each_computer_checks_a_shared_account_with_its_own_sign_in() {
        let [first, second] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        let own = |computer: &tempfile::TempDir| {
            super::super::accounts::profile_folder(computer.path(), "codex-2").unwrap()
        };
        let saved_on_first = own(&first).to_string_lossy().into_owned();
        for profile in [saved_on_first.as_str(), "codex-2"] {
            let shared: AiUsageSettings = serde_json::from_value(serde_json::json!({
                "accounts": [{ "id": "codex-2", "provider": "codex", "profile": profile }]
            }))
            .unwrap();
            for computer in [&first, &second] {
                let accounts = tracked_on(computer.path(), &shared);
                assert_eq!(accounts[0].profile, Some(own(computer)), "{profile}");
            }
        }
    }

    #[test]
    fn the_clock_keeps_pace_with_time_awake() {
        let (before, awake) = (clock(), Instant::now());
        std::thread::sleep(Duration::from_millis(20));
        let awake = awake.elapsed();
        assert!(clock().duration_since(before) >= awake.saturating_sub(Duration::from_millis(1)));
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

    #[test]
    fn a_reconnect_checks_only_that_account_with_its_new_profile_unless_resting() {
        use crate::bar::ai_usage::Tracked;
        let now = Instant::now();
        let tracked = |profile: Option<&str>| Tracked {
            id: "codex".into(),
            provider: ProviderId::Codex,
            name: "Codex".into(),
            profile: profile.map(PathBuf::from),
        };
        let other = Tracked {
            id: "claude".into(),
            provider: ProviderId::Claude,
            name: "Claude".into(),
            profile: None,
        };
        let mut schedule = Schedule::default();
        schedule.configure(&[
            ("claude".to_owned(), ProviderId::Claude),
            ("codex".to_owned(), ProviderId::Codex),
        ]);
        let before = schedule.start(Trigger::Interval, true, Duration::from_secs(300), now);
        for job in &before {
            assert!(schedule.finish(job, false, now));
        }
        // The migrated account used the Codex CLI login; reconnecting gave it a profile.
        let accounts = [other.clone(), tracked(Some("/data/ai-usage/codex/codex"))];
        let (job, profile) = reconnect_check(&mut schedule, &accounts, "codex", now).unwrap();
        assert_eq!(job.account, "codex");
        assert_eq!(profile, Some(PathBuf::from("/data/ai-usage/codex/codex")));
        assert!(
            reconnect_check(&mut schedule, &accounts, "codex", now).is_none(),
            "one check at a time"
        );
        assert!(schedule.finish(&job, true, now));
        assert!(
            reconnect_check(&mut schedule, &accounts, "codex", now).is_none(),
            "a 429 wait is kept"
        );
        assert!(reconnect_check(&mut schedule, &[tracked(None)], "gone", now).is_none());
    }

    #[test]
    fn a_429_wait_outlasts_a_pause_a_removal_and_a_restart() {
        use super::super::AiAccount;
        let (now, unix) = (clock(), 10_000);
        let at = |seconds: u64| now + Duration::from_secs(seconds);
        let interval = Duration::from_secs(60);
        let mut settings = AiUsageSettings {
            accounts: vec![AiAccount {
                id: "claude".into(),
                provider: ProviderId::Claude,
                name: None,
                nickname: None,
                paused: false,
                profile: None,
                identity: None,
            }],
            ..AiUsageSettings::default()
        };
        let (mut schedule, mut state) = (Schedule::default(), State::default());
        configure(&mut schedule, &mut state, &settings, (now, unix));
        let jobs = schedule.start(Trigger::Interval, true, interval, now);
        assert!(schedule.finish(&jobs[0], true, now));
        state.checked("claude", Err(Error::RateLimited), unix);
        state.set_retry("claude", Some(unix + 600), unix);
        let waits = |schedule: &mut Schedule| {
            assert!(
                schedule
                    .start(Trigger::Refresh, true, interval, at(599))
                    .is_empty()
            );
            assert_eq!(schedule.next(interval, at(599)), Some(at(600)));
        };

        settings.accounts[0].paused = true;
        configure(&mut schedule, &mut state, &settings, (at(10), unix + 10));
        let saved = state.saved();
        settings.accounts[0].paused = false;
        configure(&mut schedule, &mut state, &settings, (at(20), unix + 20));
        waits(&mut schedule);

        configure(
            &mut schedule,
            &mut state,
            &AiUsageSettings::default(),
            (at(30), unix + 30),
        );
        configure(&mut schedule, &mut state, &settings, (at(40), unix + 40));
        waits(&mut schedule);

        let (mut schedule, mut state) = (Schedule::default(), State::default());
        state.restore(saved);
        configure(&mut schedule, &mut state, &settings, (at(50), unix + 50));
        waits(&mut schedule);
    }

    #[test]
    fn a_wait_saved_by_a_clock_set_ahead_lasts_thirty_minutes_at_most() {
        let now = clock();
        let mut schedule = Schedule::default();
        schedule.configure(&[("codex".to_owned(), ProviderId::Codex)]);
        schedule.rest_before("codex", now, 86_400);
        assert_eq!(
            schedule.resting_until("codex"),
            Some(now + Duration::from_secs(1800))
        );
    }

    #[test]
    fn a_check_that_ends_while_its_account_is_paused_still_counts() {
        use super::super::AiAccount;
        let (now, unix) = (clock(), 10_000);
        let at = |seconds: u64| now + Duration::from_secs(seconds);
        let interval = Duration::from_secs(60);
        for (result, resumed_first, next) in [
            (Err(Error::RateLimited), false, 610),
            (Err(Error::RateLimited), true, 610),
            (Err(Error::TimedOut), false, 610),
            (Err(Error::TimedOut), true, 610),
        ] {
            let mut settings = AiUsageSettings {
                accounts: vec![AiAccount {
                    id: "claude".into(),
                    provider: ProviderId::Claude,
                    name: None,
                    nickname: None,
                    paused: false,
                    profile: None,
                    identity: None,
                }],
                ..AiUsageSettings::default()
            };
            let limited = matches!(result, Err(Error::RateLimited));
            let (mut schedule, mut state) = (Schedule::default(), State::default());
            configure(&mut schedule, &mut state, &settings, (now, unix));
            let job = schedule
                .start(Trigger::Interval, true, interval, now)
                .remove(0);
            settings.accounts[0].paused = true;
            configure(&mut schedule, &mut state, &settings, (at(5), unix + 5));
            assert!(!schedule.running());
            settings.accounts[0].paused = false;
            if resumed_first {
                configure(&mut schedule, &mut state, &settings, (at(6), unix + 6));
                assert!(
                    schedule
                        .start(Trigger::Interval, true, interval, at(6))
                        .is_empty()
                );
            }
            assert!(schedule.finish(&job, limited, at(10)));
            state.checked("claude", result, unix + 10);
            if limited {
                state.set_retry("claude", Some(unix + 610), unix + 10);
                assert!(state.saved()["claude"].retry_at.is_some());
            }
            configure(&mut schedule, &mut state, &settings, (at(20), unix + 20));
            assert!(
                schedule
                    .start(Trigger::Interval, true, interval, at(next - 1))
                    .is_empty()
            );
            assert_eq!(
                schedule
                    .start(Trigger::Interval, true, interval, at(next))
                    .len(),
                1
            );
            assert_eq!(state.retry_at("claude").is_some(), limited);
        }
    }
}
