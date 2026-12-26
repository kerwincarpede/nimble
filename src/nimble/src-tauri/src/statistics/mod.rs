mod calendar;
mod counts;
mod record;
mod send;
mod summary;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Listener, Manager, Runtime};

pub(crate) use counts::Feature;
use counts::with_counter;
use record::Record;
use send::{Outcome, Timeouts};
pub use summary::Route;
use summary::{Facts, LinuxDesktop, Summary};

use crate::runtime::RuntimeState;
use crate::runtime::config::ConfigStore;
use crate::tiling::tree::Mode;

pub const SETTING: &str = "shareStatistics";

const FILE: &str = "usage-statistics.json";
const CHECK_EVERY: Duration = Duration::from_secs(60);
const CLOSE_TIMEOUT: Duration = Duration::from_millis(500);
const REOPEN_AFTER_SECONDS: i64 = 60;

pub(crate) fn count(feature: Feature) {
    with_counter(|counter| counter.add(feature));
}

pub(crate) fn count_layout(mode: Mode) {
    with_counter(|counter| counter.add_layout(layout_name(mode)));
}

pub(crate) fn count_panel(command: &str) {
    with_counter(|counter| counter.add_panel(command));
}

const fn layout_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Tiles => "tiles",
        Mode::Split => "split",
        Mode::MainAndStack => "main-and-stack",
        Mode::Accordion => "accordion",
        Mode::Scrolling => "scrolling",
        Mode::Zones => "zones",
        Mode::Float => "float",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Share {
    On,
    Off,
    Unreadable,
}

