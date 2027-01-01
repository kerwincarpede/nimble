mod cards;
mod check;

use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex, MutexGuard, Once,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewWindow};

use super::{
    opt_in::{self, Cause, Source, Wanted, Watch},
    panels::PanelId,
};
use crate::runtime::{
    action::{Platform, Target},
    executor::{Launcher, SystemLauncher, opener},
};
use check::{Answer, Moment, Outcome, Problem, Schedule, Snapshot, Status};

pub(super) const WIDGET: &str = "github";
const INTERVALS: [u8; 6] = [1, 2, 5, 10, 15, 30];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubSettings {
    #[serde(deserialize_with = "check_repositories")]
    pub repositories: Vec<String>,
    #[serde(deserialize_with = "check_interval")]
    #[schemars(extend("enum" = [1, 2, 5, 10, 15, 30]))]
    pub interval_minutes: u8,
    pub count: GithubCount,
    pub build_animation: GithubBuildAnimation,
}

/// How the GitHub mark moves while a workflow runs on a default branch.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum GithubBuildAnimation {
    /// A soft highlight sweeps across the mark.
    Sheen,
    /// The mark fades and comes back.
    Breathe,
    /// A small spinning arc in the badge corner.
    Spinner,
    /// A thin arc circles the mark.
    #[default]
    Orbit,
    /// The mark stays still.
    Off,
}

/// The number the widget shows next to the GitHub mark.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum GithubCount {
    /// Pull requests waiting for your review and your pull requests with failed checks.
    #[default]
    NeedsYou,
    /// Every open pull request in the repositories you added.
    PullRequests,
}

impl Default for GithubSettings {
    fn default() -> Self {
        Self {
            repositories: Vec::new(),
            interval_minutes: 5,
            count: GithubCount::NeedsYou,
            build_animation: GithubBuildAnimation::Orbit,
        }
    }
}

pub(super) fn repository_name(text: &str) -> Option<String> {
    let text = text.trim();
    let path = ["https://", "http://", ""]
        .iter()
        .find_map(|scheme| {
            let rest = text.get(scheme.len()..)?;
            if !text[..scheme.len()].eq_ignore_ascii_case(scheme) {
                return None;
            }
            let rest = rest.strip_prefix("www.").unwrap_or(rest);
            let lower = rest.to_ascii_lowercase();
            lower
                .starts_with("github.com/")
                .then(|| rest["github.com/".len()..].to_owned())
        })
        .unwrap_or_else(|| text.to_owned());
    let mut parts = path.split(['/', '?', '#']);
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    let from_url = path != text;
    if !from_url && parts.next().is_some() {
        return None;
    }
    let owner_ok = !owner.is_empty()
        && owner.len() <= 39
        && owner
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
    let name_ok = !name.is_empty()
        && name.len() <= 100
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'));
    (owner_ok && name_ok).then(|| format!("{owner}/{name}"))
}

fn check_repositories<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<String>, D::Error> {
    let names = Vec::<String>::deserialize(input)?;
    for name in &names {
        if repository_name(name).as_deref() != Some(name.as_str()) {
            return Err(serde::de::Error::custom(format!(
                "GitHub repository {name} must be written as owner/name"
            )));
        }
    }
    Ok(names)
}

fn check_interval<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u8, D::Error> {
    let minutes = u8::deserialize(input)?;
    if INTERVALS.contains(&minutes) {
        Ok(minutes)
    } else {
        Err(serde::de::Error::custom(
            "GitHub interval must be 1, 2, 5, 10, 15 or 30 minutes",
        ))
    }
}