impl Share {
    fn read(store: &ConfigStore) -> Self {
        match store.read_namespace("settings") {
            Err(_) => Self::Unreadable,
            Ok(settings) => match settings.as_ref().and_then(|saved| saved.get(SETTING)) {
                None | Some(Value::Bool(true)) => Self::On,
                Some(_) => Self::Off,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Health {
    config_error: bool,
    permission_missing: bool,
}

struct Inner {
    record: Record,
    saved: Option<Record>,
    share: Share,
    closed: Option<i64>,
    sending: Option<JoinHandle<()>>,
}

pub struct Statistics {
    path: PathBuf,
    inner: Mutex<Inner>,
    address: Option<String>,
    do_not_track: bool,
    timeouts: Timeouts,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsStatus {
    pub confirmed: bool,
    pub share: bool,
    pub do_not_track: bool,
    pub sends: bool,
}

impl Statistics {
    fn open(
        folder: &Path,
        installed: Option<i64>,
        address: Option<String>,
        do_not_track: bool,
    ) -> Self {
        let path = folder.join(FILE);
        let (mut record, on_disk) = Record::load(&path, installed);
        let saved = on_disk.then(|| record.clone());
        record.counts.unclean_exit |= record.running;
        record.running = false;
        Self {
            path,
            inner: Mutex::new(Inner {
                record,
                saved,
                share: Share::Unreadable,
                closed: None,
                sending: None,
            }),
            address,
            do_not_track,
            timeouts: send::TIMEOUTS,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn active(&self, inner: &Inner) -> bool {
        inner.record.confirmed && inner.share == Share::On && !self.do_not_track
    }

    fn save(&self, inner: &mut Inner) -> Result<(), String> {
        if inner.saved.as_ref() == Some(&inner.record) {
            return Ok(());
        }
        inner.record.save(&self.path)?;
        inner.saved = Some(inner.record.clone());
        Ok(())
    }

    fn settle(&self, inner: &mut Inner) {
        if self.active(inner) {
            inner
                .record
                .counts
                .merge(with_counter(counts::Counter::take));
            inner.record.running = inner.closed.is_none();
            with_counter(|counter| counter.turn(true));
        } else if inner.record.confirmed && !self.do_not_track && inner.share == Share::Unreadable {
            inner
                .record
                .counts
                .merge(with_counter(counts::Counter::take));
            with_counter(|counter| counter.turn(false));
        } else {
            with_counter(|counter| counter.turn(false));
            inner.record.counts = counts::Counts::default();
            inner.record.running = false;
            if let Some(sending) = inner.sending.take() {
                sending.abort();
            }
        }
    }

    fn apply(&self, share: impl FnOnce() -> Share) -> Result<(), String> {
        let mut inner = self.lock();
        inner.share = share();
        self.settle(&mut inner);
        self.save(&mut inner)
    }

    fn confirm(&self, route: Option<Route>, share: impl FnOnce() -> Share) -> Result<(), String> {
        let mut inner = self.lock();
        let before = inner.record.clone();
        inner.record.confirmed = true;
        inner.record.route = route.or(inner.record.route);
        if let Err(error) = self.save(&mut inner) {
            inner.record = before;
            return Err(error);
        }
        inner.share = share();
        self.settle(&mut inner);
        self.save(&mut inner)
    }

    fn status(&self, share: Share) -> StatisticsStatus {
        StatisticsStatus {
            confirmed: self.lock().record.confirmed,
            share: share == Share::On && !self.do_not_track,
            do_not_track: self.do_not_track,
            sends: self.address.is_some(),
        }
    }

    fn preview(&self, facts: &Facts, route: Option<Route>, now: i64) -> String {
        let mut inner = self.lock();
        if self.active(&inner) {
            self.settle(&mut inner);
        }
        let record = &inner.record;
        let dates = record.dates(calendar::day(now));
        Summary::build(facts, dates, route.or(record.route), &record.counts).json()
    }

    fn check(
        &self,
        share: impl FnOnce() -> Share,
        health: Health,
        now: i64,
        facts: impl FnOnce() -> Facts,
    ) {
        {
            let mut inner = self.lock();
            if inner
                .closed
                .is_some_and(|closed| (0..REOPEN_AFTER_SECONDS).contains(&(now - closed)))
            {
                return;
            }
            inner.closed = None;
            inner.share = share();
            if inner.record.confirmed {
                inner.record.counts.config_error |= health.config_error;
                inner.record.counts.permission_missing |= health.permission_missing;
            }
            self.settle(&mut inner);
            let _ = self.save(&mut inner);
            if !self.may_send(&inner, now) {
                return;
            }
        }
        self.send(&facts(), now);
    }

    fn may_send(&self, inner: &Inner, now: i64) -> bool {
        self.address.is_some()
            && inner.closed.is_none()
            && self.active(inner)
            && inner.record.due(calendar::day(now), now)
    }

    fn send(&self, facts: &Facts, now: i64) {
        let Some(address) = &self.address else {
            return;
        };
        let today = calendar::day(now);
        let (outcome, before) = {
            let mut inner = self.lock();
            if !self.may_send(&inner, now) {
                return;
            }
            self.settle(&mut inner);
            let before = inner.record.clone();
            let body = Summary::build(facts, before.dates(today), before.route, &before.counts);
            inner.record.counts = counts::Counts::default();
            inner.record.last_sent = Some(today);
            if self.save(&mut inner).is_err() {
                inner.record = before;
                return;
            }
            let (sending, outcome) = send::start(address.clone(), body.json(), self.timeouts);
            inner.sending = Some(sending);
            (outcome, before)
        };
        let outcome = outcome.recv().unwrap_or(Outcome::Lost);
        let mut inner = self.lock();
        inner.sending = None;
        if outcome == Outcome::NeverConnected {
            inner.record.last_sent = before.last_sent;
            inner.record.failed_to_connect(today, now);
            if inner.share != Share::Off {
                inner.record.counts.merge(before.counts);
            }
            let _ = self.save(&mut inner);
        }
    }

    fn close(&self, now: i64) {
        let mut inner = self.lock();
        inner.closed = Some(now);
        if self.active(&inner) {
            self.settle(&mut inner);
        }
        inner.record.running = false;
        let _ = self.save(&mut inner);
    }
}

fn asks_not_to_track(value: Option<&str>) -> bool {
    value
        .map(str::trim)
        .is_some_and(|value| !matches!(value, "" | "0") && !value.eq_ignore_ascii_case("false"))
}

fn holds_data(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some())
}

pub(crate) struct FirstRun(bool);

pub(crate) fn first_run<R: Runtime>(app: &AppHandle<R>) -> FirstRun {
    let paths = app.path();
    FirstRun(
        ![
            paths.app_config_dir(),
            paths.app_data_dir(),
            paths.app_local_data_dir(),
        ]
        .into_iter()
        .flatten()
        .any(|folder| holds_data(&folder)),
    )
}

pub(crate) fn prepare<R: Runtime>(app: &AppHandle<R>, first_run: &FirstRun) {
    let do_not_track = std::env::var_os("DO_NOT_TRACK");
    let statistics = Statistics::open(
        app.state::<RuntimeState>().workspace_data(),
        first_run.0.then(|| calendar::day(calendar::now())),
        send::official_address(),
        asks_not_to_track(do_not_track.as_ref().and_then(|value| value.to_str())),
    );
    app.manage(statistics);
}

pub(crate) fn start(app: &AppHandle) {
    let (wake, woken) = channel();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |_| {
        let _ = wake.send(());
    });
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("usage-statistics".into())
        .spawn(move || run(&app, &woken));
    if let Err(error) = started {
        eprintln!("Usage statistics could not start: {error}");
    }
}

fn run(app: &AppHandle, woken: &Receiver<()>) {
    let mut config_changed = true;
    loop {
        let runtime = app.state::<RuntimeState>();
        let store = runtime.store();
        let health = Health {
            config_error: config_changed && config_refused(&store),
            permission_missing: permission_missing(&store),
        };
        app.state::<Statistics>().check(
            || Share::read(&runtime.store()),
            health,
            calendar::now(),
            || facts(app),
        );
        config_changed = match woken.recv_timeout(CHECK_EVERY) {
            Ok(()) => {
                while woken.try_recv().is_ok() {}
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}

pub(crate) fn close<R: Runtime>(app: &AppHandle<R>) {
    let (done, finished) = channel();
    let app = app.clone();
    let closing = std::thread::spawn(move || {
        if let Some(statistics) = app.try_state::<Statistics>() {
            statistics.close(calendar::now());
        }
        let _ = done.send(());
    });
    let _ = finished.recv_timeout(CLOSE_TIMEOUT);
    drop(closing);
}

fn config_refused(store: &ConfigStore) -> bool {
    let files = store.load().map_or(true, |snapshot| {
        snapshot.recovered_from.is_some()
            || snapshot.bench_error.is_some()
            || snapshot.upgrade_error.is_some()
    });
    files || crate::bar::has_refused_preset()
}

fn permission_missing(store: &ConfigStore) -> bool {
    use crate::runtime::permissions::{PermissionState, current};
    let permissions = current();
    permissions.accessibility == PermissionState::Needed
        || permissions.input_monitoring == PermissionState::Needed
            && crate::leader::watches_keys(store)
}

fn facts(app: &AppHandle) -> Facts {
    let runtime = app.state::<RuntimeState>();
    let store = runtime.store();
    let saved = |namespace: &str| store.read_namespace(namespace).ok().flatten();
    let desks = runtime.desks(&store, saved("desks"));
    Facts {
        version: app.package_info().version.clone(),
        channel: crate::update::update_channel(app.clone()),
        displays: app
            .available_monitors()
            .map_or(1, |monitors| monitors.len()),
        desktop: desktop(),
        theme: crate::bar::theme_id(app),
        widgets: crate::bar::shown_widgets(app),
        window_management: crate::manager::managing(),
        hyper_key: crate::leader::hyper::enabled(app),
        focus_highlight: focus_highlight(&store),
        workspaces: crate::manager::desk_names(desks.as_ref()).map_or(0, |names| names.len()),
        benches: crate::workspace::bench_count(&store),
        leader_cuts: crate::leader::cut_count(&store),
    }
}

fn focus_highlight(store: &ConfigStore) -> bool {
    let setting = crate::runtime::settings::resolve(store, crate::highlight::SETTING);
    crate::highlight::HighlightSwitches::read(setting.as_ref()).enabled
}

fn desktop() -> Option<LinuxDesktop> {
    #[cfg(target_os = "linux")]
    {
        Some(if crate::wayland::wayland_session() {
            LinuxDesktop::Wayland(crate::wayland::choose(|name| std::env::var(name).ok()))
        } else {
            LinuxDesktop::X11
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[tauri::command]
pub async fn statistics(app: AppHandle) -> Result<StatisticsStatus, String> {
    crate::runtime::blocking(move || {
        app.state::<Statistics>()
            .status(Share::read(&app.state::<RuntimeState>().store()))
    })
    .await
}

#[tauri::command]
pub async fn statistics_preview(app: AppHandle, route: Option<Route>) -> Result<String, String> {
    crate::runtime::blocking(move || {
        app.state::<Statistics>()
            .preview(&facts(&app), route, calendar::now())
    })
    .await
}

#[tauri::command]
pub async fn set_share_statistics(app: AppHandle, share: bool) -> Result<(), String> {
    crate::runtime::blocking(move || {
        let statistics = app.state::<Statistics>();
        if statistics.do_not_track {
            return Err("DO_NOT_TRACK is set on this computer, so sharing stays off.".into());
        }
        let revision = app
            .state::<RuntimeState>()
            .set_setting(SETTING, json!(share))
            .map_err(|error| format!("Could not save your choice: {error}"))?;
        let applied = statistics.apply(|| Share::read(&app.state::<RuntimeState>().store()));
        crate::runtime::announce_change(&app, &revision);
        applied.map_err(|error| format!("Could not save your choice: {error}"))
    })
    .await?
}

#[tauri::command]
pub async fn confirm_statistics(app: AppHandle, route: Option<Route>) -> Result<(), String> {
    crate::runtime::blocking(move || {
        app.state::<Statistics>()
            .confirm(route, || Share::read(&app.state::<RuntimeState>().store()))
            .map_err(|error| format!("Could not save your choice: {error}"))
    })
    .await?
}

#[cfg(test)]
pub(crate) fn counted(actions: impl FnOnce()) -> Value {
    with_counter(|counter| {
        counter.turn(false);
        counter.turn(true);
    });
    actions();
    let counts = with_counter(counts::Counter::take);
    with_counter(|counter| counter.turn(false));
    json!({
        "workspaceSwitch": counts.workspace_switch,
        "windowFocusMove": counts.window_focus_move,
        "snap": counts.snap,
        "cli": counts.cli,
        "layouts": counts.layouts,
    })
}

#[cfg(test)]
mod tests;