fn settings(app: &AppHandle) -> GithubSettings {
    app.try_state::<crate::runtime::RuntimeState>()
        .and_then(|state| state.setting("github"))
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GithubReading {
    revision: u64,
    #[serde(flatten)]
    snapshot: Option<Snapshot>,
}

#[derive(Default)]
struct Shared {
    schedule: Mutex<Schedule>,
    refresh: AtomicBool,
    restored: Once,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct SavedWait {
    retry_at: Option<i64>,
}

impl Shared {
    fn schedule(&self) -> MutexGuard<'_, Schedule> {
        self.schedule
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn restore(&self, file: &Path, now: Moment) {
        self.restored.call_once(|| {
            let saved: SavedWait = std::fs::read(file)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default();
            if let Some(retry_at) = saved.retry_at {
                self.schedule().restore(retry_at, now);
            }
        });
    }

    fn save(&self, file: &Path) {
        let Some(retry_at) = self.schedule().unsaved_retry() else {
            return;
        };
        let temporary = file.with_extension("json.tmp");
        if let Ok(bytes) = serde_json::to_vec(&SavedWait { retry_at })
            && std::fs::write(&temporary, bytes).is_ok()
        {
            let _ = std::fs::rename(&temporary, file);
        }
    }
}

fn wait_file(app: &AppHandle) -> PathBuf {
    app.state::<crate::runtime::RuntimeState>()
        .data_folder()
        .join("github.json")
}

type Reading = Option<Snapshot>;

trait Driver {
    fn settings(&self) -> GithubSettings;
    fn now(&self) -> Moment;
    fn wait_file(&self) -> PathBuf;
    fn finished(&self, generation: u64);
    fn run(&mut self, names: &[String], login: Option<&str>) -> Outcome;
    fn show_interim(&self, generation: u64, snapshot: Snapshot);
}

struct LiveDriver {
    app: AppHandle,
}

impl Driver for LiveDriver {
    fn settings(&self) -> GithubSettings {
        settings(&self.app)
    }

    fn now(&self) -> Moment {
        check::now()
    }

    fn wait_file(&self) -> PathBuf {
        wait_file(&self.app)
    }

    fn finished(&self, generation: u64) {
        if let Some(watch) = self.app.try_state::<Watch<Reading>>() {
            watch.poke_later_session(generation);
        }
    }

    fn run(&mut self, names: &[String], login: Option<&str>) -> Outcome {
        check::run(names, login)
    }

    fn show_interim(&self, generation: u64, snapshot: Snapshot) {
        if let Some(watch) = self.app.try_state::<Watch<Reading>>()
            && watch.show(generation, Some(snapshot))
        {
            publish(&self.app);
        }
    }
}

struct Checker<D> {
    shared: Arc<Shared>,
    generation: u64,
    driver: D,
}

impl<D: Driver> Source for Checker<D> {
    type Reading = Reading;

    const DETAIL_EVERY: Duration = Duration::from_secs(20);
    const IDLE_EVERY: Option<Duration> = Some(Duration::from_secs(20));

    fn read(&mut self, _: Cause, _: bool) -> Reading {
        let file = self.driver.wait_file();
        self.shared.restore(&file, self.driver.now());
        let wanted = self.driver.settings();
        let refresh = self.shared.refresh.swap(false, Ordering::SeqCst);
        let plan = self
            .shared
            .schedule()
            .plan(&wanted, refresh, self.driver.now());
        if let Some(plan) = plan {
            if plan.publish_first {
                let checking = self.shared.schedule().snapshot();
                self.driver.show_interim(self.generation, checking);
            }
            let outcome = self.driver.run(&plan.names, plan.login.as_deref());
            self.shared
                .schedule()
                .finish(&plan, outcome, self.driver.now());
            self.shared.save(&file);
            self.driver.finished(self.generation);
        }
        let snapshot = self.shared.schedule().snapshot();
        Some(snapshot)
    }
}

pub(super) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    app.manage(Watch::<Reading>::default());
    app.manage(Arc::new(Shared::default()));
}

pub(super) fn follow(app: &AppHandle, wanted: Wanted) {
    opt_in::follow(
        app,
        WIDGET,
        "check GitHub",
        wanted,
        |handle, changed| {
            let shared = Arc::clone(&handle.state::<Arc<Shared>>());
            Checker {
                shared,
                generation: changed.generation(),
                driver: LiveDriver { app: handle },
            }
        },
        |app, _| publish(app),
    );
}

fn current(app: &AppHandle) -> GithubReading {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return GithubReading::default();
    };
    let (revision, reading) = watch.current();
    GithubReading {
        revision,
        snapshot: reading.flatten(),
    }
}

fn publish(app: &AppHandle) {
    let reading = current(app);
    opt_in::emit(app, WIDGET, PanelId::Github, &reading);
}

fn request_refresh(shared: &Shared, watch: &Watch<Reading>, now: Moment) -> Result<(), String> {
    if shared.schedule().waiting(now) {
        return Err("GitHub paused checks. Try again later.".into());
    }
    if shared.schedule().checking() {
        return Ok(());
    }
    shared.refresh.store(true, Ordering::SeqCst);
    watch.poke();
    Ok(())
}

#[tauri::command]
pub(crate) fn github_reading(window: WebviewWindow) -> Result<GithubReading, String> {
    opt_in::require_bar(&window)?;
    Ok(current(window.app_handle()))
}

#[tauri::command]
pub(crate) fn github_refresh(window: WebviewWindow) -> Result<(), String> {
    opt_in::require_panel(&window, PanelId::Github, "refresh it")?;
    let app = window.app_handle();
    let shared = app.state::<Arc<Shared>>();
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return Ok(());
    };
    request_refresh(&shared, &watch, check::now())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Added {
    name: String,
    problem: Option<Problem>,
}

fn look_up(
    shared: &Shared,
    file: &Path,
    now: impl Fn() -> Moment,
    ask: impl FnOnce() -> Answer,
) -> Option<Problem> {
    shared.restore(file, now());
    if shared.schedule().waiting(now()) {
        return Some(Problem::Paused);
    }
    match ask() {
        Answer::Found => None,
        Answer::Refused(problem) => Some(problem),
        Answer::RateLimited { retry_at } => {
            shared.schedule().rest(retry_at, now());
            shared.save(file);
            Some(Problem::Paused)
        }
    }
}

#[tauri::command]
pub(crate) async fn github_check_repository(
    app: AppHandle,
    repository: String,
) -> Result<Added, String> {
    let Some(name) = repository_name(&repository) else {
        return Ok(Added {
            name: repository.trim().to_owned(),
            problem: Some(Problem::Format),
        });
    };
    tauri::async_runtime::spawn_blocking(move || {
        let problem = look_up(
            &app.state::<Arc<Shared>>(),
            &wait_file(&app),
            check::now,
            || check::probe(&name),
        );
        if problem == Some(Problem::Paused)
            && let Some(watch) = app.try_state::<Watch<Reading>>()
        {
            watch.poke();
        }
        Added { name, problem }
    })
    .await
    .map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    status: Status,
    login: Option<String>,
}

#[tauri::command]
pub(crate) async fn github_account() -> Result<Account, String> {
    tauri::async_runtime::spawn_blocking(|| {
        check::account().map(|(status, login)| Account { status, login })
    })
    .await
    .map_err(|error| error.to_string())?
    .ok_or_else(|| "The GitHub CLI didn’t answer. Try again.".into())
}

pub(super) fn safe_link(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "https"
        && matches!(parsed.host_str(), Some("github.com" | "cli.github.com"))
        && parsed.username().is_empty()
        && parsed.port().is_none()
}

#[tauri::command]
pub(crate) async fn open_github(url: String) -> Result<(), String> {
    if !safe_link(&url) {
        return Err("Nimble opens only github.com links from the GitHub panel.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let target = Target::Url { url };
        let (program, args) =
            opener(Platform::current(), &target).ok_or("Could not open your browser.")?;
        SystemLauncher.spawn_detached(&program, &args)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{
        atomic::AtomicI64,
        mpsc::{self, Receiver, Sender},
    };

    use super::*;
    use crate::runtime::settings;
    use serde_json::json;

    struct FakeCall {
        names: Vec<String>,
        login: Option<String>,
    }

    struct FakeWorld {
        watch: Arc<Watch<Reading>>,
        shared: Arc<Shared>,
        settings: Mutex<GithubSettings>,
        now: AtomicI64,
        folder: tempfile::TempDir,
        outcomes: Mutex<VecDeque<Outcome>>,
        calls: Mutex<Vec<FakeCall>>,
        published: Mutex<Vec<Snapshot>>,
        events: Sender<Snapshot>,
        gate: Mutex<Option<(Sender<()>, Receiver<()>)>>,
    }

    impl FakeWorld {
        fn new(repositories: &[&str], outcomes: Vec<Outcome>) -> (Arc<Self>, Receiver<Snapshot>) {
            let (events, received) = mpsc::channel();
            let world = Arc::new(Self {
                watch: Arc::new(Watch::default()),
                shared: Arc::new(Shared::default()),
                settings: Mutex::new(GithubSettings {
                    repositories: repositories.iter().map(|name| (*name).to_owned()).collect(),
                    interval_minutes: 5,
                    ..GithubSettings::default()
                }),
                now: AtomicI64::new(1_700_000_000),
                folder: tempfile::tempdir().unwrap(),
                outcomes: Mutex::new(outcomes.into()),
                calls: Mutex::new(Vec::new()),
                published: Mutex::new(Vec::new()),
                events,
                gate: Mutex::new(None),
            });
            (world, received)
        }

        fn spawn(self: &Arc<Self>, wanted: Wanted) -> Option<std::thread::JoinHandle<()>> {
            let worker = self.watch.follow(wanted)?;
            let world = Arc::clone(self);
            Some(std::thread::spawn(move || {
                let runner = Arc::clone(&world);
                world.watch.run(
                    worker,
                    |changed| Checker {
                        shared: Arc::clone(&runner.shared),
                        generation: changed.generation(),
                        driver: FakeDriver(Arc::clone(&runner)),
                    },
                    |_| {
                        if let Some(snapshot) = world.watch.current().1.flatten() {
                            world.published.lock().unwrap().push(snapshot.clone());
                            let _ = world.events.send(snapshot);
                        }
                    },
                );
            }))
        }

        fn calls(&self) -> Vec<(Vec<String>, Option<String>)> {
            self.calls
                .lock()
                .unwrap()
                .iter()
                .map(|call| (call.names.clone(), call.login.clone()))
                .collect()
        }
    }

    fn at(seconds: i64) -> Moment {
        static START: std::sync::LazyLock<std::time::Instant> =
            std::sync::LazyLock::new(std::time::Instant::now);
        Moment {
            steady: *START + Duration::from_secs(seconds.cast_unsigned()),
            unix: seconds,
        }
    }

    struct FakeDriver(Arc<FakeWorld>);

    impl Driver for FakeDriver {
        fn settings(&self) -> GithubSettings {
            self.0.settings.lock().unwrap().clone()
        }

        fn now(&self) -> Moment {
            at(self.0.now.load(Ordering::SeqCst))
        }

        fn wait_file(&self) -> PathBuf {
            self.0.folder.path().join("github.json")
        }

        fn finished(&self, generation: u64) {
            self.0.watch.poke_later_session(generation);
        }

        fn run(&mut self, names: &[String], login: Option<&str>) -> Outcome {
            self.0.calls.lock().unwrap().push(FakeCall {
                names: names.to_vec(),
                login: login.map(str::to_owned),
            });
            if let Some((entered, release)) = self.0.gate.lock().unwrap().take() {
                let _ = entered.send(());
                let _ = release.recv_timeout(Duration::from_secs(5));
            }
            self.0
                .outcomes
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Outcome::Loaded {
                    login: "kerwincarpede".into(),
                    entries: Vec::new(),
                })
        }

        fn show_interim(&self, generation: u64, snapshot: Snapshot) {
            if self.0.watch.show(generation, Some(snapshot.clone())) {
                self.0.published.lock().unwrap().push(snapshot.clone());
                let _ = self.0.events.send(snapshot);
            }
        }
    }

    fn json_of(snapshot: &Snapshot) -> serde_json::Value {
        serde_json::to_value(snapshot).unwrap()
    }

    fn next(received: &Receiver<Snapshot>) -> Snapshot {
        received.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn visibility_controls_checks_and_batches_all_configured_repositories() {
        let (world, received) = FakeWorld::new(
            &["northwind/relay", "kerwincarpede/nimble"],
            vec![Outcome::Loaded {
                login: "kerwincarpede".into(),
                entries: Vec::new(),
            }],
        );
        assert!(world.spawn(Wanted::default()).is_none());
        assert!(world.calls().is_empty());

        let thread = world
            .spawn(Wanted {
                shown: true,
                detail: false,
            })
            .unwrap();
        let checking = json_of(&next(&received));
        assert_eq!(checking["checking"], true);
        let ready = json_of(&next(&received));
        assert_eq!(ready["checking"], false);
        assert_eq!(ready["status"], "ready");
        assert_eq!(ready["login"], "kerwincarpede");
        assert_eq!(
            world.calls(),
            vec![(
                vec![
                    "northwind/relay".to_owned(),
                    "kerwincarpede/nimble".to_owned(),
                ],
                None,
            )]
        );

        assert!(world.spawn(Wanted::default()).is_none());
        thread.join().unwrap();
        assert_eq!(world.watch.current().1, None);
        assert_eq!(world.calls().len(), 1);
    }

    #[test]
    fn restarting_drops_in_flight_readings_from_the_earlier_session() {
        let (world, received) = FakeWorld::new(
            &["kerwincarpede/nimble"],
            vec![
                Outcome::Loaded {
                    login: "old-session".into(),
                    entries: Vec::new(),
                },
                Outcome::Loaded {
                    login: "new-session".into(),
                    entries: Vec::new(),
                },
            ],
        );
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *world.gate.lock().unwrap() = Some((entered_tx, release_rx));

        let first = world
            .spawn(Wanted {
                shown: true,
                detail: false,
            })
            .unwrap();
        assert_eq!(json_of(&next(&received))["checking"], true);
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        world.watch.follow(Wanted::default());
        assert_eq!(world.watch.current().1, None);
        let _ = release_tx.send(());
        first.join().unwrap();
        assert_eq!(world.watch.current().1, None);

        world.now.fetch_add(600, Ordering::SeqCst);
        let second = world
            .spawn(Wanted {
                shown: true,
                detail: false,
            })
            .unwrap();
        assert_eq!(json_of(&next(&received))["checking"], true);
        let settled = json_of(&next(&received));
        assert_eq!(settled["checking"], false);
        assert_eq!(settled["login"], "new-session");
        world.watch.follow(Wanted::default());
        second.join().unwrap();
    }

    #[test]
    fn panel_refresh_checks_immediately_and_ignores_a_duplicate_while_running() {
        let (world, received) = FakeWorld::new(
            &["kerwincarpede/nimble"],
            vec![
                Outcome::Loaded {
                    login: "kerwincarpede".into(),
                    entries: Vec::new(),
                },
                Outcome::Loaded {
                    login: "kerwincarpede".into(),
                    entries: Vec::new(),
                },
            ],
        );
        let thread = world
            .spawn(Wanted {
                shown: true,
                detail: true,
            })
            .unwrap();
        assert_eq!(json_of(&next(&received))["checking"], true);
        assert_eq!(json_of(&next(&received))["checking"], false);
        assert_eq!(world.calls().len(), 1);

        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *world.gate.lock().unwrap() = Some((entered_tx, release_rx));

        world.now.fetch_add(10, Ordering::SeqCst);
        assert_eq!(
            request_refresh(
                &world.shared,
                &world.watch,
                at(world.now.load(Ordering::SeqCst))
            ),
            Ok(())
        );
        assert_eq!(json_of(&next(&received))["checking"], true);
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        assert_eq!(
            request_refresh(
                &world.shared,
                &world.watch,
                at(world.now.load(Ordering::SeqCst))
            ),
            Ok(())
        );
        assert!(!world.shared.refresh.load(Ordering::SeqCst));

        let _ = release_tx.send(());
        let done = json_of(&next(&received));
        assert_eq!(done["checking"], false);
        assert_eq!(world.calls().len(), 2);

        world.watch.follow(Wanted::default());
        thread.join().unwrap();
    }

    #[test]
    fn rate_limits_pause_scheduled_and_manual_checks_until_backoff_passes() {
        let (world, received) = FakeWorld::new(
            &["kerwincarpede/nimble"],
            vec![
                Outcome::RateLimited { retry_at: None },
                Outcome::Loaded {
                    login: "kerwincarpede".into(),
                    entries: Vec::new(),
                },
            ],
        );
        let start = world.now.load(Ordering::SeqCst);
        let thread = world
            .spawn(Wanted {
                shown: true,
                detail: true,
            })
            .unwrap();
        assert_eq!(json_of(&next(&received))["checking"], true);
        let limited = json_of(&next(&received));
        assert_eq!(limited["checking"], false);
        assert_eq!(limited["stale"], true);
        let retry_at = limited["retryAt"].as_i64().unwrap();
        assert!((start + 600..=start + 1800).contains(&retry_at));
        assert_eq!(world.calls().len(), 1);

        world.now.store(retry_at - 1, Ordering::SeqCst);
        assert_eq!(
            request_refresh(&world.shared, &world.watch, at(retry_at - 1)),
            Err("GitHub paused checks. Try again later.".into())
        );
        world.watch.poke();
        assert!(received.recv_timeout(Duration::from_millis(120)).is_err());
        assert_eq!(world.calls().len(), 1);

        world.now.store(retry_at, Ordering::SeqCst);
        assert_eq!(
            request_refresh(&world.shared, &world.watch, at(retry_at)),
            Ok(())
        );
        assert_eq!(json_of(&next(&received))["checking"], true);
        let recovered = json_of(&next(&received));
        assert_eq!(recovered["checking"], false);
        assert_eq!(recovered["stale"], false);
        assert_eq!(recovered["retryAt"], serde_json::Value::Null);
        assert_eq!(world.calls().len(), 2);

        world.watch.follow(Wanted::default());
        thread.join().unwrap();
    }

    #[test]
    fn a_wait_outlives_a_restart_and_holds_back_adding_a_repository() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("github.json");
        let before = Shared::default();
        let limited = || Answer::RateLimited { retry_at: None };
        assert_eq!(
            look_up(&before, &file, || at(1000), limited),
            Some(Problem::Paused)
        );
        let after = Shared::default();
        let unasked = || panic!("GitHub is asked during the wait");
        assert_eq!(
            look_up(&after, &file, || at(1100), unasked),
            Some(Problem::Paused)
        );
        let shown = json_of(&after.schedule().snapshot());
        assert_eq!(shown["retryAt"], 1600);
        assert_eq!(look_up(&after, &file, || at(1600), || Answer::Found), None);
    }

    #[test]
    fn showing_the_bar_again_during_a_check_waits_for_that_check() {
        let shown = Wanted {
            shown: true,
            detail: false,
        };
        let (world, received) = FakeWorld::new(&["kerwincarpede/nimble"], Vec::new());
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *world.gate.lock().unwrap() = Some((entered_tx, release_rx));
        let first = world.spawn(shown).unwrap();
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        world.watch.follow(Wanted::default());
        let second = world.spawn(shown).unwrap();
        let _ = release_tx.send(());
        first.join().unwrap();
        while json_of(&next(&received))["checking"] == true {}
        assert_eq!(world.calls().len(), 1);
        world.watch.follow(Wanted::default());
        second.join().unwrap();
    }

    #[test]
    fn saves_an_ordered_repository_list_and_an_interval_starting_at_five() {
        let defaults: GithubSettings = serde_json::from_value(json!({})).unwrap();
        assert_eq!(defaults, GithubSettings::default());
        assert_eq!(defaults.interval_minutes, 5);
        assert_eq!(defaults.count, GithubCount::NeedsYou);
        assert_eq!(defaults.build_animation, GithubBuildAnimation::Orbit);
        let saved: GithubSettings = serde_json::from_value(json!({
            "repositories": ["northwind/relay", "kerwincarpede/nimble"], "intervalMinutes": 15,
            "count": "pullRequests", "buildAnimation": "sheen"
        }))
        .unwrap();
        assert_eq!(saved.count, GithubCount::PullRequests);
        assert_eq!(saved.build_animation, GithubBuildAnimation::Sheen);
        assert_eq!(
            saved.repositories,
            ["northwind/relay", "kerwincarpede/nimble"]
        );
        for invalid in [
            json!({"intervalMinutes": 3}),
            json!({"count": "issues"}),
            json!({"buildAnimation": "bounce"}),
            json!({"repositories": ["nimble"]}),
            json!({"repositories": ["https://github.com/kerwincarpede/nimble"]}),
        ] {
            assert!(settings::check_settings(&json!({"github": invalid})).is_err());
        }
    }

    #[test]
    fn reads_a_name_or_the_first_two_parts_of_a_github_url() {
        for (text, name) in [
            ("kerwincarpede/nimble", Some("kerwincarpede/nimble")),
            (" northwind/lens ", Some("northwind/lens")),
            (
                "https://github.com/northwind/lens/pull/52",
                Some("northwind/lens"),
            ),
            ("github.com/northwind/lens.git", Some("northwind/lens")),
            (
                "https://www.github.com/northwind/lens?tab=readme",
                Some("northwind/lens"),
            ),
            ("nimble", None),
            ("https://gitlab.com/northwind/lens", None),
            ("northwind/lens/extra", None),
            ("north wind/lens", None),
            ("https://github.com/northwind", None),
        ] {
            assert_eq!(repository_name(text).as_deref(), name, "{text}");
        }
    }

    #[test]
    fn opens_only_github_links() {
        assert!(safe_link(
            "https://github.com/kerwincarpede/nimble/pulls?q=is%3Aopen"
        ));
        assert!(safe_link("https://cli.github.com/"));
        for bad in [
            "http://github.com/a/b",
            "https://github.com.evil.example/a",
            "https://user@github.com/a",
            "file:///etc/passwd",
            "https://example.com",
        ] {
            assert!(!safe_link(bad), "{bad}");
        }
    }
}
