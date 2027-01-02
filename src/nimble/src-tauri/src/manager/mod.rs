mod command_log;
pub(crate) mod desk_config;
mod desks;
pub(crate) mod editor;
pub(crate) mod preferred;
mod reopen;
mod zone_edit;

pub use crate::tiling::rules::{PendingExclusionRelease, ReleaseState};

pub const DESK_DISPLAYS: &str = "deskDisplays";
pub const ONLY_WHEN_CONNECTED: &str = "workspacesOnlyWhenConnected";

const EDIT_PENDING: &str = "Nimble couldn't finish or undo a Workspace edit. Check that your Nimble folder can be written, then try again.";
const BENCH_RUNNING: &str = "Wait for the Bench to finish.";
const RECORD_KEYS_FOR: std::time::Duration = std::time::Duration::from_secs(15);

const MOVING_ATTEMPTS: usize = 4;
pub(crate) const WINDOW_MOVING: &str = "A window kept moving. Run the Bench again.";
const REHIDE_TRIES: u8 = 10;
const WINDOW_MOVING_FOR_COMMAND: &str = "A window kept moving. Try again.";
const WINDOW_MINIMISED: &str = "The window is minimised. Restore it, then run the Bench again.";
const TILING_UNREAD: &str =
    "Nimble won't place windows until the configuration is fixed, so no excluded app is moved.";

const RELEASE_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Clone, PartialEq)]
struct BlockedRelease {
    rules: crate::tiling::TilingConfig,
    displays: Value,
    retry_at: std::time::Instant,
}

pub(crate) fn pending_exclusion_releases() -> Vec<PendingExclusionRelease> {
    if let Some(manager) = MANAGER.get() {
        return manager
            .state
            .lock()
            .unwrap()
            .pending_exclusion_releases
            .clone();
    }
    Vec::new()
}

pub(crate) fn rules_changed() {
    if let Some(manager) = MANAGER.get() {
        manager.wake();
    }
}

pub fn desks_schema() -> schemars::Schema {
    schemars::schema_for!(desk_config::Config)
}

pub fn check_desks(value: &serde_json::Value) -> Result<(), String> {
    desk_config::Config::parse(Some(value)).map(|_| ())
}

/// Resolves the bar preset for `displays` displays of mixed kinds and sizes,
/// returning how many resolved, for the preset resolution benchmark.
#[doc(hidden)]
pub fn preset_resolution_to_measure(displays: usize) -> impl Fn() -> usize {
    crate::bar::preset_resolution_to_measure(displays)
}

#[doc(hidden)]
#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
pub fn bar_rows_to_measure(
    names: &[&str],
    windows: crate::tiling::WindowId,
    screens: Vec<crate::tiling::Screen>,
) -> Result<impl Fn() -> usize, String> {
    let named: Vec<_> = names.iter().map(|name| json!({ "name": name })).collect();
    let config = desk_config::Config::parse(Some(&json!({ "named": named })))?;
    let mut desks = desks::Desks::default();
    desks.replace_config(config, &screens);
    for (id, name) in (1..=windows).zip(names.iter().cycle()) {
        desks.assign(id, name);
    }
    Ok(move || desks.bar_rows(&screens).iter().map(|row| row.windows).sum())
}

#[doc(hidden)]
#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
pub fn key_matching_to_measure(
    direct: &[(&str, &str)],
) -> Result<impl FnMut() -> usize + use<>, String> {
    let direct: serde_json::Map<_, _> = direct
        .iter()
        .map(|(key, command)| ((*key).to_owned(), json!(command)))
        .collect();
    let config = crate::tiling::TilingConfig::from_namespace(Some(
        &json!({ "shortcuts": { "direct": direct } }),
    ))?;
    shortcuts::matching(&config.shortcuts)
}

pub(crate) fn desk_names(value: Option<&serde_json::Value>) -> Result<Vec<String>, String> {
    Ok(desk_config::Config::parse(value)?
        .named
        .into_iter()
        .map(|desk| desk.name)
        .collect())
}

/// Each Workspace's ID and name, in order, so Bench screens can show ID references by name.
pub(crate) fn desk_ids(
    value: Option<&serde_json::Value>,
) -> Result<Vec<serde_json::Value>, String> {
    Ok(desk_config::Config::parse(value)?
        .named
        .into_iter()
        .map(|desk| serde_json::json!({"id": desk.id, "name": desk.name}))
        .collect())
}

pub(crate) fn desk_colors(
    value: Option<&serde_json::Value>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let named = desk_config::Config::parse(value)?.named;
    Ok(named
        .iter()
        .enumerate()
        .filter_map(|(index, desk)| {
            Some((desk.name.clone(), desk_config::desk_color(&named, index)?))
        })
        .collect())
}

mod actions;
mod cli;
mod cli_choice;
mod click_back;
pub use cli::dispatch;
#[cfg(windows)]
mod console;
mod display_moves;
mod endpoint;
#[cfg(feature = "desktop-tests")]
pub(crate) use endpoint::wait_until_listening;
#[cfg(any(test, target_os = "macos"))]
mod focus;
#[cfg(any(test, target_os = "macos"))]
mod hand_over;
mod hooks;
#[cfg_attr(windows, path = "install_windows.rs")]
mod install;
mod last_choice;
mod quitting;
mod shortcuts;
#[cfg(any(test, windows))]
mod user_path;

use crate::tiling::actions::{Action, DeskVerb, Toward};
use crate::tiling::snap::Snap;
pub(crate) use desks::move_to;

struct Finish {
    announce: Option<crate::tiling::LayoutChange>,
    wake: bool,
}

#[derive(Clone, Copy)]
enum DeskRequest<'a> {
    Command {
        verb: DeskVerb,
        target: Option<&'a str>,
        no_wrap: bool,
        bench: bool,
        refuse_hidden: bool,
    },
    /// Selects a Workspace again without giving the focus to one of its windows.
    Reselect(&'a str),
    Restored(crate::tiling::WindowId),
    App(LeaderApp<'a>),
    #[cfg(any(target_os = "macos", test))]
    Window {
        id: crate::tiling::WindowId,
        early: bool,
    },
}

impl DeskRequest<'_> {
    fn is_for_bench(&self) -> bool {
        matches!(self, Self::Command { bench: true, .. })
    }

    fn unavailable(&self, error: impl Into<String>) -> Result<DeskOutcome, String> {
        match self {
            Self::Command { .. } | Self::Reselect(_) | Self::Restored(_) => Err(error.into()),
            #[cfg(any(target_os = "macos", test))]
            Self::Window { .. } => Err(error.into()),
            Self::App(_) => Ok(DeskOutcome::OpenApp),
        }
    }
}

#[derive(Clone, Copy)]
enum LeaderApp<'a> {
    #[cfg(any(target_os = "macos", test))]
    Bundle(&'a str),
    #[cfg(any(not(target_os = "macos"), test))]
    Local {
        app: &'a crate::runtime::action::AppId,
        windows: &'a [crate::tiling::WindowId],
    },
}

impl LeaderApp<'_> {
    #[cfg(any(target_os = "macos", test))]
    fn bundle(&self) -> Option<&str> {
        match self {
            Self::Bundle(id) => Some(id),
            #[cfg(any(not(target_os = "macos"), test))]
            Self::Local { .. } => None,
        }
    }

    fn windows(&self) -> &[crate::tiling::WindowId] {
        match self {
            #[cfg(any(target_os = "macos", test))]
            Self::Bundle(_) => &[],
            #[cfg(any(not(target_os = "macos"), test))]
            Self::Local { windows, .. } => windows,
        }
    }

    fn owns(&self, window: &crate::tiling::Observed) -> bool {
        match self {
            #[cfg(any(target_os = "macos", test))]
            Self::Bundle(app) => window
                .bundle_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(app.trim())),
            #[cfg(any(not(target_os = "macos"), test))]
            Self::Local { app, windows: [] } => {
                let wanted = crate::workspace::app_key(app);
                window
                    .app_ids
                    .iter()
                    .any(|id| crate::workspace::app_key(id) == wanted)
            }
            #[cfg(any(not(target_os = "macos"), test))]
            Self::Local { windows, .. } => windows.contains(&window.id),
        }
    }
}

#[cfg(any(not(target_os = "macos"), test))]
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct HiddenWindows {
    pub(crate) minimised: std::collections::BTreeSet<crate::tiling::WindowId>,
    pub(crate) elsewhere: std::collections::BTreeSet<crate::tiling::WindowId>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DeskOutcome {
    Done,
    OpenApp,
}

enum Event {
    Key(u32, bool),
    Command(Action, std::sync::mpsc::Sender<Result<(), String>>),
    /// A wheel, button or swipe binding a pointer source caught, and for a
    /// swipe's `bar-panel` command, whether it may only open or only close
    /// its panel.
    Gesture(
        shortcuts::Binding,
        Option<crate::tiling::gestures::PanelWay>,
    ),
    Wake,
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    BarChanged,
}

use crate::tiling::{
    FocusedWindowApp, Screen, Support, Tiler,
    isolation::{Isolation, Topology},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex};

/// What Nimble needs before it can see and move windows here: GNOME Wayland
/// needs Nimble's extension; elsewhere it is the system's permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    Accessibility,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    GnomeExtension,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Compositor(&'static str),
}

impl Access {
    #[cfg_attr(not(target_os = "linux"), allow(clippy::missing_const_for_fn))]
    pub(crate) fn current() -> Self {
        #[cfg(target_os = "linux")]
        if crate::gnome::in_gnome_wayland() {
            return Self::GnomeExtension;
        }
        #[cfg(target_os = "linux")]
        if let Some(session) = crate::wayland::session() {
            return Self::Compositor(session.name());
        }
        Self::Accessibility
    }

    const fn code(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
            Self::GnomeExtension => "gnomeExtension",
            Self::Compositor(_) => "compositor",
        }
    }

    /// "<subject> needs …", such as "Workspace recovery needs Nimble's GNOME
    /// extension. Turn it on …".
    fn needed_by(self, subject: &str) -> String {
        match self {
            Self::Accessibility => format!("{subject} needs Accessibility permission."),
            Self::GnomeExtension => format!(
                "{subject} needs Nimble's GNOME extension, which is off. Turn it on in Settings → Permissions or in GNOME's Extensions app."
            ),
            Self::Compositor(name) => format!(
                "{subject} needs {name}, which is not answering Nimble. Nimble tries again every few seconds."
            ),
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Observation {
    pub supported: bool,
    pub permission: bool,
    pub focused: Option<String>,
    pub displays: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rehide {
    Idle,
    /// Waiting for isolation to have a fresh display arrangement.
    Waiting,
    Ready,
}

struct State {
    observation: Observation,
    conflict: Option<String>,
    support: Support,
    screens: Vec<Screen>,
    focused_window_app: Option<FocusedWindowApp>,
    #[cfg(any(target_os = "macos", test))]
    focus_trail: focus::FocusTrail,
    #[cfg(any(target_os = "macos", test))]
    focus_change: Option<focus::FocusChange>,
    requested: bool,
    quitting: bool,
    paused: bool,
    /// Pausing, a display change and some edits bring every Workspace's
    /// windows back; this hides the others once hiding is ready.
    rehide: Rehide,
    /// Where the user clicked while `ClickBack` listened.
    click: Option<(i32, i32)>,
    rehide_tries: u8,
    /// The current Workspace moved to another display, or a new window's
    /// focus made it current; select it there.
    reselect_current: bool,
    tiling_config: crate::tiling::TilingConfig,
    tiling_unread: bool,
    known_displays: Option<Vec<crate::runtime::known_displays::KnownDisplay>>,
    desks: desks::Desks,
    actions: actions::Tracker,
    desk_error: Option<String>,
    workspace_edit_pending: bool,
    isolation: Isolation,
    isolation_reason: Option<String>,
    isolation_visibility: Option<String>,
    isolation_note: Option<String>,
    observed_topology: Option<Topology>,
    isolation_recovery_error: Option<String>,
    pending_exclusion_releases: Vec<PendingExclusionRelease>,
    blocked_release: Option<BlockedRelease>,
    recovery_error: Option<String>,
    login_management_reason: Option<String>,
    tiled: usize,
    tiling_error: Option<String>,
    shortcut_error: Option<String>,
    service_key_error: Option<String>,
    command_error: Option<String>,
    key_registration: command_log::Code,
    key_action_error: Option<String>,
    keys_held_until: Option<std::time::Instant>,
    pointer_moves: Result<(), String>,
    recipes: usize,
    #[cfg(test)]
    recipe_starts: usize,
    revision: u64,
}

fn arrangement(displays: &Value) -> Value {
    let mut displays = displays.clone();
    for display in displays.as_array_mut().into_iter().flatten() {
        if let Some(details) = display.as_object_mut() {
            details.remove("workArea");
            details.remove("bounds");
            details.remove("systemBottomInset");
        }
    }
    displays
}

impl State {
    fn screens(&self) -> &[Screen] {
        &self.screens
    }

    fn set_observation(&mut self, next: Observation) -> bool {
        let changed = next.displays != self.observation.displays;
        if changed {
            self.screens = crate::tiling::screens(&next.displays);
            crate::tiling::rules::set_display_dpi(&self.screens);
            if arrangement(&next.displays) == arrangement(&self.observation.displays) {
                self.isolation.retry_hiding();
            } else {
                self.isolation.reset_gate();
                self.rehide = Rehide::Waiting;
            }
        }
        self.observation = next;
        changed
    }

    #[cfg(all(test, target_os = "macos"))]
    fn set_displays(&mut self, displays: Value) {
        self.screens = crate::tiling::screens(&displays);
        self.observation.displays = displays;
    }

    fn ownership(&self) -> Ownership {
        if !self.observation.supported {
            Ownership::Unsupported
        } else if !self.requested || self.quitting {
            Ownership::Disabled
        } else if self.conflict.is_some() {
            Ownership::Conflict
        } else if !self.observation.permission {
            Ownership::PermissionRequired
        } else if self.recipes > 0 {
            Ownership::WorkspaceRecipe
        } else {
            Ownership::Manager
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn is_out_of_place(&self, id: crate::tiling::WindowId) -> bool {
        self.isolation.parked_frame(id).is_some()
            || (self.rehide == Rehide::Idle && self.desks.is_on_unselected_desk(id, self.screens()))
    }

    fn recovery_pending(&self) -> bool {
        self.isolation.needs_recovery() || !self.pending_exclusion_releases.is_empty()
    }

    fn tiling(&self) -> bool {
        self.ownership() == Ownership::Manager
            && !self.paused
            && !self.workspace_edit_pending
            && !self.tiling_unread
            && !self.recovery_pending()
    }

    /// Why a window or display command can't run while `tiling` is false: a
    /// code for `endpoint::explain`, or a sentence.
    fn tiling_refusal(&self) -> String {
        match self.ownership() {
            Ownership::Manager | Ownership::Disabled => {
                "Turn on and resume window management first.".into()
            }
            ownership => ownership.code().into(),
        }
    }

    fn keys_active(&self, now: std::time::Instant) -> bool {
        self.tiling() && self.keys_held_until.is_none_or(|until| now >= until)
    }

    fn key_scope(&self, now: std::time::Instant) -> shortcuts::Scope {
        if !self.support.automation || self.keys_held_until.is_some_and(|until| now < until) {
            shortcuts::Scope::Off
        } else if self.keys_active(now) {
            shortcuts::Scope::All
        } else {
            shortcuts::Scope::Nimble
        }
    }

    fn snapshot(&self) -> Value {
        let env = &self.observation;
        let support = self.support;
        let mode = if self.recovery_pending() {
            "recoveryPending"
        } else if self.tiling() {
            "isolated"
        } else {
            "focus"
        };
        let workspaces = if env.supported {
            self.desks.snapshot(self.screens())
        } else {
            json!([])
        };
        let mut snapshot = json!({"version":1,"revision":self.revision,"host":"running",
            "capabilities":{"management":env.supported,"tiling":env.supported,"desks":env.supported,"workspaces":env.supported,
                "layout":env.supported && support.layout,"drag":env.supported && support.drag,
                "animation":env.supported && support.animation,"automation":env.supported && support.automation,
                "pointer":env.supported && self.pointer_moves.is_ok()},
            "pointerUnavailable":self.pointer_moves.as_ref().err(),
            "permission":if env.supported {Some(env.permission)} else {None},"access":Access::current().code(),
            "enabled":self.requested,"ownership":self.ownership(),"conflict":self.conflict,
            "shortcutError":self.shortcut_error,"serviceKeyError":self.service_key_error,
            "keyActionError":self.key_action_error,"paused":self.paused,"tiledWindows":self.tiled,"tilingError":self.tiling_error,
            "recoveryError":self.isolation_recovery_error.as_ref().or(self.recovery_error.as_ref()),
            "pendingExclusionReleases":self.pending_exclusion_releases,
            "deskMode":mode,"deskFallbackReason":self.isolation_reason,
            "workspaceMode":mode,"workspaceFallbackReason":self.isolation_reason,
            "focusedApp":env.focused,"deskError":self.desk_error,"workspaceError":self.desk_error,
            "desks":workspaces,"workspaces":workspaces,"displays":env.displays});
        let app = self.focused_window_app.as_ref().filter(|app| {
            self.ownership() != Ownership::Manager
                || !app.window.is_some_and(|id| {
                    self.desks.belongs_to_other_desk(id)
                        || self.isolation.parked_frame(id).is_some()
                })
        });
        snapshot["focusedWindowAppName"] = json!(app.and_then(|app| app.name.as_deref()));
        snapshot["focusedWindowBundleId"] = json!(app.and_then(|app| app.bundle_id.as_deref()));
        if let Some(error) = &self.command_error {
            snapshot["commandError"] = json!(error);
        }
        if let Some(reason) = &self.login_management_reason {
            snapshot["loginManagementReason"] = json!(reason);
        }
        if crate::tiling::pointer::refused() {
            snapshot["moveDragRefused"] = json!(true);
        }
        if let Some(reason) = crate::tiling::pointer::swipes_unavailable() {
            snapshot["swipesUnavailable"] = json!(reason);
        }
        if self.tiling() {
            let clashes = crate::tiling::swipe_clashes::clashes(&self.tiling_config);
            if !clashes.is_empty() {
                snapshot["swipeClashes"] = json!(clashes);
            }
            let kept = crate::tiling::swipe_clashes::kept(&self.tiling_config);
            if !kept.is_empty() {
                snapshot["swipesKept"] = json!(kept);
            }
        }
        snapshot
    }
}

type BenchRunner = Box<dyn Fn(&str, Option<&str>) -> Result<(), String> + Send + Sync>;

type TilingReader = Box<dyn Fn() -> Result<crate::tiling::TilingConfig, String> + Send + Sync>;

type KnownDisplaysReader =
    Box<dyn Fn() -> Vec<crate::runtime::known_displays::KnownDisplay> + Send + Sync>;

struct TickConfig {
    known: Vec<crate::runtime::known_displays::KnownDisplay>,
    desks: Option<Result<desks::Config, String>>,
}

type TickConfigReader = Box<dyn Fn(bool) -> TickConfig + Send + Sync>;

type ChoiceWriter = Box<dyn Fn(bool) + Send + Sync>;
/// Saves a Workspace edit, as the Workspaces page does, and applies it.
type WorkspaceEditor = Box<dyn Fn(&Manager, &editor::Edit) -> Result<(), String> + Send + Sync>;

type ConflictCheck = Box<dyn Fn() -> Option<String> + Send + Sync>;

type Quitter = Box<dyn Fn() + Send + Sync>;

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
type BarSender = Box<dyn Fn(crate::bar::Workspaces) + Send + Sync>;

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Default)]
struct BarRows {
    send: std::sync::OnceLock<BarSender>,
    shown: Mutex<Option<crate::bar::Workspaces>>,
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
impl BarRows {
    fn show(&self, next: crate::bar::Workspaces) {
        let mut shown = self.shown.lock().unwrap();
        if shown.as_ref() != Some(&next) {
            if let Some(send) = self.send.get() {
                send(next.clone());
            }
            *shown = Some(next);
        }
    }

    fn show_early(&self, rows: impl FnOnce() -> Vec<crate::bar::Workspace>) {
        if self.shown.lock().unwrap().is_some() {
            self.show(crate::bar::Workspaces {
                managing: true,
                rows: rows(),
            });
        }
    }

    fn put_back(&self, now: impl FnOnce() -> crate::bar::Workspaces) {
        let shown = self.shown.lock().unwrap().is_some();
        if shown {
            self.show(now());
        }
    }

    fn forget(&self) {
        *self.shown.lock().unwrap() = None;
    }
}

type LayoutAnnouncer = Box<dyn Fn(crate::tiling::LayoutChange) + Send + Sync>;

#[derive(Default)]
struct CachedGestures {
    platform: Option<crate::runtime::action::Platform>,
    raw: BTreeMap<String, crate::tiling::rules::ShortcutValue>,
    parsed: Option<crate::tiling::gestures::Gestures>,
}

struct Manager {
    state: Mutex<State>,
    changed: Condvar,
    observe: Mutex<Box<dyn Fn() -> Observation + Send>>,
    read_desks: Box<dyn Fn() -> Result<desks::Config, String> + Send + Sync>,
    read_tiling: Option<TilingReader>,
    last_good_tiling: Option<TilingReader>,
    known_displays: Option<KnownDisplaysReader>,
    tick_config: Option<TickConfigReader>,
    tiling_read: std::sync::atomic::AtomicBool,
    run_bench: BenchRunner,
    events: std::sync::OnceLock<std::sync::mpsc::Sender<Event>>,
    subscribers: std::sync::atomic::AtomicUsize,
    tiler: Mutex<crate::tiling::Tiler>,
    action_results: actions::ResultStore,
    action_runner: std::sync::OnceLock<actions::ActionRunner>,
    action_debounce: std::time::Duration,
    command_log: Option<command_log::Log>,
    remember_choice: Option<ChoiceWriter>,
    edit_workspace: Option<WorkspaceEditor>,
    conflict_check: ConflictCheck,
    layout_announcer: LayoutAnnouncer,
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    bar_rows: BarRows,
    quit: std::sync::OnceLock<Quitter>,
    snapped: Mutex<crate::tiling::snap::Originals>,
    carried: Mutex<std::collections::BTreeSet<crate::tiling::WindowId>>,
    click_back: click_back::ClickBack,
    tiling_active: std::sync::atomic::AtomicBool,
    swipes_on: std::sync::atomic::AtomicBool,
    gestures: Mutex<CachedGestures>,
}

fn join_reasons(note: &Option<String>, visibility: &Option<String>) -> Option<String> {
    match (note, visibility) {
        (Some(note), Some(visibility)) => Some(format!("{note} {visibility}")),
        (note, visibility) => note.clone().or_else(|| visibility.clone()),
    }
}

impl Manager {
    #[cfg(test)]
    fn new(observe: impl Fn() -> Observation + Send + 'static) -> Self {
        Self::with_config(
            observe,
            || Ok(desks::Config::legacy()),
            Box::new(TestDesktop),
        )
    }

    fn with_config(
        observe: impl Fn() -> Observation + Send + 'static,
        read_desks: impl Fn() -> Result<desks::Config, String> + Send + Sync + 'static,
        desktop: Box<dyn crate::tiling::Desktop>,
    ) -> Self {
        let support = desktop.support();
        let observation = observe();
        let screens = crate::tiling::screens(&observation.displays);
        let mut desks = desks::Desks::default();
        let desk_error = match read_desks() {
            Ok(config) => {
                desks.config = config;
                None
            }
            Err(error) => Some(error),
        };
        Self {
            state: Mutex::new(State {
                observation,
                conflict: None,
                support,
                screens,
                focused_window_app: None,
                #[cfg(any(target_os = "macos", test))]
                focus_trail: focus::FocusTrail::default(),
                #[cfg(any(target_os = "macos", test))]
                focus_change: None,
                requested: false,
                quitting: false,
                paused: false,
                rehide: Rehide::Idle,
                click: None,
                rehide_tries: 0,
                reselect_current: false,
                tiling_config: crate::tiling::TilingConfig::default(),
                tiling_unread: false,
                known_displays: None,
                desks,
                actions: actions::Tracker::default(),
                desk_error,
                workspace_edit_pending: false,
                isolation: Isolation::default(),
                isolation_reason: None,
                isolation_visibility: Some(
                    "Waiting for a fresh Workspace visibility sample.".into(),
                ),
                isolation_note: None,
                observed_topology: None,
                isolation_recovery_error: None,
                pending_exclusion_releases: Vec::new(),
                blocked_release: None,
                recovery_error: None,
                login_management_reason: None,
                tiled: 0,
                tiling_error: None,
                shortcut_error: None,
                service_key_error: None,
                command_error: None,
                key_registration: command_log::Code::Idle,
                key_action_error: None,
                recipes: 0,
                #[cfg(test)]
                recipe_starts: 0,
                keys_held_until: None,
                pointer_moves: Err(crate::tiling::pointer::STUCK.into()),
                revision: 0,
            }),
            changed: Condvar::new(),
            observe: Mutex::new(Box::new(observe)),
            read_desks: Box::new(read_desks),
            read_tiling: None,
            last_good_tiling: None,
            known_displays: None,
            tick_config: None,
            tiling_read: Default::default(),
            run_bench: Box::new(
                |_, _| Err("Bench actions are unavailable in this session.".into()),
            ),
            subscribers: Default::default(),
            events: Default::default(),
            tiler: Mutex::new(crate::tiling::Tiler::new(desktop)),
            action_results: actions::ResultStore::default(),
            action_runner: std::sync::OnceLock::new(),
            action_debounce: actions::DEBOUNCE,
            command_log: None,
            remember_choice: None,
            edit_workspace: None,
            conflict_check: Box::new(|| None),
            layout_announcer: Box::new(|_change| {
                #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
                crate::bar::announce_layout(_change);
            }),
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            bar_rows: BarRows::default(),
            quit: std::sync::OnceLock::new(),
            snapped: Mutex::default(),
            carried: Mutex::default(),
            click_back: click_back::ClickBack::default(),
            tiling_active: std::sync::atomic::AtomicBool::new(false),
            swipes_on: std::sync::atomic::AtomicBool::new(false),
            gestures: Mutex::default(),
        }
    }

    fn sync_gesture_cache(&self, state: &State) {
        let active = state.tiling();
        self.tiling_active
            .store(active, std::sync::atomic::Ordering::Release);
        self.swipes_on.store(
            active && state.tiling_config.pointer.swipes,
            std::sync::atomic::Ordering::Release,
        );
        if !active {
            return;
        }
        let platform = crate::runtime::action::Platform::current();
        let mut cache = self.gestures.lock().unwrap_or_else(|p| p.into_inner());
        if cache.parsed.is_none()
            || cache.platform != Some(platform)
            || cache.raw != state.tiling_config.gestures
        {
            cache.raw = state.tiling_config.gestures.clone();
            cache.platform = Some(platform);
            cache.parsed = Some(crate::tiling::gestures::Gestures::new(&cache.raw, platform));
        }
    }

    fn with_conflict_check(
        mut self,
        check: impl Fn() -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.conflict_check = Box::new(check);
        self
    }

    fn check_conflict(&self) {
        let conflict = (self.conflict_check)();
        let mut state = self.state.lock().unwrap();
        if state.conflict != conflict {
            state.conflict = conflict;
            self.sync_gesture_cache(&state);
            state.revision += 1;
            self.notify_changed();
        }
    }

    fn init_action_runner(
        self: &std::sync::Arc<Self>,
        run_action_bench: impl Fn(&str, ActionBenchDone) -> Result<(), String> + Send + Sync + 'static,
    ) {
        self.init_action_runner_with(run_action_bench, actions::ActionExecutors::system);
    }

    fn init_action_runner_with(
        self: &std::sync::Arc<Self>,
        run_action_bench: impl Fn(&str, ActionBenchDone) -> Result<(), String> + Send + Sync + 'static,
        executors: impl FnOnce(
            actions::TargetRunner,
            actions::ResultCallback,
            actions::ResultCallback,
        ) -> actions::ActionExecutors,
    ) {
        let weak = std::sync::Arc::downgrade(self);
        let bench = std::sync::Arc::new(move |name: &str| {
            let guard = ActionBenchGuard::enter(&weak);
            run_action_bench(name, Box::new(move || drop(guard)))
        });
        let weak_notify = std::sync::Arc::downgrade(self);
        let on_result = std::sync::Arc::new(move || {
            if let Some(manager) = weak_notify.upgrade() {
                manager.update(|_| true);
            }
        });
        let weak_idle = std::sync::Arc::downgrade(self);
        let on_idle = std::sync::Arc::new(move || {
            if let Some(manager) = weak_idle.upgrade() {
                let mut state = manager.state.lock().unwrap();
                let (current, active) = (state.desks.focus().0.to_owned(), state.tiling());
                state.actions.end_batch(&current, active);
            }
        });
        let _ = self.action_runner.set(actions::ActionRunner::new(
            self.action_results.clone(),
            executors(bench, on_result, on_idle),
        ));
    }

    fn action_settle_at(&self) -> Option<std::time::Instant> {
        self.state.lock().unwrap().actions.settle_at()
    }

    fn poll_actions(&self, now: std::time::Instant) {
        let Some(runner) = self.action_runner.get() else {
            return;
        };
        let mut state = self.state.lock().unwrap();
        let active = state.tiling() && state.support.automation;
        if !active {
            state.actions.deactivate();
            drop(state);
            runner.clear_queued();
            return;
        }
        if let Some((from, to)) = state.actions.take_ready(now, active) {
            let batch = actions::ActionBatch::build(&state.desks.config.named, from, to);
            if runner.enqueue(batch) {
                state.actions.begin_batch();
            }
        }
    }

    fn with_tiling(
        mut self,
        read_tiling: impl Fn() -> Result<crate::tiling::TilingConfig, String> + Send + Sync + 'static,
    ) -> Self {
        self.read_tiling = Some(Box::new(read_tiling));
        self
    }

    fn with_last_good_tiling(
        mut self,
        last_good: impl Fn() -> Result<crate::tiling::TilingConfig, String> + Send + Sync + 'static,
    ) -> Self {
        self.last_good_tiling = Some(Box::new(last_good));
        self
    }

    fn read_tiling(&self) -> Option<Result<crate::tiling::TilingConfig, String>> {
        let read = self.read_tiling.as_ref()?;
        Some(
            read()
                .inspect(|_| self.mark_tiling_read())
                .or_else(|error| self.last_good_tiling().ok_or(error)),
        )
    }

    fn mark_tiling_read(&self) {
        self.tiling_read
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn last_good_tiling(&self) -> Option<crate::tiling::TilingConfig> {
        if self.tiling_read.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        self.last_good_tiling.as_ref()?().ok()
    }

    fn with_bench(
        mut self,
        run_bench: impl Fn(&str, Option<&str>) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        self.run_bench = Box::new(run_bench);
        self
    }

    fn with_known_displays(
        mut self,
        known_displays: impl Fn() -> Vec<crate::runtime::known_displays::KnownDisplay>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.known_displays = Some(Box::new(known_displays));
        self
    }

    fn with_tick_config(
        mut self,
        tick_config: impl Fn(bool) -> TickConfig + Send + Sync + 'static,
    ) -> Self {
        self.tick_config = Some(Box::new(tick_config));
        self
    }

    fn known_displays_at(
        &self,
        state: &State,
    ) -> Vec<crate::runtime::known_displays::KnownDisplay> {
        state
            .known_displays
            .clone()
            .unwrap_or_else(|| self.known_displays())
    }

    fn known_displays(&self) -> Vec<crate::runtime::known_displays::KnownDisplay> {
        self.known_displays
            .as_ref()
            .map_or_else(Vec::new, |read| read())
    }

    fn reread_tiling(&self, state: &mut State) -> bool {
        if let Some(Ok(tiling)) = self.read_tiling() {
            state.tiling_config = tiling;
            state.tiling_unread = false;
            self.sync_gesture_cache(state);
        }
        !state.tiling_unread
    }

    fn retry_exclusion_release(&self) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        self.reread_tiling(&mut state);
        state.blocked_release = None;
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        Self::check_isolation(&mut state, &mut tiler, &screens);
        drop(tiler);
        state.revision += 1;
        self.notify_changed();
        self.wake();
        if state.pending_exclusion_releases.is_empty() {
            Ok(())
        } else {
            Err(state
                .isolation_recovery_error
                .clone()
                .unwrap_or_else(|| "Some excluded windows are still parked.".into()))
        }
    }

    fn bench_command(&self, command: &str, target: Option<&str>) -> Result<(), String> {
        let result = (self.run_bench)(command, target);
        self.follow_pointer_after_command();
        result
    }

    fn announce_layout(&self, change: Option<crate::tiling::LayoutChange>) {
        if let Some(change) = change {
            (self.layout_announcer)(change);
        }
    }

    /// Names, on the bar of the display you are on, each new window a rule
    /// sent to a Workspace that isn't showing and that did not take focus.
    fn announce_sent_away(&self) {
        let mut state = self.state.lock().unwrap();
        let away = state.desks.take_sent_away();
        if away.is_empty() {
            return;
        }
        let screens = state.screens().to_vec();
        let view = state.desks.view(&screens);
        let here = state.desks.focus().0;
        let Some(display) = view.displays.get(here).cloned() else {
            return;
        };
        let layout = view.layouts.get(here).copied().unwrap_or_default();
        let tiler = self.tiler.lock().unwrap();
        let changes: Vec<_> = away
            .into_iter()
            .map(|(window, workspace)| crate::tiling::LayoutChange {
                display: display.clone(),
                previous: layout,
                layout,
                zone_layout_name: None,
                cycle: Vec::new(),
                sent: Some(crate::tiling::SentWindow {
                    window,
                    app: tiler
                        .observed
                        .iter()
                        .find(|w| w.id == window)
                        .map_or_else(|| "A window".to_owned(), |w| w.app_name.to_string()),
                    workspace,
                }),
                step: None,
                refused: None,
            })
            .collect();
        drop((tiler, state));
        for change in changes {
            (self.layout_announcer)(change);
        }
    }

    /// Moves a window a rule sent elsewhere to the Workspace you are on, and
    /// focuses it: what choosing the bar's notice does.
    /// Brings a window a rule sent away to the current Workspace and focuses it. A window
    /// hidden in a Workspace on another display first joins the Workspace that display shows,
    /// as a Bench does, so it can cross displays.
    fn bring_window_here(&self, id: crate::tiling::WindowId) -> Result<(), String> {
        let here = self.state.lock().unwrap().desks.focus().0.to_owned();
        let elsewhere = self.hidden_window(|_| Ok(id)).filter(|hidden| {
            let state = self.state.lock().unwrap();
            let sent = state.desks.parked_send(hidden.id, &here, state.screens());
            matches!(sent, desks::ParkedSend::Elsewhere(_))
        });
        if let Some(hidden) = &elsewhere {
            self.move_bench_window(hidden.id, &hidden.shown)?;
        }
        let brought = self.desk_action(DeskVerb::SendAndFollow, Some(&here), false, |_| {
            Ok(Some(id))
        });
        if let (Err(error), Some(hidden)) = (&brought, &elsewhere)
            && let Err(back) = self.move_bench_window(hidden.id, &hidden.home)
        {
            return Err(format!(
                "{error} Nimble could not put the window back in Workspace '{}'. {back}",
                hidden.home
            ));
        }
        brought?;
        self.tiler.lock().unwrap().focus(id)
    }

    /// The focused window, read before Nimble's window takes focus, for
    /// **New rule from this window**: its app, title and kind, and the rules
    /// that placed it.
    fn rule_source(&self) -> Option<RuleSource> {
        let config = self.state.lock().unwrap().tiling_config.clone();
        let mut tiler = self.tiler.lock().unwrap();
        if tiler.key_display().is_some() {
            return None;
        }
        let unlisted = tiler.focused_unlisted();
        let window = match &unlisted {
            Some(window) => window,
            None => {
                let id = tiler.focused()?;
                tiler.observed.iter().find(|window| window.id == id)?
            }
        };
        let traits = &window.traits;
        let kind = if traits.dialog {
            crate::tiling::WindowKind::Dialog
        } else if traits.fixed_size {
            crate::tiling::WindowKind::FixedSize
        } else {
            crate::tiling::WindowKind::Normal
        };
        Some(RuleSource {
            app_name: window.app_name.to_string(),
            title: traits.title.clone(),
            kind,
            placed_by: config.describe_matches(window.app()),
        })
    }

    fn notify_changed(&self) {
        self.changed.notify_all();
        crate::highlight::notify_context_changed();
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        if crate::bar::has_visible_panels()
            && let Some(tx) = self.events.get()
        {
            let _ = tx.send(Event::BarChanged);
        }
    }

    #[cfg(any(test, target_os = "macos"))]
    fn main_window_areas(
        &self,
        config: &crate::tiling::TilingConfig,
    ) -> Vec<crate::main_window::Area> {
        let state = self.state.lock().unwrap();
        state
            .screens()
            .iter()
            .map(|screen| crate::main_window::Area {
                id: screen.id.clone(),
                work_area: screen.work_area,
                tiling: config.tiling_area(&screen.id, &screen.name, screen.work_area),
                primary: screen.primary,
            })
            .collect()
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn show_in_bar(&self) {
        self.bar_rows.show(self.bar_workspaces());
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn bar_workspaces(&self) -> crate::bar::Workspaces {
        let state = self.state.lock().unwrap();
        if !state.ownership().keeps_workspaces() {
            return crate::bar::Workspaces::default();
        }
        crate::bar::Workspaces {
            managing: true,
            rows: state.desks.bar_rows(state.screens()),
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn bar_overview(&self) -> crate::bar::overview::Overview {
        use crate::bar::overview::{Overview, OverviewDisplay, OverviewWorkspace};
        use crate::tiling::{actions::DeskCommand, rules::ShortcutValue};
        let known = self.known_displays();
        let state = self.state.lock().unwrap();
        if !state.ownership().keeps_workspaces() {
            return Overview::default();
        }
        let screens = state.screens();
        let tiler = self.tiler.lock().unwrap();
        let config = &effective(&state.tiling_config, "", screens, &known);
        let mut keys = std::collections::BTreeMap::new();
        let layout_chord = shortcuts::choose_layout_chord(&config.shortcuts);
        for (chord, binding) in &config.shortcuts.direct {
            if let ShortcutValue::Command(text) = binding
                && let Some(command) = DeskCommand::parse(text)
                && command.command == DeskVerb::Switch
                && let Some(name) = command.desk
            {
                keys.entry(name).or_insert(chord);
            }
        }
        let mut displays = Vec::<OverviewDisplay>::new();
        for row in state.desks.bar_rows(screens) {
            let screen = screens
                .iter()
                .find(|screen| Some(&screen.id) == row.display_id.as_ref());
            let display = match displays
                .iter()
                .position(|display| display.id == row.display_id)
            {
                Some(index) => &mut displays[index],
                None => {
                    displays.push(OverviewDisplay {
                        id: row.display_id,
                        name: screen
                            .map_or_else(|| "Unassigned".into(), |screen| screen.name.clone()),
                        workspaces: Vec::new(),
                    });
                    displays.last_mut().unwrap()
                }
            };
            let layout = tiler.workspace_mode(screens, config, &row.name);
            display.workspaces.push(OverviewWorkspace {
                layout,
                zone_layout_name: (layout == crate::tiling::tree::Mode::Zones)
                    .then(|| tiler.workspace_zone_name(screens, config, &row.name)),
                layout_override: tiler.has_workspace_mode(&row.name),
                chord: keys.get(&row.name).map(|chord| (*chord).clone()),
                name: row.name,
                label: row.label,
                showing: row.showing,
                windows: row.windows,
            });
        }
        Overview {
            displays,
            layout_chord,
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn set_bar_workspace_layout(
        &self,
        workspace: &str,
        mode: Option<crate::tiling::tree::Mode>,
    ) -> Result<(), String> {
        let known = self.known_displays();
        let mut state = self.state.lock().unwrap();
        if state.workspace_edit_pending && state.ownership() == Ownership::Manager && !state.paused
        {
            return Err(EDIT_PENDING.into());
        }
        if state.ownership() == Ownership::WorkspaceRecipe {
            return Err(BENCH_RUNNING.into());
        }
        if !state.tiling() {
            return Err("Turn on and resume window management first.".into());
        }
        let screens = state.screens().to_vec();
        let config = effective(
            &state.tiling_config,
            &state.desks.config.overlay,
            &screens,
            &known,
        );
        let mut tiler = self.tiler.lock().unwrap();
        tiler.set_desks(state.desks.view(&screens));
        tiler.change_workspace_mode(&screens, &config, workspace, mode)?;
        let change = tiler.take_layout_change();
        if let Some(change) = &change {
            crate::statistics::count_layout(change.layout);
        }
        state.tiled = tiler.tiled();
        save_layout(&mut tiler, &state, &screens, "");
        state.revision += 1;
        drop((tiler, state));
        self.finish(Finish {
            announce: change,
            wake: true,
        });
        Ok(())
    }

    fn set_bench_layout(
        &self,
        workspace: &str,
        mode: crate::tiling::tree::Mode,
    ) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        if state.ownership() != Ownership::Manager {
            return Err(state.ownership().code().into());
        }
        if !state.tiling() || state.workspace_edit_pending {
            return Err(if state.paused {
                "Window management is paused.".into()
            } else {
                "Window management isn't ready.".into()
            });
        }
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        tiler.set_desks(state.desks.view(&screens));
        tiler.set_workspace_mode(workspace, mode)?;
        save_layout(&mut tiler, &state, &screens, "");
        state.revision += 1;
        drop((tiler, state));
        self.finish(Finish {
            announce: None,
            wake: true,
        });
        Ok(())
    }

    /// Puts a Bench's windows in their saved order within a Workspace.
    fn order_bench(
        &self,
        workspace: &str,
        identify: impl FnOnce(&mut crate::tiling::Tiler) -> Vec<crate::tiling::WindowId>,
    ) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        if state.ownership() != Ownership::Manager {
            return Err(state.ownership().code().into());
        }
        if !state.tiling() || state.workspace_edit_pending {
            return Err(if state.paused {
                "Window management is paused.".into()
            } else {
                "Window management isn't ready.".into()
            });
        }
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        tiler.set_desks(state.desks.view(&screens));
        let ids = identify(&mut tiler);
        if !tiler.order_windows(workspace, &ids)? {
            return Ok(());
        }
        save_layout(&mut tiler, &state, &screens, "");
        state.revision += 1;
        drop((tiler, state));
        self.finish(Finish {
            announce: None,
            wake: true,
        });
        Ok(())
    }

    fn finish(&self, closing: Finish) {
        self.announce_layout(closing.announce);
        self.notify_changed();
        if closing.wake {
            self.wake();
        }
    }

    fn wake(&self) {
        if let Some(tx) = self.events.get() {
            let _ = tx.send(Event::Wake);
        }
    }

    fn rejoin(&self, number: u64, release: impl FnOnce()) {
        let mut state = self.state.lock().unwrap();
        let mut tiler = self.tiler.lock().unwrap();
        let screens = crate::tiling::screens(&state.observation.displays);
        let desktop = tiler.desktop();
        #[cfg(target_os = "windows")]
        if let Ok(pid) = i32::try_from(std::process::id()) {
            let _ = desktop.identify(pid, &crate::tiling::WindowHandle::new(number));
        }
        let id = desktop
            .known_ids()
            .into_iter()
            .flatten()
            .find(|id| desktop.window_number(*id).map(u64::from) == Some(number));
        if let Some(id) = id
            && let Ok(frame) = desktop.live_frame(id)
            && let Some(screen) = crate::tiling::display_of(&screens, frame)
            && let Some(desk) = state.desks.active_on(&screen.id, &screens)
        {
            let desk = desk.to_owned();
            state.desks.assign(id, &desk);
        }
        release();
        drop(tiler);
        drop(state);
        self.wake();
    }

    fn management(&self, enable: bool) -> Result<(), String> {
        if enable {
            self.check_conflict();
        }
        let mut state = self.state.lock().unwrap();
        if enable {
            if state.workspace_edit_pending {
                return Err(EDIT_PENDING.into());
            }
            if state.quitting {
                return Err("quitting".into());
            }
            if !state.observation.supported {
                return Err("unsupported".into());
            }
            if state.conflict.is_some() {
                return Err("conflict".into());
            }
            if !state.observation.permission {
                return Err("permissionRequired".into());
            }
        }
        if enable && state.login_management_reason.take().is_some() {
            state.revision += 1;
            self.notify_changed();
        }
        if state.requested != enable || (!enable && state.paused) {
            if enable {
                state.rehide = Rehide::Waiting;
            }
            state.requested = enable;
            state.paused &= enable;
            if !enable {
                state.actions.deactivate();
                state.desks.pause_reopen();
                self.check_after_pause(&mut state);
            }
            self.sync_gesture_cache(&state);
            state.revision += 1;
            self.notify_changed();
        }
        drop(state);
        if !enable && let Some(runner) = self.action_runner.get() {
            runner.clear_queued();
        }
        self.remember_choice(enable);
        self.wake();
        Ok(())
    }

    fn remember_choice(&self, enabled: bool) {
        if let Some(remember) = &self.remember_choice {
            remember(enabled);
        }
    }

    #[cfg(any(test, not(target_os = "macos")))]
    fn resume_at_launch(&self, left_on: bool, login_launch: bool, opted_in: bool) {
        if left_on {
            self.manage_at_launch(login_launch, Ok(true), opted_in);
        }
    }

    fn record_keys(&self, recording: bool, on_screen: bool) {
        self.state.lock().unwrap().keys_held_until =
            (recording && on_screen).then(|| std::time::Instant::now() + RECORD_KEYS_FOR);
        self.wake();
    }

    fn pause(&self, pause: bool) {
        let mut state = self.state.lock().unwrap();
        // Pausing only means something while management is on; turning it
        // off already clears the pause.
        if state.paused != pause && (state.requested || !pause) {
            state.paused = pause;
            if pause {
                state.actions.deactivate();
                self.check_after_pause(&mut state);
            } else {
                state.rehide = Rehide::Waiting;
            }
            self.sync_gesture_cache(&state);
            state.revision += 1;
            self.notify_changed();
        }
        drop(state);
        if pause && let Some(runner) = self.action_runner.get() {
            runner.clear_queued();
        }
        self.wake();
    }

    fn check_after_pause(&self, state: &mut State) {
        state.isolation.require_recovery();
        let screens = state.screens().to_vec();
        Self::check_isolation(state, &mut self.tiler.lock().unwrap(), &screens);
    }

    fn release_excluded_parked(
        state: &mut State,
        tiler: &mut Tiler,
        screens: &[Screen],
    ) -> Result<(), String> {
        state.isolation.note_traits(&tiler.observed);
        let excluded_pending = state.isolation.pending_for_excluded(
            |app| state.tiling_config.excludes(app),
            ReleaseState::Releasing,
            None,
        );
        if excluded_pending.is_empty() {
            state.blocked_release = None;
            if !state.pending_exclusion_releases.is_empty() && !state.isolation.needs_recovery() {
                state.isolation_recovery_error = None;
            }
            state.pending_exclusion_releases.clear();
            return Ok(());
        }
        let seen = (
            state.tiling_config.clone(),
            state.observation.displays.clone(),
        );
        if let Some(blocked) = &state.blocked_release
            && blocked.rules.same_exclusions(&seen.0)
            && blocked.rules.float == seen.0.float
            && blocked.displays == seen.1
            && std::time::Instant::now() < blocked.retry_at
            && !state.pending_exclusion_releases.is_empty()
        {
            return Err(state
                .isolation_recovery_error
                .clone()
                .unwrap_or_else(|| "Some excluded windows are still parked.".into()));
        }
        if !state.observation.permission {
            let reason = Access::current().needed_by("Workspace recovery");
            state.pending_exclusion_releases = state.isolation.pending_for_excluded(
                |app| state.tiling_config.excludes(app),
                ReleaseState::Blocked,
                Some(&reason),
            );
            state.isolation_recovery_error = Some(reason.clone());
            return Err(reason);
        }
        if state.conflict.is_some() || state.recipes > 0 {
            let reason = "Workspace recovery is waiting for exclusive placement access.";
            state.pending_exclusion_releases = state.isolation.pending_for_excluded(
                |app| state.tiling_config.excludes(app),
                ReleaseState::Blocked,
                Some(reason),
            );
            state.isolation_recovery_error = Some(reason.into());
            return Err(reason.into());
        }
        let tiling_config = state.tiling_config.clone();
        match state.isolation.release_excluded(
            tiler.desktop(),
            screens,
            state.observed_topology.as_ref(),
            |app| tiling_config.excludes(app),
        ) {
            Ok(report) => {
                tiler.set_parked(&state.isolation);
                for id in report.released_ids {
                    tiler.release_window(screens, id);
                }
                state.pending_exclusion_releases.clear();
                state.blocked_release = None;
                if !state.isolation.needs_recovery() {
                    state.isolation_recovery_error = None;
                }
                Ok(())
            }
            Err((error, blocked)) => {
                tiler.set_parked(&state.isolation);
                state.blocked_release = Some(BlockedRelease {
                    rules: seen.0,
                    displays: seen.1,
                    retry_at: std::time::Instant::now() + RELEASE_RETRY,
                });
                state.pending_exclusion_releases = blocked;
                state.isolation_recovery_error = Some(error.clone());
                Err(error)
            }
        }
    }

    fn recover_isolation(
        state: &mut State,
        tiler: &mut Tiler,
        screens: &[Screen],
    ) -> Result<(), String> {
        let result = if !state.isolation.has_entries() {
            Ok(())
        } else if !state.observation.permission {
            Err(Access::current().needed_by("Workspace recovery"))
        } else if state.conflict.is_some() || (state.recipes > 0 && !state.quitting) {
            Err("Workspace recovery is waiting for exclusive placement access.".into())
        } else {
            state.isolation_visibility =
                Some("Waiting for a fresh Workspace visibility sample.".into());
            let topology = state.observed_topology.as_ref();
            if state.ownership() == Ownership::Manager && !state.paused {
                state
                    .isolation
                    .recover_to_hide_again(tiler.desktop(), screens, topology)
            } else {
                state.isolation.recover(tiler.desktop(), screens, topology)
            }
        };
        tiler.set_parked(&state.isolation);
        state.isolation_recovery_error = result.as_ref().err().cloned();
        let reason = state.isolation_recovery_error.as_deref();
        state.pending_exclusion_releases = state.isolation.pending_for_excluded(
            |app| state.tiling_config.excludes(app),
            if reason.is_some() {
                ReleaseState::Blocked
            } else {
                ReleaseState::Releasing
            },
            reason,
        );
        if result.is_ok() {
            let excluded_ids: std::collections::BTreeSet<_> = tiler
                .observed
                .iter()
                .filter(|w| state.tiling_config.excludes(w.app()))
                .map(|w| w.id)
                .collect();
            for &id in &excluded_ids {
                tiler.release_window(screens, id);
            }
        }
        result
    }

    fn check_isolation(
        state: &mut State,
        tiler: &mut Tiler,
        screens: &[Screen],
    ) -> Option<Topology> {
        let active = state.ownership() == Ownership::Manager && !state.paused;
        let topology = active.then(|| tiler.desktop().isolation_topology());
        if state
            .isolation
            .check_topology(topology.as_ref().and_then(|result| result.as_ref().ok()))
        {
            state.rehide = Rehide::Waiting;
        }
        if !active {
            state.isolation.require_recovery();
        }
        if state.isolation.has_entries() && !state.isolation.needs_recovery() {
            let _ = Self::release_excluded_parked(state, tiler, screens);
        }
        if state.isolation.needs_recovery() {
            let _ = Self::recover_isolation(state, tiler, screens);
        }
        state.isolation_note = None;
        let (topology, reason) = if !state.pending_exclusion_releases.is_empty() {
            (None, state.isolation_recovery_error.clone())
        } else {
            match topology {
                Some(Ok(topology)) if state.observed_topology.as_ref() != Some(&topology) => (
                    None,
                    Some("Waiting for a fresh display arrangement.".into()),
                ),
                Some(Ok(topology)) => match state.isolation.admission_for(
                    tiler.desktop().hiding(),
                    &topology,
                    screens,
                ) {
                    Ok(note) if tiler.ready_for_isolation() => {
                        state.isolation_note =
                            join_reasons(&note, &tiler.desktop().unmanaged_note());
                        (
                            Some(topology),
                            join_reasons(&state.isolation_note, &state.isolation_visibility),
                        )
                    }
                    Ok(_) => (
                        None,
                        Some("Waiting for the window manager's first placement sample.".into()),
                    ),
                    Err(reason) => (None, Some(reason)),
                },
                Some(Err(error)) => (None, Some(error)),
                None => (None, None),
            }
        };
        if topology.is_none() {
            state.isolation_visibility =
                Some("Waiting for a fresh Workspace visibility sample.".into());
        }
        state.isolation_reason = reason;
        topology
    }

    fn show_returned(
        state: &mut State,
        tiler: &mut Tiler,
        screens: &[Screen],
        topology: &Topology,
    ) {
        state
            .isolation
            .retry_waiting(tiler.desktop(), screens, topology);
        let kept = state.isolation.kept().len();
        let windows = std::mem::take(&mut tiler.observed);
        let in_view = state.isolation.take_returned(
            tiler.desktop(),
            topology,
            &state.desks.view(screens),
            &windows,
        );
        tiler.observed = windows;
        if state.isolation.kept().len() != kept {
            tiler.set_parked(&state.isolation);
        }
        state.desks.hide_later(in_view);
        if !state.isolation.holds_windows_back() {
            return;
        }
        let stale = tiler.desktop().stale();
        let view = state.desks.view(screens);
        let displays = state.isolation.displays_with_returned_windows(&view, |id| {
            !stale.contains(&id) && tiler.observed.iter().any(|window| window.id == id)
        });
        for display in displays {
            let result = state.isolation.switch(
                tiler.desktop(),
                crate::tiling::isolation::Switch {
                    selection_only: true,
                    topology: topology.clone(),
                    screens,
                    view: &view,
                    windows: &[],
                    display: &display,
                    transfers: &[],
                    unparked_transfers: &[],
                },
            );
            tiler.set_parked(&state.isolation);
            if let Err(error) = result {
                state.isolation.decline(error.clone());
                state.isolation_reason = Some(error);
                return;
            }
        }
    }

    /// Hides each new window a rule sent to a Workspace that isn't showing, in the tick
    /// that sent it, as `desk-send` does: a window on another display moves onto the
    /// display that Workspace is on, so it comes back there. A window that moved while
    /// hiding is tried again on the next tick.
    fn hide_sent_away(
        state: &mut State,
        tiler: &mut Tiler,
        screens: &[crate::tiling::Screen],
        topology: &Topology,
        config: &crate::tiling::TilingConfig,
    ) {
        let isolation = &state.isolation;
        let mut sent = state
            .desks
            .sent_to_hide(&tiler.with_full_screen(), screens, |id| {
                isolation.parked_frame(id).is_some()
            });
        let stale = tiler.desktop().stale();
        sent.retain(|(id, ..)| !stale.contains(id));
        if sent.is_empty() {
            return;
        }
        let mut by_display = std::collections::BTreeMap::<String, Vec<_>>::new();
        for (id, display, movement) in sent {
            by_display.entry(display).or_default().push((id, movement));
        }
        let candidates = tiler.isolation_candidates(config, screens);
        let view = state.desks.view(screens);
        for (display, windows) in by_display {
            if !windows
                .iter()
                .any(|(id, _)| candidates.iter().any(|window| window.id == *id))
            {
                continue;
            }
            let transfers = windows
                .iter()
                .filter_map(|(_, movement)| *movement)
                .collect::<Vec<_>>();
            let result = state.isolation.switch(
                tiler.desktop(),
                crate::tiling::isolation::Switch {
                    selection_only: true,
                    topology: topology.clone(),
                    screens,
                    view: &view,
                    windows: &candidates,
                    display: &display,
                    transfers: &transfers,
                    unparked_transfers: &[],
                },
            );
            tiler.set_parked(&state.isolation);
            state.desks.hide_later(state.isolation.take_unanswered());
            if let Err(error) = result
                && !crate::tiling::isolation::window_moved(&error)
                && !crate::tiling::isolation::app_not_answering(&error)
            {
                state.isolation.decline(error.clone());
                state.isolation_reason = Some(error);
                return;
            }
        }
    }

    fn report_desk_visibility(
        state: &mut State,
        tiler: &mut Tiler,
        screens: &[Screen],
        topology: &Topology,
    ) {
        let mut view = state.desks.view(screens);
        view.members.retain(|id, _| !state.desks.is_excluded(*id));
        state.isolation_visibility = if !tiler.desktop().fresh_isolation_snapshot() {
            Some("The Workspace’s Accessibility sample is incomplete.".into())
        } else if let Some(reason) = state.isolation.skipped_reason(&view) {
            Some(reason)
        } else if state.isolation.visible_inactive_windows(
            topology,
            &view,
            &tiler.isolation_candidates(&state.tiling_config, screens),
        ) {
            Some(
                "An inactive Workspace has a visible window. Switch to its Workspace to reconcile."
                    .into(),
            )
        } else {
            None
        };
        state.isolation_reason = join_reasons(&state.isolation_note, &state.isolation_visibility);
    }

    fn away(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.ownership() == Ownership::Manager && self.tiler.lock().unwrap().away()
    }

    fn refresh(&self) {
        if self.away() {
            return;
        }
        let read_desks = || (self.read_desks)();
        self.refresh_with(None, read_desks, true, |state, tiler| {
            if state.ownership() != Ownership::Manager {
                return Self::sample_window_app(state, tiler);
            }
            false
        });
    }

    /// Reads the desktop again while management is off and lacks access. The
    /// loop only refreshes for management that is on, so access granted in
    /// the meantime would otherwise go unseen until a restart.
    fn recheck_access(&self) {
        let waiting = {
            let state = self.state.lock().unwrap();
            state.ownership() == Ownership::Disabled && !state.observation.permission
        };
        if waiting {
            self.refresh();
        }
    }

    fn refresh_after_command(&self) {
        if self.away() {
            return;
        }
        self.follow_pointer_after_command();
        let next = (self.observe.lock().unwrap())();
        if next.displays != self.state.lock().unwrap().observation.displays {
            self.refresh();
            return;
        }
        self.update(|state| {
            let changed = next != state.observation;
            state.set_observation(next);
            let sampled = state.ownership() != Ownership::Manager
                && Self::sample_window_app(state, &mut self.tiler.lock().unwrap());
            changed || sampled
        });
    }

    fn sample_window_app_for(
        state: &mut State,
        tiler: &mut Tiler,
        focused: Option<crate::tiling::WindowId>,
    ) -> bool {
        if let Some(id) = focused
            && state.observation.supported
            && state.observation.permission
            && let Some(window) = tiler.observed.iter().find(|window| window.id == id)
        {
            let next = Some(crate::tiling::FocusedWindowApp {
                window: Some(window.id),
                name: (!window.app_name.is_empty()).then(|| window.app_name.to_string()),
                bundle_id: window.bundle_id.as_deref().map(str::to_owned),
                app_ids: window.app_ids.clone(),
            });
            let changed = next != state.focused_window_app;
            state.focused_window_app = next;
            return changed;
        }
        Self::sample_window_app(state, tiler)
    }

    fn sample_window_app(state: &mut State, tiler: &mut Tiler) -> bool {
        let next = if state.observation.supported && state.observation.permission {
            tiler.desktop().focused_window_app()
        } else {
            None
        };
        let changed = next != state.focused_window_app;
        state.focused_window_app = next;
        changed
    }

    fn refresh_with(
        &self,
        prefetched_tiling: Option<Option<crate::tiling::TilingConfig>>,
        read_desks: impl FnOnce() -> Result<desks::Config, String>,
        run_isolation: bool,
        after_refresh: impl FnOnce(&mut State, &mut Tiler) -> bool,
    ) {
        let observe = self.observe.lock().unwrap();
        let config = read_desks();
        let tiling_update = match prefetched_tiling {
            Some(prefetched) => prefetched,
            None => self.read_tiling().and_then(Result::ok),
        };
        let native_topology = || {
            self.tiler
                .lock()
                .unwrap()
                .desktop()
                .recovery_topology()
                .ok()
        };
        let before = native_topology();
        let next = observe();
        let observed_topology =
            before.filter(|topology| native_topology().as_ref() == Some(topology));
        self.update(|state| {
            let before_desk = state.desks.focus().0.to_owned();
            let mut changed = next != state.observation;
            let displays_changed = state.set_observation(next);
            state.observed_topology = observed_topology;
            if (run_isolation || state.ownership() != Ownership::Manager)
                && let Some(tiling) = tiling_update
                && (tiling != state.tiling_config || state.tiling_unread)
            {
                state.tiling_config = tiling;
                state.tiling_unread = false;
                changed = true;
            }
            let screens = state.screens().to_vec();
            match config {
                Ok(config) => {
                    self.follow_renames(state, &config);
                    let changed_config =
                        config != state.desks.config || state.workspace_edit_pending;
                    state.workspace_edit_pending = false;
                    changed |= changed_config || state.desk_error.is_some();
                    if changed_config {
                        state.isolation.reset_gate();
                        state.rehide = Rehide::Waiting;
                    }
                    state.reselect_current |= state.desks.replace_config(config, &screens);
                    state.desk_error = None;
                }
                Err(error) => {
                    changed |= state.desk_error.as_ref() != Some(&error);
                    state.desk_error = Some(error);
                }
            }
            if displays_changed && state.desks.reconcile_selection(&screens) {
                state.reselect_current = true;
            }
            let after_desk = state.desks.focus().0.to_owned();
            if before_desk != after_desk {
                if state.tiling() {
                    state.actions.rebase(Some(&after_desk));
                } else {
                    state.actions.deactivate();
                }
            }
            let before = (
                state.isolation.needs_recovery(),
                state.isolation_reason.clone(),
                state.isolation_recovery_error.clone(),
                state.pending_exclusion_releases.clone(),
            );
            let mut tiler = self.tiler.lock().unwrap();
            if run_isolation {
                Self::check_isolation(state, &mut tiler, &screens);
            }
            changed |= after_refresh(state, &mut tiler);
            changed
                || before
                    != (
                        state.isolation.needs_recovery(),
                        state.isolation_reason.clone(),
                        state.isolation_recovery_error.clone(),
                        state.pending_exclusion_releases.clone(),
                    )
        });
    }

    /// Keeps the windows, layout and history of each Workspace whose name
    /// changed in the configuration file.
    fn follow_renames(&self, state: &mut State, config: &desks::Config) {
        let renames = state.desks.config.renames(config);
        if renames.is_empty() {
            return;
        }
        let set_aside = |name: &str| format!("\0{name}");
        let taken: std::collections::BTreeSet<&str> = renames
            .iter()
            .map(|(_, new)| new.as_str())
            .filter(|new| {
                state
                    .desks
                    .config
                    .named
                    .iter()
                    .any(|desk| desk.name == *new)
            })
            .collect();
        let mut tiler = self.tiler.lock().unwrap();
        for name in &taken {
            self.rename_workspace(state, &mut tiler, name, &set_aside(name));
        }
        for (old, new) in &renames {
            if taken.contains(old.as_str()) {
                self.rename_workspace(state, &mut tiler, &set_aside(old), new);
            } else {
                self.rename_workspace(state, &mut tiler, old, new);
            }
        }
    }

    fn rename_workspace(&self, state: &mut State, tiler: &mut Tiler, old: &str, new: &str) {
        state.isolation.rename(old, new);
        state.desks.retarget(old, Some(new), false);
        state.actions.rename(old, new);
        self.action_results.rename(old, new);
        if let Some(desk) = state
            .desks
            .config
            .named
            .iter_mut()
            .find(|desk| desk.name == old)
        {
            desk.name = new.into();
        }
        tiler.rename_desk(old, new);
    }

    fn manage_at_launch(
        &self,
        login_launch: bool,
        start_at_login: Result<bool, String>,
        opted_in: bool,
    ) {
        self.refresh();
        self.check_conflict();
        self.update(|state| {
            let reason = match (login_launch, start_at_login) {
                (true, Err(error)) => Some(format!("Could not check Start at login: {error}")),
                (true, Ok(false)) => Some("Start at login is off.".into()),
                (true, Ok(true)) if !opted_in => {
                    Some("Resume window management at login is off.".into())
                }
                _ if state.recovery_pending()
                    && !(state.pending_exclusion_releases.is_empty()
                        && state.isolation.only_unreachable_windows_left()) =>
                {
                    Some("Workspace recovery was pending.".into())
                }
                _ if !state.observation.supported || !state.observation.permission => {
                    Some(Access::current().needed_by("Window management"))
                }
                _ => {
                    if let Some(app) = &state.conflict {
                        Some(format!("Another window manager was running: {app}."))
                    } else if state.recipes > 0 {
                        Some("A Bench was running.".into())
                    } else {
                        None
                    }
                }
            };
            if reason.is_none() {
                state.requested = true;
                state.rehide = Rehide::Waiting;
            }
            state.login_management_reason = reason;
            true
        });
    }

    fn recipe(&self, active: bool) {
        self.update(|state| {
            let idle = state.recipes == 0;
            if active {
                state.recipes += 1;
                #[cfg(test)]
                {
                    state.recipe_starts += 1;
                }
            } else {
                state.recipes = state.recipes.saturating_sub(1);
            }
            idle != (state.recipes == 0)
        });
    }

    /// The name of the Workspace an ID or name refers to; an unknown reference stays as written.
    fn resolve_workspace(&self, reference: &str) -> String {
        let state = self.state.lock().unwrap();
        state
            .desks
            .config
            .resolve_name(reference)
            .unwrap_or(reference)
            .to_owned()
    }

    fn desk_command(
        &self,
        command: DeskVerb,
        target: Option<&str>,
        no_wrap: bool,
    ) -> Result<(), String> {
        if command.moves_display() {
            return self.move_workspace_display(command, target);
        }
        self.execute_desk_action(
            DeskRequest::Command {
                verb: command,
                target,
                no_wrap,
                bench: false,
                refuse_hidden: true,
            },
            |_| Ok(None),
        )
        .map(|_| ())
    }

    /// Runs a Workspace command; with `toggle`, switching to the Workspace
    /// that already has focus goes back to the last one instead.
    fn desk_command_toggled(
        &self,
        command: DeskVerb,
        target: Option<&str>,
        no_wrap: bool,
        toggle: bool,
    ) -> Result<(), String> {
        if toggle
            && command == DeskVerb::Switch
            && let Some(reference) = target
        {
            let back = {
                let state = self.state.lock().unwrap();
                let config = &state.desks.config;
                let name = config.resolve_name(reference).unwrap_or(reference);
                let previous = state.desks.previous();
                state.desks.focus().0 == name
                    && previous != name
                    && config.named.iter().any(|desk| desk.name == previous)
                    && !state.desks.is_hidden(previous, state.screens())
            };
            if back {
                return self.desk_command(DeskVerb::Back, None, false);
            }
        }
        self.desk_command(command, target, no_wrap)
    }

    fn show_restored_window(&self) {
        let restored = {
            let state = self.state.lock().unwrap();
            if state.tiling() {
                self.tiler.lock().unwrap().restored_by_user()
            } else {
                None
            }
        };
        if let Some(window) = restored
            && let Err(error) =
                self.execute_desk_action(DeskRequest::Restored(window), |_| Ok(None))
        {
            eprintln!("Could not switch to the restored window's Workspace: {error}");
        }
    }

    fn desk_action(
        &self,
        command: DeskVerb,
        target: Option<&str>,
        bench: bool,
        identify: impl Fn(&mut crate::tiling::Tiler) -> Result<Option<crate::tiling::WindowId>, String>,
    ) -> Result<(), String> {
        self.execute_desk_action(
            DeskRequest::Command {
                verb: command,
                target,
                no_wrap: false,
                bench,
                refuse_hidden: !bench,
            },
            identify,
        )
        .map(|_| ())
    }

    fn opens_on_name(&self, reference: &str) -> Option<String> {
        let state = self.state.lock().unwrap();
        if state.ownership() != Ownership::Manager || state.paused {
            return None;
        }
        desk_config::opens_on_target(&state.desks.config, Some(reference))
    }

    #[cfg(any(target_os = "linux", target_os = "windows", test))]
    fn opens_on_elsewhere(&self, reference: &str) -> bool {
        self.opens_on_name(reference)
            .is_some_and(|name| name != self.state.lock().unwrap().desks.focus().0)
    }

    /// Switches to an Open app cut's Workspace before its app launches. Does nothing when the
    /// ID is unknown or Nimble isn't managing windows, so the app opens on the focused Workspace.
    fn switch_for_opens_on(&self, reference: &str) -> Result<(), String> {
        match self.opens_on_name(reference) {
            Some(name) => self
                .execute_desk_action(
                    DeskRequest::Command {
                        verb: DeskVerb::Switch,
                        target: Some(&name),
                        no_wrap: false,
                        bench: false,
                        refuse_hidden: false,
                    },
                    |_| Ok(None),
                )
                .map(|_| ()),
            None => Ok(()),
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn leader_app(&self, bundle_id: &str) -> Result<DeskOutcome, String> {
        self.execute_desk_action(DeskRequest::App(LeaderApp::Bundle(bundle_id)), |_| Ok(None))
    }

    #[cfg(any(not(target_os = "macos"), test))]
    fn show_leader_app(
        &self,
        app: &crate::runtime::action::AppId,
        windows: &[crate::tiling::WindowId],
    ) -> Result<DeskOutcome, String> {
        self.execute_desk_action(DeskRequest::App(LeaderApp::Local { app, windows }), |_| {
            Ok(None)
        })
    }

    #[cfg(any(not(target_os = "macos"), test))]
    fn hidden_windows(&self) -> HiddenWindows {
        let state = self.state.lock().unwrap();
        let minimised = state.isolation.parked_ids();
        let mut elsewhere = minimised.clone();
        if state.tiling() {
            elsewhere.extend(state.desks.windows_elsewhere(state.screens()));
        }
        HiddenWindows {
            minimised,
            elsewhere,
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn note_focus(
        state: &mut State,
        tiler: &mut Tiler,
        isolated: bool,
        focused: Option<crate::tiling::WindowId>,
    ) {
        let owner = focused
            .and_then(|id| tiler.desktop().focus_owner_of(id))
            .filter(|owner| state.focus_trail.rests_on(*owner))
            .or_else(|| tiler.desktop().focus_owner());
        let change = state.focus_trail.sample(owner, std::time::Instant::now());
        state.focus_change = change
            .filter(|change| isolated && state.tiling() && state.is_out_of_place(change.window));
    }

    #[cfg(any(target_os = "macos", test))]
    fn follow_focus(&self) {
        let Some(change) = self.state.lock().unwrap().focus_change.take() else {
            return;
        };
        if !change.chosen_by_user(self.tiler.lock().unwrap().desktop()) {
            return;
        }
        std::thread::sleep(focus::FOCUS_SETTLE);
        if !change.chosen_by_user(self.tiler.lock().unwrap().desktop()) {
            return;
        }
        if let Err(error) = self.execute_desk_action(
            DeskRequest::Window {
                id: change.window,
                early: false,
            },
            |_| Ok(None),
        ) {
            eprintln!("Could not switch to the focused window's Workspace: {error}");
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn follow_choice(&self) -> bool {
        let change = {
            let mut state = self.state.lock().unwrap();
            let mut tiler = self.tiler.lock().unwrap();
            let known: Vec<_> = tiler.observed.iter().map(|window| window.id).collect();
            let focused = tiler.desktop().focus_owner().and_then(|owner| owner.window);
            if focused.is_none() || tiler.desktop().frontmost(&known) != focused {
                return false;
            }
            Self::note_focus(&mut state, &mut tiler, true, None);
            state
                .focus_change
                .take()
                .filter(|change| change.chosen_by_user(tiler.desktop()))
        };
        let Some(change) = change else {
            return true;
        };
        let request = DeskRequest::Window {
            id: change.window,
            early: true,
        };
        if let Err(error) = self.execute_desk_action(request, |_| Ok(None)) {
            eprintln!("Could not switch to the chosen window's Workspace: {error}");
        }
        let mut state = self.state.lock().unwrap();
        let mut tiler = self.tiler.lock().unwrap();
        if state.isolation.finish_reveal(tiler.desktop()) {
            state.rehide = Rehide::Waiting;
        }
        tiler.set_parked(&state.isolation);
        true
    }

    fn execute_desk_action(
        &self,
        request: DeskRequest<'_>,
        identify: impl Fn(&mut crate::tiling::Tiler) -> Result<Option<crate::tiling::WindowId>, String>,
    ) -> Result<DeskOutcome, String> {
        let bench = request.is_for_bench();
        let mut result = self.try_desk_action(request, bench, &identify);
        for _ in 1..MOVING_ATTEMPTS {
            if result.as_ref().err().is_none_or(|e| e != WINDOW_MOVING) {
                break;
            }
            result = self.try_desk_action(request, true, &identify);
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        if result.is_err() {
            self.bar_rows.put_back(|| self.bar_workspaces());
        }
        result.map_err(|error| {
            if error == WINDOW_MOVING && !bench {
                WINDOW_MOVING_FOR_COMMAND.into()
            } else {
                error
            }
        })
    }

    fn try_desk_action(
        &self,
        request: DeskRequest<'_>,
        wait_until_still: bool,
        identify: impl Fn(&mut crate::tiling::Tiler) -> Result<Option<crate::tiling::WindowId>, String>,
    ) -> Result<DeskOutcome, String> {
        let mut _layout_change: Option<crate::highlight::LayoutChange> = None;
        let mut state = self.state.lock().unwrap();
        let (command, target, no_wrap, bench) = match request {
            DeskRequest::Command {
                verb,
                target,
                no_wrap,
                bench,
                ..
            } => (verb.code(), target, no_wrap, bench),
            DeskRequest::Reselect(desk) => ("desk-switch", Some(desk), false, false),
            DeskRequest::Restored(_) => ("desk-switch", None, false, false),
            DeskRequest::App(_) if state.ownership() != Ownership::Manager || state.paused => {
                return Ok(DeskOutcome::OpenApp);
            }
            #[cfg(any(target_os = "macos", test))]
            DeskRequest::Window { id, .. } if !state.tiling() || !state.is_out_of_place(id) => {
                return Ok(DeskOutcome::Done);
            }
            DeskRequest::App(_) => ("desk-switch", None, false, false),
            #[cfg(any(target_os = "macos", test))]
            DeskRequest::Window { .. } => ("desk-switch", None, false, false),
        };
        #[cfg(any(target_os = "macos", test))]
        let requested_app = match request {
            DeskRequest::App(app) => app.bundle().map(str::to_owned),
            DeskRequest::Window { id, .. } => state.isolation.parked_app(id).map(str::to_owned),
            DeskRequest::Command { .. } | DeskRequest::Reselect(_) | DeskRequest::Restored(_) => {
                None
            }
        };
        if state.ownership() != Ownership::Manager {
            return Err(state.ownership().code().into());
        }
        if state.workspace_edit_pending {
            return request.unavailable(EDIT_PENDING);
        }
        if bench && state.paused {
            return Err("Window management is paused.".into());
        }
        let screens = state.screens().to_vec();
        if !self.reread_tiling(&mut state) {
            return request.unavailable(TILING_UNREAD);
        }
        // A command may name its Workspace by ID or by name; the manager works with names.
        let resolved_target = target.map(|reference| {
            state
                .desks
                .config
                .resolve_name(reference)
                .unwrap_or(reference)
                .to_owned()
        });
        let target = resolved_target.as_deref();
        let mut tiler = self.tiler.lock().unwrap();
        if let Err(error) = tiler.check_returned() {
            return request.unavailable(error);
        }
        #[cfg(target_os = "macos")]
        if matches!(request, DeskRequest::Window { .. }) && _layout_change.is_none() {
            _layout_change = tiler.desktop().layout_change();
        }
        #[cfg(any(target_os = "macos", test))]
        if let DeskRequest::Window { id, early: true } = request {
            let State {
                isolation,
                observed_topology,
                ..
            } = &mut *state;
            if isolation.reveal_early(tiler.desktop(), id, observed_topology.as_ref()) {
                tiler.expect_revealed(id);
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(bundle_id) = &requested_app
            && let Some(parked_bundle) = state.isolation.parked_bundle(bundle_id)
        {
            if _layout_change.is_none() {
                _layout_change = tiler.desktop().layout_change();
            }
            crate::tiling::macos::unhide_app(parked_bundle);
        }
        state.isolation.retry_hiding();
        let topology = Self::check_isolation(&mut state, &mut tiler, &screens);
        if state.recovery_pending() {
            return request
                .unavailable("Restore the pending Workspace windows before changing Workspaces.");
        }
        #[cfg(any(target_os = "macos", test))]
        if let (Some(bundle_id), Some(topology)) = (&requested_app, &topology) {
            if _layout_change.is_none() {
                _layout_change = tiler.desktop().layout_change();
            }
            state
                .isolation
                .repark_visible_app(tiler.desktop(), bundle_id, topology)?;
        }
        let known = self.known_displays_at(&state);
        let effective_config = effective(
            &state.tiling_config,
            &state.desks.config.overlay,
            &screens,
            &known,
        );
        tiler.set_overlay(overlay_in_force(
            &state.tiling_config,
            &state.desks.config.overlay,
        ));
        tiler.set_dialog_rules(&state.tiling_config);
        adopt_reassigned(&mut tiler, &mut state.desks, &screens);
        let sent = identify(&mut tiler)?;
        if sent.is_some_and(|id| state.isolation.parked_frame(id).is_some()) {
            let id = sent.expect("a parked window was identified");
            match state
                .desks
                .parked_send(id, target.unwrap_or_default(), &screens)
            {
                desks::ParkedSend::Already => return Ok(DeskOutcome::Done),
                desks::ParkedSend::SameDisplay if topology.is_some() => {}
                desks::ParkedSend::SameDisplay => {
                    return Err(state.isolation_reason.clone().unwrap_or_else(|| {
                        "The window is in a hidden Workspace that can't be changed yet.".into()
                    }));
                }
                desks::ParkedSend::Elsewhere(desk) => {
                    return Err(format!(
                        "The window is in the hidden Workspace '{desk}' on another display. Switch to '{desk}', then run the Bench again."
                    ));
                }
            }
        }
        let mut desks = state.desks.clone();
        let settled = if wait_until_still && topology.is_some() {
            tiler.desktop().settle()
        } else {
            Ok(true)
        };
        let sampled = settled.and_then(|retry| tiler.sample_every_app().map(|()| retry));
        let retry_if_moved = match sampled {
            Ok(retry) => retry,
            Err(error) => {
                if topology.is_some() {
                    state.isolation.decline(error.clone());
                    state.isolation_reason = Some(error.clone());
                    state.revision += 1;
                    self.notify_changed();
                }
                return request.unavailable(error);
            }
        };
        let known_windows = tiler.known_ids();
        if let Some(known) = &known_windows
            && state.isolation.forget_closed(tiler.desktop(), known)
        {
            tiler.set_parked(&state.isolation);
        }
        desks.prune(known_windows);
        let windows = tiler.with_full_screen().into_owned();
        desks.update_exclusions(&windows, &effective_config);
        desks.update_placements(&windows, &effective_config);
        desks.set_laid_out(tiler.windows_in_strips());
        let focused = tiler.focused();
        if bench
            && sent.is_some_and(|id| {
                tiler
                    .observed
                    .iter()
                    .any(|w| w.id == id && effective_config.excludes_by_rule(w.app()))
            })
        {
            return Err("Excluded · not positioned".into());
        }
        let waiting = desks.waiting(
            &tiler.observed,
            &screens,
            tiler.held_newcomers(),
            tiler.unshown(),
        );
        desks.observe_with_mode(
            &windows,
            focused.or_else(|| tiler.focused_full_screen()),
            &screens,
            topology.is_some(),
            &waiting,
        );
        if bench
            && sent.is_some_and(|id| {
                !tiler.observed.iter().any(|window| window.id == id)
                    && tiler.desktop().minimised(id) == Ok(true)
            })
        {
            return Err(WINDOW_MINIMISED.into());
        }
        if let DeskRequest::Command {
            refuse_hidden: true,
            ..
        } = request
            && let Some((label, display)) = desks.hidden_target(command, target, &screens)
        {
            let refused = format!("{label} needs {}", display_name(display, &known));
            let view = desks.view(&screens);
            let here = desks.focus().0;
            let layout = view.layouts.get(here).copied().unwrap_or_default();
            let notice = view
                .displays
                .get(here)
                .map(|display| crate::tiling::LayoutChange {
                    display: display.clone(),
                    previous: layout,
                    layout,
                    zone_layout_name: None,
                    cycle: Vec::new(),
                    sent: None,
                    step: None,
                    refused: Some(refused.clone()),
                });
            drop((tiler, state));
            self.announce_layout(notice);
            return Err(format!("{refused}."));
        }
        let switch = match request {
            DeskRequest::Command { .. } | DeskRequest::Reselect(_) => desks.switch(
                command,
                target,
                no_wrap,
                &windows,
                sent.or(focused),
                &screens,
            ),
            DeskRequest::Restored(window) => {
                let Some(desk) = desks.member(window).map(str::to_owned) else {
                    return Ok(DeskOutcome::Done);
                };
                desks.switch_to_window(&desk, window, &windows, &screens)
            }
            _ => {
                let wanted = |window: &crate::tiling::Observed| match request {
                    DeskRequest::App(app) => app.owns(window),
                    #[cfg(any(target_os = "macos", test))]
                    DeskRequest::Window { id, .. } => window.id == id,
                    DeskRequest::Command { .. }
                    | DeskRequest::Reselect(_)
                    | DeskRequest::Restored(_) => false,
                };
                let named = match &request {
                    DeskRequest::App(app) => app.windows(),
                    _ => &[],
                };
                let stale = tiler.desktop().stale();
                let observed =
                    |id: crate::tiling::WindowId| tiler.observed.iter().any(|w| w.id == id);
                let candidates = tiler
                    .observed
                    .iter()
                    .filter(|window| !stale.contains(&window.id) && wanted(window))
                    .map(|window| {
                        let visible = state.isolation.parked_frame(window.id).is_none()
                            && crate::tiling::display_of(&screens, window.frame).is_some();
                        (window.id, visible)
                    })
                    .chain(
                        named
                            .iter()
                            .filter(|&&id| !observed(id))
                            .map(|&id| (id, false)),
                    );
                let Some((desk, window, visible)) = desks.app_window(candidates, &screens) else {
                    return Ok(DeskOutcome::OpenApp);
                };
                if desks.is_selected(desk, &screens) {
                    if !observed(window) {
                        return Ok(DeskOutcome::OpenApp);
                    }
                    if visible {
                        return Ok(if tiler.focus(window).is_ok() {
                            DeskOutcome::Done
                        } else {
                            DeskOutcome::OpenApp
                        });
                    }
                }
                if topology.is_none() && state.isolation.parked_frame(window).is_some() {
                    return Err(state.isolation_reason.clone().unwrap_or_else(|| {
                        "Nimble couldn't restore the app's Workspace window.".into()
                    }));
                }
                let desk = desk.to_owned();
                desks.switch_to_window(&desk, window, &windows, &screens)
            }
        }?;
        let Some(mut switch) = switch else {
            return Ok(DeskOutcome::Done);
        };
        switch
            .moves
            .retain(|movement| tiler.observed.iter().any(|window| window.id == movement.id));
        if _layout_change.is_none() {
            _layout_change = tiler.desktop().layout_change();
        }
        let (overlay_moves, transfers) = switch
            .moves
            .iter()
            .copied()
            .partition::<Vec<_>, _>(|movement| desks.member(movement.id).is_none());
        if let Some(topology) = &topology {
            let view = desks.view(&screens);
            let candidates = tiler.isolation_candidates(&effective_config, &screens);
            if sent.is_some_and(|id| {
                !desks.is_excluded(id) && !candidates.iter().any(|window| window.id == id)
            }) {
                return Err("Nimble can't move this Bench window into its Workspace.".into());
            }
            let unparked_transfers = tiler
                .observed
                .iter()
                .filter(|window| {
                    desks.is_excluded(window.id)
                        && switch.moves.iter().any(|movement| movement.id == window.id)
                })
                .cloned()
                .collect::<Vec<_>>();
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            self.bar_rows.show_early(|| desks.bar_rows(&screens));
            let result = state.isolation.switch(
                tiler.desktop(),
                crate::tiling::isolation::Switch {
                    selection_only: matches!(
                        command,
                        "desk-switch" | "desk-back" | "desk-next" | "desk-previous"
                    ),
                    topology: topology.clone(),
                    screens: &screens,
                    view: &view,
                    windows: &candidates,
                    display: &switch.display,
                    transfers: &switch.moves,
                    unparked_transfers: &unparked_transfers,
                },
            );
            tiler.set_parked(&state.isolation);
            if let Err(error) = result {
                if retry_if_moved && crate::tiling::isolation::window_moved(&error) {
                    return Err(WINDOW_MOVING.into());
                }
                if crate::tiling::isolation::app_not_answering(&error) {
                    return Err(error);
                }
                state.isolation.decline(error.clone());
                state.isolation_reason = Some(error.clone());
                state.revision += 1;
                self.notify_changed();
                return Err(error);
            }
            desks.hide_later(state.isolation.take_unanswered());
            let transferred = switch
                .moves
                .iter()
                .filter(|movement| {
                    state.isolation.parked_frame(movement.id).is_none()
                        && candidates.iter().any(|window| window.id == movement.id)
                        && view.members.contains_key(&movement.id)
                })
                .copied()
                .collect::<Vec<_>>();
            tiler.record_transfers(&transferred);
        } else if let Err(error) = tiler.place(&transfers, &screens) {
            return match tiler.undo(&transfers) {
                Ok(()) => Err(error),
                Err(undo) => Err(format!(
                    "{error} Could not undo the transfer: {undo} Choose Bring all windows back to retry recovery."
                )),
            };
        }
        let stale = tiler.desktop().stale();
        let overlay_moves = overlay_moves
            .into_iter()
            .filter(|movement| !stale.contains(&movement.id))
            .collect::<Vec<_>>();
        if tiler.place(&overlay_moves, &screens).is_err() {
            let _ = tiler.undo(&overlay_moves);
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        self.bar_rows.show_early(|| desks.bar_rows(&screens));
        let focus_result = if sent.is_none() && !matches!(request, DeskRequest::Reselect(_)) {
            tiler.raise_for_switch(&switch.raise, switch.focus);
            match switch.focus {
                Some(id) => tiler.focus(id),
                None => {
                    tiler.leave_hidden_focus();
                    Ok(())
                }
            }
        } else {
            Ok(())
        };
        let confirmed_focus = sent.is_none()
            && !matches!(request, DeskRequest::Reselect(_))
            && focus_result.is_ok()
            && tiler.desktop().confirms_focus();
        let focused = if confirmed_focus && let Some(id) = switch.focus {
            Some(id)
        } else {
            tiler.focused()
        };
        desks.acknowledge_focus(focused.or_else(|| tiler.focused_full_screen()));
        tiler.set_desks(desks.view(&screens));
        if state.tiling() {
            let retiled = if topology.is_some() && switch.moves.is_empty() {
                tiler.retile_sampled_with_focus(&screens, Some(&effective_config), Some(focused))
            } else {
                tiler.retile_with_focus(&screens, Some(&effective_config), Some(focused))
            };
            match retiled {
                Ok(()) => state.tiled = tiler.tiled(),
                Err(error) if topology.is_some() => {
                    tiler.set_desks(state.desks.view(&screens));
                    state.isolation.decline(error.clone());
                    state.isolation_reason = Some(error.clone());
                    state.revision += 1;
                    self.notify_changed();
                    return Err(error);
                }
                Err(_) => {}
            }
        }
        if !bench && command != "desk-send" && sent.is_none() {
            let elsewhere = |id| {
                tiler
                    .desktop()
                    .live_frame(id)
                    .ok()
                    .and_then(|frame| crate::tiling::display_of(&screens, frame))
                    .is_some_and(|screen| screen.id != switch.display)
            };
            let empty = switch.focus.is_none() && focused.is_some_and(elsewhere);
            match screens.iter().find(|screen| screen.id == switch.display) {
                Some(screen) if empty => tiler.step_onto(screen),
                _ => tiler.leave_key_display(),
            }
        }
        state.desks = desks;
        if let Some(topology) = &topology {
            Self::report_desk_visibility(&mut state, &mut tiler, &screens, topology);
        }
        adopt_reassigned(&mut tiler, &mut state.desks, &screens);
        if confirmed_focus {
            Self::sample_window_app_for(&mut state, &mut tiler, focused);
        } else {
            Self::sample_window_app(&mut state, &mut tiler);
        }
        #[cfg(any(target_os = "macos", test))]
        {
            let owner = if confirmed_focus {
                focused
                    .and_then(|id| tiler.desktop().focus_owner_of(id))
                    .or_else(|| tiler.desktop().focus_owner())
            } else {
                tiler.desktop().focus_owner()
            };
            state.focus_trail.switched(owner, std::time::Instant::now());
        }
        let current_desk = state.desks.focus().0.to_owned();
        let tiling = state.tiling();
        state.actions.observe(
            &current_desk,
            tiling,
            std::time::Instant::now(),
            self.action_debounce,
        );
        state.revision += 1;
        drop((tiler, state));
        self.finish(Finish {
            announce: None,
            wake: !bench,
        });
        match request {
            DeskRequest::App(app) if app.windows().is_empty() => focus_result?,
            #[cfg(any(target_os = "macos", test))]
            DeskRequest::Window { .. } => focus_result?,
            _ => drop(focus_result),
        }
        Ok(DeskOutcome::Done)
    }

    #[cfg(test)]
    fn hook_focus(&self) -> hooks::Sample {
        let state = self.state.lock().unwrap();
        let tiler = self.tiler.lock().unwrap();
        Self::hook_sample(&state, &tiler, None)
    }

    fn hook_sample(
        state: &State,
        tiler: &Tiler,
        focused: Option<Option<crate::tiling::WindowId>>,
    ) -> hooks::Sample {
        match state.ownership() {
            Ownership::Manager => {}
            Ownership::Unsupported | Ownership::Disabled => return hooks::Sample::Off,
            _ => return hooks::Sample::Yielded,
        }
        let (desk, window) = state.desks.focus();
        let bundle_id = state.observation.focused.clone();
        let excluded = match focused {
            Some(focused) => focused
                .and_then(|id| tiler.observed.iter().find(|window| window.id == id))
                .filter(|window| state.tiling_config.excludes(window.app())),
            None => tiler.focused_excluded(&state.tiling_config),
        };
        if let Some(excluded) = excluded {
            return hooks::Sample::Focused(hooks::Focus {
                desk: desk.to_owned(),
                window: Some(excluded.id),
                app: excluded.app_name.to_string(),
                bundle_id: hooks::local_app_id(excluded.bundle_id.as_deref(), &excluded.app_ids)
                    .or(bundle_id)
                    .unwrap_or_default(),
            });
        }
        if let Some(focused_app) = state.focused_window_app.as_ref()
            && focused.unwrap_or_else(|| tiler.focused()).is_none()
            && state.tiling_config.excludes(focused_app.app())
        {
            return hooks::Sample::Focused(hooks::Focus {
                desk: desk.to_owned(),
                window: focused_app.window,
                app: focused_app.name.clone().unwrap_or_default(),
                bundle_id: hooks::local_app_id(
                    focused_app.bundle_id.as_deref(),
                    &focused_app.app_ids,
                )
                .or(bundle_id)
                .unwrap_or_default(),
            });
        }
        let app = tiler
            .observed
            .iter()
            .find(|w| Some(w.id) == window)
            .or_else(|| {
                tiler
                    .observed
                    .iter()
                    .find(|w| bundle_id.is_some() && w.bundle_id.as_deref() == bundle_id.as_deref())
            });
        hooks::Sample::Focused(hooks::Focus {
            desk: desk.to_owned(),
            window,
            app: app
                .map(|w| w.app_name.to_string())
                .or_else(|| tiler.front_app_name(bundle_id.as_deref()?))
                .unwrap_or_default(),
            bundle_id: app
                .and_then(|w| hooks::local_app_id(w.bundle_id.as_deref(), &w.app_ids))
                .or(bundle_id)
                .unwrap_or_default(),
        })
    }

    fn bench_frame(
        &self,
        identify: impl FnOnce(&mut crate::tiling::Tiler) -> Result<crate::tiling::WindowId, String>,
        place: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        if !self.reread_tiling(&mut state) {
            return Err(TILING_UNREAD.into());
        }
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        adopt_reassigned(&mut tiler, &mut state.desks, &screens);
        let topology = Self::check_isolation(&mut state, &mut tiler, &screens);
        if state.recovery_pending() {
            return Err(
                "Restore the pending Workspace windows before placing a Bench window.".into(),
            );
        }
        let id = identify(&mut tiler);
        if state.isolation.has_entries()
            && id
                .as_ref()
                .map_or(true, |&id| state.isolation.parked_frame(id).is_some())
        {
            return Err(
                "Bring back the parked Workspace windows before using saved placement.".into(),
            );
        }
        let id = id.ok();
        if !screens.is_empty() && tiler.sample().is_ok() {
            let State {
                desks,
                tiling_config,
                ..
            } = &mut *state;
            desks.prune(tiler.known_ids());
            desks.update_exclusions(&tiler.observed, tiling_config);
            desks.update_placements(&tiler.observed, tiling_config);
            let waiting = desks.waiting(
                &tiler.observed,
                &screens,
                tiler.held_newcomers(),
                tiler.unshown(),
            );
            desks.observe_with_mode(
                &tiler.observed,
                tiler.focused(),
                &screens,
                topology.is_some(),
                &waiting,
            );
        }
        if let Some(id) = id
            && tiler
                .observed
                .iter()
                .any(|w| w.id == id && state.tiling_config.excludes_by_rule(w.app()))
        {
            return Err("Excluded · not positioned".into());
        }
        let result = place();
        if let Some(id) = id {
            tiler.acknowledge_placement(id);
        }
        state.revision += 1;
        self.notify_changed();
        result
    }

    fn hidden_window(
        &self,
        identify: impl FnOnce(&mut crate::tiling::Tiler) -> Result<crate::tiling::WindowId, String>,
    ) -> Option<HiddenWindow> {
        let mut state = self.state.lock().unwrap();
        if state.ownership() != Ownership::Manager
            || state.paused
            || !self.reread_tiling(&mut state)
        {
            return None;
        }
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        Self::check_isolation(&mut state, &mut tiler, &screens);
        if state.recovery_pending() {
            return None;
        }
        let id = identify(&mut tiler).ok()?;
        state.isolation.parked_frame(id)?;
        let view = state.desks.view(&screens);
        let home = view.members.get(&id)?.clone();
        let display = view.displays.get(&home)?.clone();
        let shown = view.selected.get(&display)?.clone();
        let floating = tiler.floats_window(id, &state.tiling_config);
        Some(HiddenWindow {
            id,
            home,
            display,
            shown,
            floating,
        })
    }

    fn move_bench_window(&self, id: crate::tiling::WindowId, desk: &str) -> Result<(), String> {
        self.desk_action(DeskVerb::Send, Some(desk), true, |_| Ok(Some(id)))
    }

    fn send_bench(
        &self,
        desk: &str,
        identify: impl Fn(&mut crate::tiling::Tiler) -> Result<crate::tiling::WindowId, String>,
    ) -> Result<(), String> {
        // A Bench slot may name its Workspace by ID or by name.
        let resolved = self.resolve_workspace(desk);
        let desk = resolved.as_str();
        let elsewhere = self.hidden_window(&identify).filter(|hidden| {
            let state = self.state.lock().unwrap();
            let sent = state.desks.parked_send(hidden.id, desk, state.screens());
            matches!(sent, desks::ParkedSend::Elsewhere(_))
        });
        if let Some(hidden) = &elsewhere {
            self.move_bench_window(hidden.id, &hidden.shown)?;
        }
        let sent = self.desk_action(DeskVerb::Send, Some(desk), true, |tiler| {
            identify(tiler).map(Some)
        });
        if let (Err(error), Some(hidden)) = (&sent, &elsewhere)
            && let Err(back) = self.move_bench_window(hidden.id, &hidden.home)
        {
            return Err(format!(
                "{error} Nimble could not put the window back in Workspace '{}'. {back}",
                hidden.home
            ));
        }
        sent
    }

    fn select_bench(&self, desk: &str) -> Result<(), String> {
        self.desk_action(DeskVerb::Switch, Some(desk), true, |_| Ok(None))
    }

    /// After a Bench run, moves focus off a window it left in a hidden Workspace, to the
    /// window `desk-send` would have focused. Never switches Workspaces.
    fn focus_visible_after_bench(&self) {
        let mut state = self.state.lock().unwrap();
        if state.ownership() != Ownership::Manager || state.paused || state.recovery_pending() {
            return;
        }
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        let Ok(focused) = tiler.desktop().focused() else {
            return;
        };
        let Some(target) = state
            .desks
            .focus_away_from_hidden(focused, &tiler.observed, &screens)
        else {
            return;
        };
        if let Err(error) = tiler.focus(target) {
            eprintln!("Could not focus a visible window after the Bench: {error}");
            return;
        }
        state.desks.acknowledge_focus(tiler.focused());
        #[cfg(any(target_os = "macos", test))]
        {
            let owner = tiler.desktop().focus_owner();
            state.focus_trail.switched(owner, std::time::Instant::now());
        }
        state.revision += 1;
        self.notify_changed();
    }

    fn place_bench(
        &self,
        frame: crate::tiling::Rect,
        identify: impl Fn(&mut crate::tiling::Tiler) -> Result<crate::tiling::WindowId, String>,
        place: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let Some(hidden) = self.hidden_window(&identify) else {
            return self.bench_frame(identify, place);
        };
        let same_display = {
            let state = self.state.lock().unwrap();
            let (x, y) = frame.centre();
            state
                .screens()
                .iter()
                .any(|screen| screen.id == hidden.display && screen.work_area.contains(x, y))
        };
        if same_display && !hidden.floating {
            return Ok(());
        }
        self.move_bench_window(hidden.id, &hidden.shown)?;
        let placed = self.bench_frame(identify, place);
        if same_display || placed.is_err() {
            self.move_bench_window(hidden.id, &hidden.home)?;
        }
        placed
    }

    fn recover(&self, sweep: bool) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        if !state.observation.supported {
            return Err("unsupported".into());
        }
        state.requested = false;
        state.paused = false;
        self.sync_gesture_cache(&state);
        state.actions.deactivate();
        state.desks.pause_reopen();
        self.remember_choice(false);
        if let Some(runner) = self.action_runner.get() {
            runner.clear_queued();
        }
        let mut tiler = self.tiler.lock().unwrap();
        let journalled = state.isolation.has_entries();
        let restrict_sweep = journalled || state.isolation.used();
        if !sweep && !tiler.has_placements() && !journalled {
            state.revision += 1;
            self.notify_changed();
            return Ok(());
        }
        let result = (|| {
            let rules_read = self.reread_tiling(&mut state);
            let screens = state.screens().to_vec();
            state.isolation.require_recovery();
            Self::recover_isolation(&mut state, &mut tiler, &screens)?;
            if !state.observation.permission {
                return Err(Access::current().needed_by("Recovery"));
            }
            if state.recipes > 0 {
                return Err("A Bench is running.".into());
            }
            if state.conflict.is_some() {
                return Err("Another window manager owns placement.".into());
            }
            let config = state.tiling_config.clone();
            tiler.set_overlay(&state.desks.config.overlay);
            tiler.set_dialog_rules(&config);
            if sweep && !restrict_sweep && rules_read {
                tiler.collect_stranded(&screens, &config)?;
            }
            tiler.run(crate::tiling::Command::Restore, &screens, &config)?;
            Ok(())
        })();
        drop(tiler);
        if result.is_ok() {
            state.tiled = 0;
            state.tiling_error = None;
        }
        state.recovery_error = if state.isolation_recovery_error.is_none() {
            result.as_ref().err().cloned()
        } else {
            None
        };
        state.revision += 1;
        self.notify_changed();
        result
    }

    fn exit(&self) -> Result<(), String> {
        {
            let mut state = self.state.lock().unwrap();
            if !state.observation.supported {
                return Ok(());
            }
            if !state.quitting {
                let screens = state.screens().to_vec();
                let tiler = self.tiler.lock().unwrap();
                if let Err(error) =
                    tiler.save_restart(&screens, state.desks.view(&screens), state.desks.focus().0)
                {
                    eprintln!("Could not save the tiling layout before quitting: {error}");
                }
            }
            state.quitting = true;
            state.requested = false;
            state.paused = false;
            self.sync_gesture_cache(&state);
            state.actions.deactivate();
            if let Some(runner) = self.action_runner.get() {
                runner.clear_queued();
            }
            if !state.isolation.has_entries() {
                self.tiler.lock().unwrap().desktop().release(None);
                return Ok(());
            }
        }
        self.refresh();
        self.tiler.lock().unwrap().desktop().release(None);
        self.state
            .lock()
            .unwrap()
            .isolation_recovery_error
            .clone()
            .map_or(Ok(()), Err)
    }

    /// Undoes `exit` after an update that did not install, so Nimble manages
    /// windows again if it did before.
    fn resume_after_failed_install(&self, managing: bool) -> Result<(), String> {
        {
            let mut state = self.state.lock().unwrap();
            state.quitting = false;
            self.sync_gesture_cache(&state);
        }
        if managing {
            self.management(true)
        } else {
            Ok(())
        }
    }

    fn tick(
        &self,
        refresh: bool,
        config: &mut crate::tiling::TilingConfig,
        settings: impl FnOnce() -> Result<crate::tiling::TilingConfig, String>,
    ) -> hooks::Sample {
        if self.away() {
            return hooks::Sample::Yielded;
        }
        let mut sample = hooks::Sample::Off;
        let mut layout_change = None;
        let debounce = self.action_debounce;
        let read_config = |with_workspaces: bool| match &self.tick_config {
            Some(read) => read(with_workspaces),
            None => TickConfig {
                known: self.known_displays(),
                desks: None,
            },
        };
        let fallback = || self.last_good_tiling();
        if refresh {
            let known = std::cell::OnceCell::new();
            let read_desks = || {
                let TickConfig {
                    known: names,
                    desks,
                } = read_config(true);
                let _ = known.set(names);
                desks.unwrap_or_else(|| (self.read_desks)())
            };
            let prefetched = settings().inspect(|_| self.mark_tiling_read());
            let refresh_tiling = prefetched
                .as_ref()
                .ok()
                .cloned()
                .or_else(|| self.last_good_tiling());
            let mut prefetched = Some(prefetched);
            let tile = |state: &mut State, tiler: &mut Tiler| {
                // `refresh_with` skips its own tiling update here, so report a
                // newly read tiling config as a change, as it would have.
                let tiling_changed = state.ownership() == Ownership::Manager
                    && prefetched.as_ref().is_some_and(|read| {
                        read.as_ref().is_ok_and(|tiling| {
                            *tiling != state.tiling_config || state.tiling_unread
                        })
                    });
                state.click = self.click_back.take();
                let (next, changed, change) = Self::tile_state(
                    state,
                    tiler,
                    config,
                    || prefetched.take().unwrap(),
                    fallback,
                    known.get().map(Vec::as_slice).unwrap_or_default(),
                    debounce,
                );
                self.listen_for_click(state);
                sample = next;
                layout_change = change;
                let sampled = match tiler.tick_focus() {
                    Some(focused) => Self::sample_window_app_for(state, tiler, focused),
                    None => Self::sample_window_app(state, tiler),
                };
                sampled || changed || tiling_changed
            };
            self.refresh_with(Some(refresh_tiling), read_desks, false, tile);
        } else {
            let known = read_config(false).known;
            let settings = || settings().inspect(|_| self.mark_tiling_read());
            self.update(|state| {
                state.click = self.click_back.take();
                let (next, changed, change) = Self::tile_state(
                    state,
                    &mut self.tiler.lock().unwrap(),
                    config,
                    settings,
                    fallback,
                    &known,
                    debounce,
                );
                self.listen_for_click(state);
                sample = next;
                layout_change = change;
                changed
            });
        }
        self.announce_layout(layout_change);
        self.announce_sent_away();
        #[cfg(any(target_os = "macos", test))]
        self.follow_focus();
        self.rehide_after_resume();
        self.reselect_moved_current();
        sample
    }

    /// Switches to a current Workspace that a new window's focus or a move to
    /// another display made current, so its windows show there and that
    /// display's other Workspace's windows hide.
    fn reselect_moved_current(&self) {
        let desk = {
            let mut state = self.state.lock().unwrap();
            if !std::mem::take(&mut state.reselect_current) || !state.tiling() {
                return;
            }
            state.desks.focus().0.to_owned()
        };
        let _ = self.desk_command(DeskVerb::Switch, Some(&desk), false);
    }

    /// Selects each display's Workspace again, as a switch does, so windows
    /// that came back are hidden without the user switching. The focus moves
    /// to the current Workspace only when the window that has it is hidden.
    fn listen_for_click(&self, state: &State) {
        let kept = state.desks.focus_off_current(state.screens());
        self.click_back.listen(state.tiling() && kept.is_some());
    }

    /// Notes a click with the primary button, when one is listened for.
    #[cfg_attr(windows, allow(dead_code))]
    fn clicked(&self, at: impl FnOnce() -> Option<(i32, i32)>) {
        if self.click_back.clicked(at) {
            self.wake();
        }
    }

    fn rehide_after_resume(&self) {
        let (desks, current, previous, focus_hides) = {
            let mut state = self.state.lock().unwrap();
            if state.rehide != Rehide::Ready || !state.tiling() {
                return;
            }
            state.rehide = Rehide::Idle;
            state.reselect_current = false;
            let screens = state.screens().to_vec();
            let current = state.desks.focus().0.to_owned();
            let tiler = self.tiler.lock().unwrap();
            let focus_hides = tiler
                .focused()
                .or_else(|| tiler.focused_full_screen())
                .filter(|id| !state.desks.is_excluded(*id))
                .and_then(|id| state.desks.member(id))
                .is_some_and(|desk| !state.desks.is_selected(desk, &screens));
            drop(tiler);
            let mut desks = state
                .desks
                .view(&screens)
                .selected
                .into_values()
                .filter(|desk| *desk != current)
                .collect::<Vec<_>>();
            desks.push(current.clone());
            let previous = state.desks.previous().to_owned();
            (desks, current, previous, focus_hides)
        };
        for desk in desks {
            let selected = if desk == current && focus_hides {
                self.desk_command(DeskVerb::Switch, Some(&desk), false)
            } else {
                self.execute_desk_action(DeskRequest::Reselect(&desk), |_| Ok(None))
                    .map(|_| ())
            };
            if let Err(error) = selected {
                let mut state = self.state.lock().unwrap();
                state.desks.set_current(current);
                if state.rehide == Rehide::Idle {
                    if crate::tiling::windows_returning(&error) {
                        state.rehide = Rehide::Ready;
                    } else if (error == WINDOW_MOVING_FOR_COMMAND
                        || crate::tiling::isolation::app_not_answering(&error))
                        && state.rehide_tries + 1 < REHIDE_TRIES
                    {
                        state.rehide_tries += 1;
                        state.rehide = Rehide::Ready;
                    }
                }
                break;
            }
        }
        // Selecting again is not a switch the user made.
        self.state.lock().unwrap().desks.set_previous(previous);
    }

    #[cfg(test)]
    fn tile(
        &self,
        config: &mut crate::tiling::TilingConfig,
        settings: impl FnOnce() -> Result<crate::tiling::TilingConfig, String>,
    ) -> hooks::Sample {
        self.tick(false, config, settings)
    }

    fn tile_state(
        state: &mut State,
        tiler: &mut Tiler,
        config: &mut crate::tiling::TilingConfig,
        settings: impl FnOnce() -> Result<crate::tiling::TilingConfig, String>,
        fallback: impl FnOnce() -> Option<crate::tiling::TilingConfig>,
        known: &[crate::runtime::known_displays::KnownDisplay],
        action_debounce: std::time::Duration,
    ) -> (hooks::Sample, bool, Option<crate::tiling::LayoutChange>) {
        use crate::tiling::Command;
        let mut error = None;
        let mut layout_change = None;
        if state.known_displays.as_deref() != Some(known) {
            state.known_displays = Some(known.to_vec());
        }
        if state.ownership() == Ownership::Manager {
            let mut apply = |state: &mut State, next: crate::tiling::TilingConfig| {
                if next != *config {
                    let mut layout = config.clone();
                    layout.hooks = next.hooks.clone();
                    layout.exclude = next.exclude.clone();
                    layout.built_in_exclusions = next.built_in_exclusions.clone();
                    layout.problems = next.problems.clone();
                    if layout != next {
                        state.isolation.retry_hiding();
                    }
                    *config = next;
                }
                if state.tiling_config != *config {
                    state.tiling_config = config.clone();
                }
                state.tiling_unread = false;
            };
            match settings() {
                Ok(next) => apply(state, next),
                Err(failure) => match fallback() {
                    Some(last_good) => {
                        apply(state, last_good);
                        error = Some(format!(
                            "{failure} Nimble is using the last good copy until it's fixed."
                        ));
                    }
                    None if state.tiling_unread => {
                        error = Some(format!("{failure} {TILING_UNREAD}"))
                    }
                    None => {
                        let held = state.tiling_config.clone();
                        apply(state, held);
                        error = Some(failure);
                    }
                },
            }
        }
        let screens = state.screens().to_vec();
        let before = (
            state.tiled,
            state.tiling_error.clone(),
            state.desks.summary(&screens),
            state.isolation.needs_recovery(),
            state.isolation_reason.clone(),
            state.isolation_recovery_error.clone(),
            state.pending_exclusion_releases.clone(),
        );
        let topology = Self::check_isolation(state, tiler, &screens);
        if state.rehide == Rehide::Waiting && topology.is_some() && state.tiling() {
            state.rehide = Rehide::Ready;
            state.rehide_tries = 0;
        }
        if !state.requested && !state.recovery_pending() {
            tiler.desktop().release(None);
        }
        let restoring = state.tiling() && !screens.is_empty() && tiler.restart.pending.is_some();
        if restoring && let Some(saved) = &tiler.restart.pending {
            state
                .desks
                .restore_selection(&screens, &saved.selected, &saved.current);
            state.actions.rebase(Some(state.desks.focus().0));
        }
        tiler.set_recall(state.desks.reopen_recall());
        let overlay = overlay_in_force(&state.tiling_config, &state.desks.config.overlay);
        tiler.set_overlay(overlay);
        tiler.set_dialog_rules(&state.tiling_config);
        tiler.set_desks(state.desks.view(&screens));
        let config = effective_ref(config, overlay, &screens, known);
        let command = Command::Tick {
            active: state.tiling(),
        };
        let mut tick_focus = None;
        let mut follow_error = None;
        let result = tiler.run(command, &screens, &config).and_then(|tiled| {
            tick_focus = tiler.tick_focus();
            if state.ownership() == Ownership::Manager
                && !state.recovery_pending()
                && !state.tiling_unread
            {
                if state.paused {
                    let _ = tiler.sample()?;
                }
                let known = tiler.known_ids();
                if let Some(known) = &known
                    && state.isolation.forget_closed(tiler.desktop(), known)
                {
                    tiler.set_parked(&state.isolation);
                }
                state.desks.prune(known);
                {
                    let windows = tiler.with_full_screen();
                    state.desks.update_exclusions(&windows, &config);
                    state.desks.update_placements(&windows, &config);
                }
                if !screens.is_empty() {
                    state.desks.note_shapes(|| tiler.shapes(&screens));
                }
                adopt_reassigned(tiler, &mut state.desks, &screens);
                if tiler.take_zone_placement_changed() {
                    save_layout(tiler, state, &screens, " after dropping a window");
                }
                layout_change = tiler.take_layout_change();
                let focused = tick_focus.unwrap_or_else(|| tiler.focused());
                let in_front = focused.or_else(|| tiler.focused_full_screen());
                if restoring && tiler.restart.pending.is_none() {
                    state.desks.acknowledge_focus(in_front);
                }
                if let Some((x, y)) = state.click.take()
                    && let Some(kept) = state.desks.focus_off_current(&screens)
                    && focused == Some(kept)
                    && tiler
                        .observed
                        .iter()
                        .any(|window| window.id == kept && window.frame.contains(x, y))
                {
                    state.desks.acknowledge_focus(None);
                    tiler.leave_key_display();
                }
                let waiting = state.desks.waiting(
                    &tiler.observed,
                    &screens,
                    tiler.held_newcomers(),
                    tiler.unshown(),
                );
                let shown_by_focus = state.desks.observe_with_mode(
                    &tiler.with_full_screen(),
                    in_front,
                    &screens,
                    topology.is_some(),
                    &waiting,
                );
                state.reselect_current |= shown_by_focus && topology.is_some();
                if !state.paused
                    && let Some(topology) = &topology
                {
                    Self::show_returned(state, tiler, &screens, topology);
                    Self::hide_sent_away(state, tiler, &screens, topology, &config);
                }
                if !state.paused {
                    state.desks.set_laid_out(tiler.windows_in_strips());
                    let stale = tiler.desktop().stale();
                    let mut moves = state.desks.follow_answering(
                        &screens,
                        &tiler.managed_observed(&config),
                        &stale,
                    );
                    moves.retain(|m| {
                        !tiler.just_tiled(m.id) && state.isolation.parked_frame(m.id).is_none()
                    });
                    follow_error = tiler.place(&moves, &screens).err();
                }
                if let Some(topology) = &topology {
                    Self::report_desk_visibility(state, tiler, &screens, topology);
                }
            } else if state.ownership() != Ownership::Manager {
                state.desks.pause_reopen();
            }
            Ok(tiled)
        });
        match result {
            Ok(tiled) => state.tiled = tiled,
            Err(e) => {
                if state.isolation.has_entries() && !state.isolation.needs_recovery() {
                    state.isolation.decline(e.clone());
                    state.isolation_reason = Some(e.clone());
                }
                error = Some(e);
            }
        }
        state.tiling_error = error.or(follow_error);
        let pointer_moves = tiler.desktop().pointer_moves();
        let pointer_changed = pointer_moves != state.pointer_moves;
        state.pointer_moves = pointer_moves;
        if let Some(focused) = tick_focus {
            Self::follow_pointer(state, tiler, focused, false);
        }
        if Self::hovering_with(state, tiler) {
            tiler.refresh_hover(state.screens());
        }
        #[cfg(any(target_os = "macos", test))]
        Self::note_focus(state, tiler, topology.is_some(), tick_focus.flatten());
        let changed = pointer_changed
            || before
                != (
                    state.tiled,
                    state.tiling_error.clone(),
                    state.desks.summary(&screens),
                    state.isolation.needs_recovery(),
                    state.isolation_reason.clone(),
                    state.isolation_recovery_error.clone(),
                    state.pending_exclusion_releases.clone(),
                );
        let current_desk = state.desks.focus().0.to_owned();
        let tiling = state.tiling();
        state.actions.observe(
            &current_desk,
            tiling,
            std::time::Instant::now(),
            action_debounce,
        );
        (
            Self::hook_sample(state, tiler, tick_focus),
            changed,
            layout_change,
        )
    }

    fn pointer_focus(
        state: &State,
        focused: Option<crate::tiling::WindowId>,
        after_command: bool,
    ) -> Option<crate::tiling::pointer::Focus> {
        use crate::tiling::pointer::Focus;
        if let Some(id) = focused {
            return Some(Focus::Window(id));
        }
        if !after_command {
            return None;
        }
        let screens = state.screens();
        let current = state.desks.focus().0;
        screens
            .iter()
            .find(|screen| state.desks.active_on(&screen.id, screens) == Some(current))
            .map(|screen| Focus::Display(screen.id.clone()))
    }

    fn follow_pointer(
        state: &State,
        tiler: &mut Tiler,
        focused: Option<crate::tiling::WindowId>,
        after_command: bool,
    ) {
        if !state.tiling() {
            return;
        }
        let focus = Self::pointer_focus(state, focused, after_command);
        if after_command {
            tiler.nimble_focused(focus.clone());
        }
        let mode = state.tiling_config.pointer.follows_focus;
        tiler.follow_pointer(mode, focus, state.screens());
    }

    fn follow_pointer_after_command(&self) {
        let state = self.state.lock().unwrap();
        if !state.tiling() {
            return;
        }
        let mut tiler = self.tiler.lock().unwrap();
        tiler.key_pressed();
        let focused = if state.tiling_config.pointer.follows_focus
            == crate::tiling::pointer::FollowsFocus::Off
        {
            tiler.engine_focus()
        } else {
            tiler.focused()
        };
        Self::follow_pointer(&state, &mut tiler, focused, true);
        if Self::hovering_with(&state, &tiler) {
            tiler.refresh_hover(state.screens());
        }
    }

    /// Focus follows the pointer only while Nimble manages windows, keys
    /// aren't held by the front app, and the desktop leaves it to Nimble.
    fn hovering_with(state: &State, tiler: &Tiler) -> bool {
        state.tiling_config.pointer.focus_follows
            && state.keys_active(std::time::Instant::now())
            && tiler.hovers()
    }

    fn hovering(&self) -> bool {
        let state = self.state.lock().unwrap();
        Self::hovering_with(&state, &self.tiler.lock().unwrap())
    }

    /// One light pointer check between full ticks. `nimble` is whether one
    /// of Nimble's own windows has focus.
    fn hover_check(&self, nimble: bool) {
        let state = self.state.lock().unwrap();
        let mut tiler = self.tiler.lock().unwrap();
        if !Self::hovering_with(&state, &tiler) {
            return;
        }
        tiler.hover(
            &state.tiling_config.pointer,
            crate::tiling::pointer::Holds {
                surface: nimble,
                ..Default::default()
            },
            std::time::Instant::now(),
        );
    }

    /// Saves focus following the pointer in `[tiling.pointer]`; the
    /// configuration reloads from there.
    fn toggle_pointer_focus(
        &self,
        app: &tauri::AppHandle,
        choice: Option<bool>,
    ) -> Result<(), String> {
        if !self.tiler.lock().unwrap().hovers() {
            return Err(crate::tiling::pointer::DESKTOP_DECIDES.into());
        }
        let current = self
            .state
            .lock()
            .unwrap()
            .tiling_config
            .pointer
            .focus_follows;
        let on = choice.unwrap_or(!current);
        use tauri::Manager as _;
        let runtime = app
            .try_state::<crate::runtime::RuntimeState>()
            .ok_or("Nimble is starting.")?;
        runtime
            .store()
            .modify_namespace("tiling", |tiling| {
                *tiling = Some(crate::tiling::pointer::with_focus_follows(
                    tiling.take(),
                    on,
                ));
            })
            .map(|_| ())
            .map_err(|error| format!("Nimble couldn't save focus following the pointer. {error}"))
    }

    fn pointer_caused(&self) {
        self.tiler.lock().unwrap().pointer_caused();
    }

    fn next_check(&self) -> std::time::Duration {
        let watches = self.tiler.lock().unwrap().watches_button();
        if watches || self.hovering() {
            RELEASE_CHECK
        } else {
            TICK
        }
    }

    fn held_for_release(&self) -> bool {
        self.tiler.lock().unwrap().held_for_release()
    }

    fn window_action(
        &self,
        action: Action,
        config: &crate::tiling::TilingConfig,
    ) -> Result<(), String> {
        let fresh = self.read_tiling().and_then(Result::ok);
        let config = fresh.as_ref().unwrap_or(config);
        let mut state = self.state.lock().unwrap();
        if !state.tiling() {
            return Err(state.tiling_refusal());
        }
        if !state.support.layout {
            return Err("Layouts aren’t available on this system.".into());
        }
        state.tiling_config = config.clone();
        self.sync_gesture_cache(&state);
        let displays = state.screens().to_vec();
        let overlay = overlay_in_force(config, &state.desks.config.overlay).to_owned();
        let view = state.desks.view(&displays);
        let mut tiler = self.tiler.lock().unwrap();
        tiler.set_overlay(&overlay);
        tiler.set_dialog_rules(config);
        tiler.set_desks(view);
        let known = self.known_displays_at(&state);
        let config = effective_ref(config, &overlay, &displays, &known);
        let result = if action == Action::CycleLayout {
            if state.workspace_edit_pending {
                return Err(EDIT_PENDING.into());
            }
            tiler.cycle_workspace_mode(&displays, &config, state.desks.focus().0)
        } else if let Action::SetLayout(mode) = action {
            if state.workspace_edit_pending {
                return Err(EDIT_PENDING.into());
            }
            tiler.choose_workspace_mode(&displays, &config, state.desks.focus().0, mode)
        } else {
            tiler.action(action, &displays, &config)
        };
        if result.is_ok() {
            state.tiled = tiler.tiled();
            for (id, desk) in tiler.take_reassigned() {
                let left = state.desks.member(id).is_some_and(|member| member != desk);
                state.desks.assign(id, &desk);
                if left && tiler.engine_focus() == Some(id) {
                    state.desks.focus_window(id, &displays);
                }
            }
            if matches!(action, Action::Focus(_) | Action::Next | Action::Previous)
                && let Some(id) = tiler.engine_focus()
            {
                state.desks.focus_window(id, &displays);
            }
            let zone_placement_changed = tiler.take_zone_placement_changed();
            if zone_placement_changed
                || matches!(
                    action,
                    Action::Layout
                        | Action::CycleLayout
                        | Action::SetLayout(_)
                        | Action::Undo(_)
                        | Action::Redo(_)
                )
            {
                save_layout(&mut tiler, &state, &displays, " after a shortcut");
            }
            let change = tiler.take_layout_change();
            let layout = change
                .as_ref()
                .map(|change| change.layout)
                .filter(|_| matches!(action, Action::Layout | Action::CycleLayout));
            if let Some(layout) = layout {
                crate::statistics::count_layout(layout);
            }
            state.revision += 1;
            drop((tiler, state));
            self.finish(Finish {
                announce: change,
                wake: false,
            });
        }
        result
    }

    fn display_action(&self, toward: Toward, send: bool) -> Result<(), String> {
        let (desk, focused, target) = {
            let state = self.state.lock().unwrap();
            if !state.tiling() {
                return Err(state.tiling_refusal());
            }
            let screens = state.screens().to_vec();
            let mut tiler = self.tiler.lock().unwrap();
            let focused = tiler
                .focused()
                .and_then(|id| Some((id, tiler.desktop().live_frame(id).ok()?)));
            let view = state.desks.view(&screens);
            let stepped = tiler.key_display().map(str::to_owned);
            let here = stepped
                .or_else(|| {
                    focused
                        .and_then(|(_, frame)| crate::tiling::display_of(&screens, frame))
                        .map(|screen| screen.id.clone())
                })
                .or_else(|| view.displays.get(state.desks.focus().0).cloned())
                .or_else(|| Some(screens.first()?.id.clone()))
                .ok_or("No displays available.")?;
            let target = crate::tiling::display_toward(&screens, &here, toward)?;
            let elsewhere = focused.is_some_and(|(_, frame)| {
                crate::tiling::display_of(&screens, frame)
                    .is_some_and(|screen| screen.id != target.id)
            });
            match state.desks.active_on(&target.id, &screens) {
                Some(desk) if !send && elsewhere && desk == state.desks.focus().0 => {
                    return tiler.focus_on_display(target, &screens);
                }
                Some(desk) => (desk.to_owned(), focused.map(|(id, _)| id), target.clone()),
                None if send => {
                    let (id, _) = focused.ok_or("No eligible window has focus.")?;
                    let (target, held) = (target.clone(), tiler.holds(id));
                    let config = state.tiling_config.clone();
                    drop((state, tiler));
                    return self.carry_to_display(id, &target, held, &config);
                }
                None => return tiler.focus_on_display(target, &screens),
            }
        };
        let verb = if send {
            DeskVerb::SendAndFollow
        } else {
            DeskVerb::Switch
        };
        self.desk_command(verb, Some(&desk), false)?;
        {
            // A Workspace with no windows leaves focus where it was: keys act
            // on the display stepped onto until a window takes focus.
            let mut tiler = self.tiler.lock().unwrap();
            let landed = tiler
                .focused()
                .and_then(|id| tiler.desktop().live_frame(id).ok())
                .is_some_and(|frame| {
                    crate::tiling::display_of(std::slice::from_ref(&target), frame).is_some()
                });
            if send || landed {
                tiler.leave_key_display();
            } else {
                tiler.step_onto(&target);
            }
        }
        if send && focused.is_some_and(|id| self.carried.lock().unwrap().remove(&id)) {
            let floats = focused.is_some_and(|id| !self.tiler.lock().unwrap().holds(id));
            let config = self.state.lock().unwrap().tiling_config.clone();
            if floats {
                self.window_action(Action::Float, &config)?;
            }
        }
        Ok(())
    }

    fn carry_to_display(
        &self,
        id: crate::tiling::WindowId,
        target: &Screen,
        held: bool,
        config: &crate::tiling::TilingConfig,
    ) -> Result<(), String> {
        if held {
            self.window_action(Action::Float, config)?;
            self.carried.lock().unwrap().insert(id);
        }
        let state = self.state.lock().unwrap();
        let screens = state.screens().to_vec();
        let mut tiler = self.tiler.lock().unwrap();
        tiler.sample()?;
        let window = tiler
            .observed
            .iter()
            .find(|window| window.id == id)
            .cloned()
            .ok_or("No eligible window has focus.")?;
        let moves: Vec<_> = desks::move_to(&window, target, &screens)
            .into_iter()
            .collect();
        tiler.place(&moves, &screens)?;
        tiler.acknowledge_placement(id);
        drop((state, tiler));
        self.wake();
        Ok(())
    }

    fn snap(&self, snap: Snap) -> Result<(), String> {
        self.refresh_after_command();
        let state = self.state.lock().unwrap();
        if !state.observation.supported {
            return Err("Nimble can’t move windows on this desktop.".into());
        }
        if !state.observation.permission {
            return Err(
                "Nimble needs permission to move windows. Allow it in Settings → Permissions."
                    .into(),
            );
        }
        if state.recipes > 0 {
            return Err("Wait for the Bench to finish.".into());
        }
        let screens = state.screens().to_vec();
        if screens.is_empty() {
            return Err("No displays available.".into());
        }
        let mut tiler = self.tiler.lock().unwrap();
        if tiler.key_display().is_some() {
            return Err("Focus a window first.".into());
        }
        let windows = tiler.desktop().windows()?;
        let id = tiler
            .desktop()
            .focused()
            .map_err(|_| "Focus a window first.".to_owned())?;
        if !windows.iter().any(|window| window.id == id) {
            return Err("Focus a window first.".into());
        }
        if state.tiling() && tiler.holds(id) {
            return Err("Nimble tiles this window. Float it first, or turn off window management to use Snap keys.".into());
        }
        let from = tiler.desktop().live_frame(id)?;
        let mut originals = self.snapped.lock().unwrap();
        originals.retain(|id| windows.iter().any(|window| window.id == id));
        let screen = crate::tiling::screen_for(&screens, from);
        let area = |screen: &Screen| crate::bar::available_area(&screen.id, screen.work_area);
        let wanted = match snap {
            Snap::Restore => {
                let original = originals.original(id).ok_or("This window isn’t snapped.")?;
                if crate::tiling::display_of(&screens, original).is_some() {
                    original
                } else {
                    crate::tiling::fit_frame(original, screen, &screens)
                }
            }
            Snap::PreviousDisplay | Snap::NextDisplay => {
                let toward = if snap == Snap::NextDisplay {
                    Toward::Next
                } else {
                    Toward::Previous
                };
                let target = crate::tiling::display_toward(&screens, &screen.id, toward)?;
                crate::tiling::snap::carry(from, area(screen), area(target))
            }
            _ => snap
                .frame(from, area(screen))
                .expect("the display snaps are handled above"),
        };
        let to = if matches!(snap, Snap::Shrink | Snap::Grow) {
            originals.within_limits(id, from, wanted)
        } else {
            wanted
        };
        if to != from {
            tiler
                .desktop()
                .place(&[crate::tiling::Move { id, frame: to }])?;
            let settled = tiler.desktop().live_frame(id).unwrap_or(to);
            if snap != Snap::Restore {
                originals.snapped(id, from, wanted, settled);
            }
            let area = area(crate::tiling::screen_for(&screens, to));
            if let Some(frame) = snap.corrected(from, to, settled, area) {
                tiler
                    .desktop()
                    .place(&[crate::tiling::Move { id, frame }])?;
                let settled = tiler.desktop().live_frame(id).unwrap_or(frame);
                originals.moved(id, settled);
            }
        }
        if snap == Snap::Restore {
            originals.forget(id);
        }
        Ok(())
    }

    fn update(&self, change: impl FnOnce(&mut State) -> bool) {
        let mut state = self.state.lock().unwrap();
        let changed = change(&mut state);
        self.sync_gesture_cache(&state);
        if changed {
            state.revision += 1;
            self.notify_changed();
        }
    }
}

type ActionBenchDone = Box<dyn FnOnce() + Send>;

struct ActionBenchGuard {
    manager: std::sync::Weak<Manager>,
}

impl ActionBenchGuard {
    fn enter(manager: &std::sync::Weak<Manager>) -> Self {
        if let Some(manager) = manager.upgrade() {
            manager.state.lock().unwrap().actions.begin_action_bench();
        }
        Self {
            manager: manager.clone(),
        }
    }
}

impl Drop for ActionBenchGuard {
    fn drop(&mut self) {
        if let Some(manager) = self.manager.upgrade() {
            let mut state = manager.state.lock().unwrap();
            let (current, active) = (state.desks.focus().0.to_owned(), state.tiling());
            state.actions.end_action_bench(&current, active);
        }
    }
}

#[cfg(test)]
struct TestDesktop;

#[cfg(test)]
impl crate::tiling::Desktop for TestDesktop {
    fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
        Err("Tiling is unsupported in this session.".into())
    }

    fn apply(&mut self, _: &[crate::tiling::Move]) {}
}

fn overlay_in_force<'a>(config: &crate::tiling::TilingConfig, overlay: &'a str) -> &'a str {
    if config.excludes_macos(Some(overlay), overlay) {
        ""
    } else {
        overlay
    }
}

/// Hands the tiler's Workspace changes to the Workspaces. A Workspace a restart restored is kept
/// as it is, so a rule only sends windows that have no Workspace yet.
/// What **New rule from this window** fills **Add rule** with.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RuleSource {
    pub app_name: String,
    pub title: String,
    pub kind: crate::tiling::WindowKind,
    pub placed_by: Vec<String>,
}

fn adopt_reassigned(tiler: &mut Tiler, desks: &mut desks::Desks, screens: &[Screen]) {
    let restored = tiler.take_restored();
    for (id, desk) in tiler.take_reassigned() {
        if restored.contains(&id) {
            desks.assign(id, &desk);
            continue;
        }
        let left = desks.member(id).is_some_and(|member| member != desk);
        desks.adopt(id, &desk, &tiler.observed);
        if left && tiler.engine_focus() == Some(id) {
            desks.focus_window(id, screens);
        }
    }
}

fn save_layout(tiler: &mut Tiler, state: &State, screens: &[crate::tiling::Screen], after: &str) {
    if let Err(error) =
        tiler.save_restart(screens, state.desks.view(screens), state.desks.focus().0)
    {
        eprintln!("Could not save the Workspace layout{after}: {error}");
    }
}

fn effective(
    config: &crate::tiling::TilingConfig,
    overlay: &str,
    screens: &[crate::tiling::Screen],
    known: &[crate::runtime::known_displays::KnownDisplay],
) -> crate::tiling::TilingConfig {
    let mut names: Vec<&str> = screens.iter().map(|s| s.name.as_str()).collect();
    for display in known {
        if !screens.iter().any(|screen| display.has_id(&screen.id)) {
            names.push(display.name.as_str());
        }
    }
    let mut config = config
        .clone()
        .with_former_names(screens)
        .with_other_ids(screens, known)
        .with_display_names(&names);
    if !overlay.is_empty() && !config.excludes_macos(Some(overlay), overlay) {
        config.float.push(crate::tiling::rules::AppRule {
            platform: Some(crate::runtime::action::Platform::Macos),
            app_name: Some(overlay.to_owned()),
            bundle_id: Some(overlay.to_owned()),
            ..Default::default()
        });
    }
    config
}

fn effective_ref<'a>(
    config: &'a crate::tiling::TilingConfig,
    overlay: &str,
    screens: &[crate::tiling::Screen],
    known: &[crate::runtime::known_displays::KnownDisplay],
) -> std::borrow::Cow<'a, crate::tiling::TilingConfig> {
    use std::borrow::Cow;
    if config.displays.is_empty()
        && (overlay.is_empty() || config.excludes_macos(Some(overlay), overlay))
    {
        Cow::Borrowed(config)
    } else {
        Cow::Owned(effective(config, overlay, screens, known))
    }
}

fn display_name(wanted: &str, known: &[crate::runtime::known_displays::KnownDisplay]) -> String {
    if wanted == "built-in" {
        return "the built-in display".into();
    }
    known
        .iter()
        .find(|display| display.has_id(wanted))
        .map_or_else(|| wanted.to_owned(), |display| display.name.clone())
}

fn read_workspaces(
    runtime: &crate::runtime::RuntimeState,
    store: &crate::runtime::config::ConfigStore,
    displays: impl FnOnce() -> crate::runtime::known_displays::SavedDisplays,
) -> Result<desks::Config, String> {
    let value = store.peek_namespace("desks").map_err(|e| e.to_string())?;
    let value = runtime.desks(store, value);
    Ok(desks::Config::parse(value.as_ref())?.with_saved(&displays()))
}

static MANAGER: std::sync::OnceLock<std::sync::Arc<Manager>> = std::sync::OnceLock::new();

pub(crate) fn wake() {
    if let Some(manager) = MANAGER.get() {
        manager.wake();
    }
}

/// Notes a click with the primary button. A pointer listener calls this for
/// every click, so it reads the position only when it is wanted.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn clicked(at: impl FnOnce() -> Option<(i32, i32)>) {
    if let Some(manager) = MANAGER.get() {
        manager.clicked(at);
    }
}

pub(crate) fn land_windows() {
    if let Some(manager) = MANAGER.get() {
        let _ = manager.tiler.lock().unwrap().desktop().settle();
    }
}

pub(crate) fn rejoin(number: u64, release: impl FnOnce()) {
    match MANAGER.get() {
        Some(manager) => manager.rejoin(number, release),
        None => release(),
    }
}

static EARLY_RECIPES: Mutex<usize> = Mutex::new(0);

#[derive(Clone, Copy)]
enum TilingRead {
    Peek,
    LastGood,
}

fn tiling_settings(
    app: &tauri::AppHandle,
    read: TilingRead,
) -> Result<crate::tiling::TilingConfig, String> {
    use tauri::Manager as _;
    let store = app.state::<crate::runtime::RuntimeState>().store();
    let tiling = match read {
        TilingRead::Peek => store.peek_namespace("tiling"),
        TilingRead::LastGood => store.read_namespace("tiling"),
    }
    .map_err(|error| error.to_string())?;
    crate::tiling::TilingConfig::from_namespace(tiling.as_ref())
}

pub(crate) fn start(app: tauri::AppHandle, login_launch: bool) {
    #[cfg(target_os = "macos")]
    recover_before_system_quits(&app);
    std::thread::spawn(install::set_up_at_startup);
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")]
        crate::tiling::x11_desktop::wait_for_window_manager();
        let support = crate::tiling::system_support();
        let config_app = app.clone();
        let settings_app = app.clone();
        let settings = move || tiling_settings(&settings_app, TilingRead::Peek);
        let read_desks = move || {
            use tauri::Manager as _;
            let runtime = config_app.state::<crate::runtime::RuntimeState>();
            read_workspaces(&runtime, &runtime.store(), || runtime.workspace_displays())
        };
        let tick_app = app.clone();
        let tick_config = move |with_workspaces: bool| {
            use tauri::Manager as _;
            let runtime = tick_app.state::<crate::runtime::RuntimeState>();
            let store = runtime.store();
            let settings = crate::runtime::known_displays::DisplaySettings::read(&store);
            let desks = with_workspaces
                .then(|| read_workspaces(&runtime, &store, || settings.workspace_displays));
            TickConfig {
                known: settings.known,
                desks,
            }
        };
        let read_tiling_app = app.clone();
        let read_tiling = move || tiling_settings(&read_tiling_app, TilingRead::Peek);
        let last_good_app = app.clone();
        let last_good_tiling = move || tiling_settings(&last_good_app, TilingRead::LastGood);
        let observe_app = app.clone();
        let observe = move || {
            use tauri::Manager as _;
            let observation =
                crate::workspace::manager_observation(&observe_app, support.management);
            observe_app
                .state::<crate::runtime::RuntimeState>()
                .note_displays(&observation.displays);
            observation
        };
        let bench_app = app.clone();
        let run_bench = move |command: &str, target: Option<&str>| {
            crate::workspace::run_cli(&bench_app, command, target)
        };
        let known_app = app.clone();
        let known_displays = move || {
            use tauri::Manager as _;
            known_app
                .state::<crate::runtime::RuntimeState>()
                .known_displays()
        };
        let mut manager =
            Manager::with_config(observe, read_desks, crate::tiling::system_desktop(&app))
                .with_tiling(read_tiling)
                .with_last_good_tiling(last_good_tiling)
                .with_bench(run_bench)
                .with_known_displays(known_displays)
                .with_tick_config(tick_config)
                .with_conflict_check(crate::workspace::window_manager_conflict);
        {
            use tauri::Manager as _;
            let folder = app.state::<crate::runtime::RuntimeState>().logs_folder();
            manager.command_log = Some(command_log::Log::new(
                folder,
                crate::app_version(app.package_info()),
            ));
        }
        manager.state.lock().unwrap().support = support;
        manager.edit_workspace = Some(display_moves::editor(app.clone()));
        #[cfg(not(target_os = "macos"))]
        {
            use tauri::Manager as _;
            let folder = app
                .state::<crate::runtime::RuntimeState>()
                .data_folder()
                .to_path_buf();
            manager.remember_choice = Some(Box::new(move |enabled| {
                if let Err(error) = last_choice::save(&folder, enabled) {
                    eprintln!("Could not save whether window management is on: {error}");
                }
            }));
        }
        #[cfg(target_os = "macos")]
        {
            use tauri::Manager as _;
            let folder = app
                .state::<crate::runtime::RuntimeState>()
                .data_folder()
                .to_path_buf();
            manager.remember_choice = Some(Box::new(move |enabled| {
                if enabled && let Err(error) = last_choice::release(&folder) {
                    eprintln!("Could not save that window management is on: {error}");
                }
            }));
        }
        if support.management {
            use tauri::Manager as _;
            let runtime = app.state::<crate::runtime::RuntimeState>();
            manager.tiler.lock().unwrap().restart = crate::tiling::restart::Restart::open(
                runtime.workspace_data().join("tiling-layout.json"),
            );
            let path = runtime.workspace_data().join("desk-recovery.json");
            let mut state = manager.state.lock().unwrap();
            state.workspace_edit_pending = runtime.store().has_workspace_edit();
            state.tiling_unread = true;
            state.isolation = Isolation::open(Ok(path));
            state
                .desks
                .open_reopen_memory(runtime.workspace_data().join("reopen-memory.json"));
        }
        {
            use tauri::Manager as _;
            let mut state = manager.state.lock().unwrap();
            if state.desk_error.is_some() {
                let runtime = app.state::<crate::runtime::RuntimeState>();
                let store = runtime.store();
                if let Ok(value) = store.read_namespace("desks")
                    && let Ok(config) = desks::Config::parse(runtime.desks(&store, value).as_ref())
                {
                    let displays = runtime.workspace_displays();
                    desk_config::remember_live_ids(&config.named);
                    state.desks.config = config.with_saved(&displays);
                }
            }
        }
        let manager = {
            let early_recipes = EARLY_RECIPES.lock().unwrap();
            manager.state.lock().unwrap().recipes = *early_recipes;
            MANAGER.get_or_init(|| std::sync::Arc::new(manager)).clone()
        };
        let quit_app = app.clone();
        let _ = manager
            .quit
            .set(Box::new(move || crate::background::quit(&quit_app)));
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        {
            let bar_app = app.clone();
            let _ = manager.bar_rows.send.set(Box::new(move |workspaces| {
                crate::bar::publish(&bar_app, workspaces);
            }));
        }
        let action_bench_app = app.clone();
        manager.init_action_runner(move |name: &str, done| {
            crate::workspace::switch_from_workspace_action(&action_bench_app, name, done)
        });
        let (tx, rx) = std::sync::mpsc::channel();
        if manager.events.set(tx.clone()).is_err() {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let watched = manager.clone();
            let follower = manager.clone();
            let wanted = move || {
                watched
                    .subscribers
                    .load(std::sync::atomic::Ordering::Relaxed)
                    > 0
                    || watched
                        .state
                        .try_lock()
                        .map_or(true, |state| state.requested)
            };
            focus::watch(tx.clone(), wanted, move || follower.follow_choice());
        }
        crate::dropzone::install(app.clone());
        #[cfg(target_os = "macos")]
        {
            crate::tiling::start_pointer();
            let watched = manager.clone();
            crate::tiling::watch::start(move || {
                watched
                    .state
                    .try_lock()
                    .map_or(true, |state| state.tiling())
            });
        }
        #[cfg(windows)]
        if support.management {
            crate::tiling::win32_watch::start();
            crate::tiling::start_pointer();
        }
        #[cfg(target_os = "linux")]
        if support.management && crate::tiling::x11_desktop::x11_session() {
            crate::tiling::x11_watch::start();
            crate::tiling::start_pointer();
        }
        #[cfg(target_os = "macos")]
        let login_item = crate::background::prepare_login_item(&app);
        #[cfg(target_os = "macos")]
        if let Err(error) = &login_item {
            eprintln!("Nimble could not prepare its login item: {error}");
        }
        let initialise = || {
            #[cfg(target_os = "macos")]
            {
                use tauri::Manager as _;
                let runtime = app.state::<crate::runtime::RuntimeState>();
                let folder = runtime.data_folder();
                if !last_choice::held(folder) {
                    manager.manage_at_launch(
                        login_launch,
                        login_item,
                        crate::background::resume_window_management_at_login(folder),
                    );
                }
            }
            #[cfg(not(target_os = "macos"))]
            if support.management {
                use tauri::Manager as _;
                let runtime = app.state::<crate::runtime::RuntimeState>();
                let folder = runtime.data_folder();
                manager.resume_at_launch(
                    last_choice::read(folder),
                    login_launch,
                    crate::background::resume_window_management_at_login(folder),
                );
            }
        };
        if !endpoint::host(manager.clone(), initialise) {
            return;
        }
        run_loop(&app, &manager, settings, tx, rx);
    });
}

struct KeyLoop<'a, R> {
    registrar: &'a R,
    tx: &'a std::sync::mpsc::Sender<Event>,
    keys: shortcuts::Shortcuts,
    service_error: Option<String>,
    service_checked: Option<(BTreeMap<String, String>, Option<String>)>,
}

impl<R: shortcuts::Registrar> KeyLoop<'_, R> {
    fn service_mistake(&mut self, config: &crate::tiling::TilingConfig) -> Option<String> {
        if self.registrar.portal() {
            return None;
        }
        let keys = &config.shortcuts.service;
        if let Some((checked, mistake)) = &self.service_checked
            && checked == keys
        {
            return mistake.clone();
        }
        let mistake = shortcuts::service_mistake(&config.shortcuts);
        self.service_checked = Some((keys.clone(), mistake.clone()));
        mistake
    }

    fn sync(
        &mut self,
        manager: &Manager,
        config: &crate::tiling::TilingConfig,
        scope: shortcuts::Scope,
    ) -> Result<(), String> {
        let active = scope == shortcuts::Scope::All;
        let service = active && self.keys.in_service();
        let mistake = active.then(|| self.service_mistake(config)).flatten();
        manager.update(|state| {
            if state.service_key_error == mistake {
                return false;
            }
            if state.key_action_error.is_some() && state.key_action_error == state.service_key_error
            {
                state.key_action_error = None;
            }
            state.service_key_error.clone_from(&mistake);
            true
        });
        if service && let Some(mistake) = mistake {
            return Err(mistake);
        }
        let result = self.keys.sync(
            self.registrar,
            self.tx,
            &config.shortcuts,
            scope,
            std::time::Instant::now(),
        );
        let error = match &result {
            Ok(refused) => refused.clone(),
            Err(error) => Some(error.clone()),
        };
        if service {
            self.service_error = error.clone();
        }
        let error = match (&self.service_error, error) {
            (Some(service), Some(error)) if active && service != &error => {
                Some(format!("{error} {service}"))
            }
            (Some(service), None) if active => Some(service.clone()),
            (_, error) => error,
        };
        use command_log::Code;
        let registration = match (error.is_some(), self.keys.has_registered()) {
            (true, false) => Code::Failed,
            (true, true) => Code::Partial,
            (false, true) => Code::Registered,
            (false, false) => Code::Idle,
        };
        manager.update(|state| {
            if state.shortcut_error == error {
                return false;
            }
            state.shortcut_error = error;
            true
        });
        manager.key_registration(registration);
        result.map(|_| ())
    }

    fn window_binding(
        &mut self,
        manager: &Manager,
        action: Action,
        config: &mut crate::tiling::TilingConfig,
        settings: impl FnOnce() -> Result<crate::tiling::TilingConfig, String>,
    ) -> Result<(), String> {
        if !matches!(action, Action::Reload | Action::Service) {
            return manager.window_action(action, config);
        }
        let automation = {
            let state = manager.state.lock().unwrap();
            if !state.tiling() {
                return Err(state.tiling_refusal());
            }
            state.support.automation
        };
        match action {
            Action::Reload if !automation => {
                *config = settings()?;
                Ok(())
            }
            Action::Service if !automation => {
                Err("Workspace keys aren’t available on this system.".into())
            }
            Action::Service if self.registrar.portal() => {
                Err("Service mode isn’t available on Wayland.".into())
            }
            Action::Reload => {
                let next = settings()?;
                self.keys.cancel();
                let result = self.sync(manager, &next, shortcuts::Scope::All);
                if result.is_ok() {
                    *config = next;
                } else {
                    config.shortcuts = next.shortcuts;
                }
                result.and_then(|()| self.service_mistake(config).map_or(Ok(()), Err))
            }
            Action::Service => {
                self.keys.service();
                let result = self.sync(manager, config, shortcuts::Scope::All);
                if result.is_err() {
                    self.keys.cancel();
                }
                result
            }
            _ => unreachable!(),
        }
    }
}

impl Manager {
    fn key_desk_action(&self, desk: &crate::tiling::actions::DeskCommand) -> Result<(), String> {
        {
            let state = self.state.lock().unwrap();
            if !state.tiling() {
                return Err(state.tiling_refusal());
            }
        }
        self.desk_command_toggled(
            desk.command,
            desk.desk.as_deref(),
            desk.no_wrap,
            desk.toggle,
        )
    }

    fn log_command(
        &self,
        source: command_log::Source,
        verb: command_log::Verb,
        result: command_log::Code,
    ) {
        if let Some(log) = &self.command_log {
            log.record(source, verb, result);
        }
    }

    fn log_outcome(
        &self,
        source: command_log::Source,
        verb: command_log::Verb,
        result: &Result<(), String>,
    ) {
        let code = if result.is_ok() {
            command_log::Code::Ok
        } else {
            command_log::Code::Refused
        };
        self.log_command(source, verb, code);
    }

    fn key_registration(&self, code: command_log::Code) {
        let previous = {
            let mut state = self.state.lock().unwrap();
            std::mem::replace(&mut state.key_registration, code)
        };
        if previous != code {
            self.log_command(
                command_log::Source::Manager,
                command_log::Verb::KeyRegistration,
                code,
            );
        }
    }

    fn complete_desk_key(&self, desk: &crate::tiling::actions::DeskCommand) {
        let result = self.key_desk_action(desk);
        if result.is_ok() {
            count_desk(desk.command);
        }
        if let Some(verb) = command_log::Verb::from_cli(desk.command.code()) {
            self.log_outcome(command_log::Source::Keyboard, verb, &result);
        }
        self.complete_command(result, None);
    }

    fn complete_window_command(
        &self,
        action: Action,
        result: Result<(), String>,
        response: Option<std::sync::mpsc::Sender<Result<(), String>>>,
        repeated: bool,
    ) {
        if result.is_ok() && !repeated {
            count_action(action);
        }
        if response.is_none() {
            self.log_outcome(command_log::Source::Keyboard, action.into(), &result);
        }
        self.complete_command(result, response);
    }

    fn complete_command(
        &self,
        result: Result<(), String>,
        response: Option<std::sync::mpsc::Sender<Result<(), String>>>,
    ) {
        self.follow_pointer_after_command();
        if let Some(response) = response {
            let _ = response.send(result);
            return;
        }
        self.report_key_error(result.err());
    }

    fn report_key_error(&self, error: Option<String>) {
        self.update(|state| {
            let error = error.map(|error| endpoint::explain(&error, &state.snapshot()));
            if state.key_action_error == error {
                return false;
            }
            state.key_action_error = error;
            true
        });
    }
}

fn count_action(action: Action) {
    use crate::statistics::{Feature, count, count_layout};
    match action {
        Action::Snap(_) => count(Feature::Snap),
        Action::SetLayout(mode) => count_layout(mode),
        Action::Focus(_)
        | Action::Move(_)
        | Action::Join(_)
        | Action::Next
        | Action::Previous
        | Action::FocusDisplay(_)
        | Action::SendToDisplay(_) => count(Feature::WindowFocusMove),
        _ => {}
    }
}

fn count_desk(verb: crate::tiling::actions::DeskVerb) {
    use crate::statistics::{Feature, count};
    use crate::tiling::actions::DeskVerb;
    match verb {
        DeskVerb::Switch | DeskVerb::Next | DeskVerb::Previous | DeskVerb::Back => {
            count(Feature::WorkspaceSwitch);
        }
        DeskVerb::Send
        | DeskVerb::SendAndFollow
        | DeskVerb::SendNext
        | DeskVerb::SendPrevious
        | DeskVerb::MoveAllThenSwitch => count(Feature::WindowFocusMove),
        DeskVerb::MoveToDisplay | DeskVerb::SwapDisplays => {}
    }
}

const MAX_INPUTS_BEFORE_DUE_TICK: usize = 8;

const TICK: std::time::Duration = std::time::Duration::from_secs(1);
const RELEASE_CHECK: std::time::Duration = std::time::Duration::from_millis(40);
/// How often the pointer is read while focus follows it.
const HOVER_CHECK: std::time::Duration = std::time::Duration::from_millis(25);
const MAX_TICK_DEFER: std::time::Duration = std::time::Duration::from_millis(150);

enum LoopStep {
    Input(Event),
    Repeat,
    Tick,
    Wait(std::time::Instant),
}

struct LoopQueue {
    inputs: std::collections::VecDeque<Event>,
    wake_pending: bool,
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    bar_dirty: bool,
    inputs_since_due_tick: usize,
    tick_due_since: Option<std::time::Instant>,
    tick_at: std::time::Instant,
    /// A tick that must run before further input, such as after Reload.
    tick_first: bool,
}

impl LoopQueue {
    fn new(now: std::time::Instant) -> Self {
        Self {
            inputs: std::collections::VecDeque::new(),
            wake_pending: true,
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            bar_dirty: true,
            inputs_since_due_tick: 0,
            tick_due_since: None,
            tick_at: now,
            tick_first: false,
        }
    }

    fn push(&mut self, event: Event, now: std::time::Instant) {
        match event {
            Event::Wake => {
                self.wake_pending = true;
                self.tick_at = self.tick_at.min(now);
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            Event::BarChanged => {
                self.bar_dirty = true;
            }
            event @ (Event::Key(_, _) | Event::Command(_, _) | Event::Gesture(..)) => {
                self.inputs.push_back(event);
            }
        }
    }

    fn drain_ready(
        &mut self,
        rx: &std::sync::mpsc::Receiver<Event>,
        now: std::time::Instant,
    ) -> bool {
        loop {
            match rx.try_recv() {
                Ok(event) => self.push(event, now),
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return false,
            }
        }
    }

    fn next_step(
        &mut self,
        now: std::time::Instant,
        repeat_at: Option<std::time::Instant>,
        action_settle_at: Option<std::time::Instant>,
    ) -> LoopStep {
        let tick_due = self.wake_pending || now >= self.tick_at;
        if tick_due {
            let due_since = *self.tick_due_since.get_or_insert(now);
            let starved = self.tick_first
                || self.inputs_since_due_tick >= MAX_INPUTS_BEFORE_DUE_TICK
                || now.saturating_duration_since(due_since) >= MAX_TICK_DEFER;
            if !starved {
                if let Some(event) = self.inputs.pop_front() {
                    self.inputs_since_due_tick += 1;
                    return LoopStep::Input(event);
                }
                if repeat_at.is_some_and(|at| now >= at) {
                    self.inputs_since_due_tick += 1;
                    return LoopStep::Repeat;
                }
            }
            self.wake_pending = false;
            self.tick_first = false;
            self.tick_due_since = None;
            self.inputs_since_due_tick = 0;
            return LoopStep::Tick;
        }
        self.tick_due_since = None;
        self.inputs_since_due_tick = 0;
        if let Some(event) = self.inputs.pop_front() {
            return LoopStep::Input(event);
        }
        if repeat_at.is_some_and(|at| now >= at) {
            return LoopStep::Repeat;
        }
        let until = [Some(self.tick_at), repeat_at, action_settle_at]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(self.tick_at);
        LoopStep::Wait(until)
    }

    fn finish_tick(&mut self, next_tick: std::time::Instant) {
        self.tick_at = next_tick;
        self.tick_due_since = None;
        self.inputs_since_due_tick = 0;
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        {
            self.bar_dirty = true;
        }
    }

    /// Runs a tick before any further input, so input after Reload sees
    /// the reloaded config applied, as it did before input went first.
    fn request_tick(&mut self, now: std::time::Instant) {
        self.wake_pending = true;
        self.tick_first = true;
        self.tick_at = now;
    }

    fn mark_bar_dirty(&mut self) {
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        {
            self.bar_dirty = true;
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Default)]
struct BarPublication {
    overview: Option<(Vec<(String, u64)>, crate::bar::overview::Overview)>,
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
impl BarPublication {
    fn publish(&mut self, app: &tauri::AppHandle, manager: &Manager) {
        let visible = crate::bar::has_visible_panels();
        if visible {
            manager.show_in_bar();
        } else {
            manager.bar_rows.forget();
        }
        let id = crate::bar::panels::PanelId::Overview;
        #[cfg(target_os = "macos")]
        let visible = visible && crate::bar::panels::is_open(app, id);
        let sessions = if visible {
            crate::bar::open_sessions(app, id)
        } else {
            Vec::new()
        };
        if sessions.is_empty() {
            self.overview = None;
        } else {
            let next = (sessions, manager.bar_overview());
            if self.overview.as_ref() != Some(&next) {
                crate::bar::publish_overview(app, next.0.clone(), next.1.clone());
                self.overview = Some(next);
            }
        }
    }
}

fn run_loop(
    app: &tauri::AppHandle,
    manager: &Manager,
    settings: impl Fn() -> Result<crate::tiling::TilingConfig, String>,
    tx: std::sync::mpsc::Sender<Event>,
    rx: std::sync::mpsc::Receiver<Event>,
) {
    use crate::tiling::TilingConfig;
    use std::time::Instant;
    let mut config = TilingConfig::default();
    let mut key_loop = KeyLoop {
        registrar: app,
        tx: &tx,
        keys: shortcuts::Shortcuts::system(),
        service_error: None,
        service_checked: None,
    };
    let mut hooks = hooks::Hooks::default();
    let mut queue = LoopQueue::new(Instant::now());
    let mut full_tick_at = Instant::now();
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    let mut bar = BarPublication::default();
    #[cfg(target_os = "macos")]
    let mut awake_chord = None;
    let mut connected = true;
    loop {
        let now = Instant::now();
        if connected && !queue.drain_ready(&rx, now) {
            connected = false;
        }
        manager.poll_actions(now);
        let scope = manager.state.lock().unwrap().key_scope(now);
        if key_loop.sync(manager, &config, scope).is_err() {
            key_loop.keys.cancel();
            let _ = key_loop.keys.sync(
                app,
                &tx,
                &config.shortcuts,
                shortcuts::Scope::Off,
                Instant::now(),
            );
        }
        #[cfg(target_os = "macos")]
        {
            let next = key_loop.keys.direct_chord(Action::ToggleDisplayAwake);
            if awake_chord != next {
                awake_chord = next;
                crate::bar::device::set_awake_stop_chord(app, next.map(|key| key.to_string()));
            }
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        if queue.bar_dirty {
            queue.bar_dirty = false;
            bar.publish(app, manager);
        }
        use shortcuts::Binding;
        let woken = queue.wake_pending;
        let step = queue.next_step(
            Instant::now(),
            key_loop.keys.repeat_at(),
            manager.action_settle_at(),
        );
        let repeated = matches!(step, LoopStep::Repeat);
        let (binding, response) = match step {
            LoopStep::Tick
                if !woken && Instant::now() < full_tick_at && manager.held_for_release() =>
            {
                queue.tick_at = Instant::now() + RELEASE_CHECK;
                continue;
            }
            LoopStep::Tick if !woken && Instant::now() < full_tick_at && manager.hovering() => {
                manager.hover_check(crate::main_window::focused_cached(app));
                queue.tick_at = Instant::now() + HOVER_CHECK;
                continue;
            }
            LoopStep::Tick => {
                full_tick_at = Instant::now() + TICK;
                let refresh = manager
                    .subscribers
                    .load(std::sync::atomic::Ordering::Relaxed)
                    > 0
                    || {
                        let state = manager.state.lock().unwrap();
                        state.requested || state.isolation.has_entries()
                    };
                let sample = manager.tick(refresh, &mut config, &settings);
                let automation = manager.state.lock().unwrap().support.automation;
                if automation && manager.state.lock().unwrap().ownership() != Ownership::Manager {
                    if refresh {
                        config.shortcuts = manager
                            .state
                            .lock()
                            .unwrap()
                            .tiling_config
                            .shortcuts
                            .clone();
                    } else if let Ok(next) = settings() {
                        config.shortcuts = next.shortcuts;
                    }
                }
                if automation {
                    hooks.sample(sample, &config.hooks);
                }
                manager.show_restored_window();
                #[cfg(target_os = "macos")]
                {
                    let areas = manager.main_window_areas(&config);
                    crate::bar::publish_window_edges(
                        app,
                        areas
                            .iter()
                            .map(|area| {
                                (
                                    area.id.clone(),
                                    (area.tiling.x, area.tiling.x + area.tiling.width),
                                )
                            })
                            .collect(),
                    );
                    if crate::main_window::publish(areas) || crate::main_window::awaits_placement()
                    {
                        crate::main_window::place(app);
                    }
                }
                queue.finish_tick(Instant::now() + manager.next_check());
                continue;
            }
            LoopStep::Input(Event::Command(action, response)) => {
                (Some(Binding::Window(action)), Some(response))
            }
            LoopStep::Input(Event::Key(id, pressed)) => {
                (key_loop.keys.key(id, pressed, Instant::now()), None)
            }
            LoopStep::Input(Event::Gesture(binding, way))
                if !gesture_runs(&binding, way, |panel| crate::bar::panel_open(app, panel)) =>
            {
                continue;
            }
            LoopStep::Input(Event::Gesture(binding, _)) => (Some(binding), None),
            LoopStep::Input(_) => continue,
            LoopStep::Repeat => (
                key_loop.keys.repeat(Instant::now()).map(Binding::Window),
                None,
            ),
            LoopStep::Wait(until) => {
                if !connected {
                    return;
                }
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(event) => queue.push(event, Instant::now()),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                }
                continue;
            }
        };
        queue.mark_bar_dirty();
        let action = match binding {
            Some(Binding::Window(action) | Binding::Stay(action)) => action,
            Some(Binding::Pause) => {
                crate::bar::release_keyboard();
                manager.pause(true);
                manager.complete_command(Ok(()), None);
                continue;
            }
            Some(Binding::Desk(desk)) => {
                crate::bar::release_keyboard();
                manager.complete_desk_key(&desk);
                continue;
            }
            Some(Binding::Run(script)) => {
                if manager.state.lock().unwrap().tiling() {
                    manager.complete_command(Ok(()), None);
                    hooks::run_detached(script, |reason| {
                        if let Some(manager) = MANAGER.get() {
                            manager.report_key_error(Some(reason));
                        }
                    });
                }
                continue;
            }
            Some(Binding::WorkspaceLayer { key, shortcut }) => {
                crate::bar::release_keyboard();
                crate::leader::open_workspace_shortcut(app, key, shortcut);
                continue;
            }
            Some(Binding::Escape) | None => continue,
        };
        let result = match action {
            Action::ToggleDisplayAwake => crate::bar::device::toggle_display_awake(app),
            Action::ToggleNimble => crate::main_window::toggle(app),
            Action::ShowKeys => crate::main_window::show_keys(app),
            Action::TogglePointerFocus(choice) => manager.toggle_pointer_focus(app, choice),
            Action::RuleFromWindow => match manager.rule_source() {
                Some(source) => crate::main_window::rule_from_window(app, &source),
                None => Err("No window has focus to make a rule from.".into()),
            },
            Action::Snap(snap) => {
                crate::bar::release_keyboard();
                manager.snap(snap)
            }
            Action::FocusDisplay(toward) | Action::SendToDisplay(toward) => {
                crate::bar::release_keyboard();
                manager.display_action(toward, matches!(action, Action::SendToDisplay(_)))
            }
            Action::Fullscreen
                if crate::main_window::focused(app)
                    && !(crate::main_window::managed()
                        && manager.state.lock().unwrap().tiling()) =>
            {
                crate::main_window::toggle_fill(app)
            }
            Action::BarFocus | Action::ChooseLayout | Action::BarPanel(_) => {
                let refusal = {
                    let state = manager.state.lock().unwrap();
                    (!state.tiling()).then(|| state.tiling_refusal())
                };
                if let Some(refusal) = refusal {
                    Err(refusal)
                } else {
                    let start = match action {
                        Action::ChooseLayout => Some("layout"),
                        Action::BarPanel(panel) => Some(panel),
                        _ => None,
                    };
                    crate::bar::focus(app, manager.key_display(), start)
                }
            }
            _ => {
                crate::bar::release_keyboard();
                key_loop.window_binding(manager, action, &mut config, &settings)
            }
        };
        if action == Action::Reload && result.is_ok() {
            queue.request_tick(Instant::now());
        }
        manager.complete_window_command(action, result, response, repeated);
    }
}

pub(crate) struct Recipe;
impl Drop for Recipe {
    fn drop(&mut self) {
        recipe(false);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) fn bar_changed() {
    if let Some(tx) = MANAGER.get().and_then(|manager| manager.events.get()) {
        let _ = tx.send(Event::BarChanged);
    }
}

pub(crate) fn bench_started(name: &str, run: u32) {
    if let Some(manager) = MANAGER.get() {
        let screens = manager.state.lock().unwrap().screens().to_vec();
        manager
            .tiler
            .lock()
            .unwrap()
            .begin_bench(name, run, &screens);
    }
}

pub(crate) fn bench_finished(run: u32) {
    if let Some(mut tiler) = MANAGER.get().and_then(|manager| manager.tiler.lock().ok()) {
        tiler.end_bench(run);
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn window_settled() {
    if let Some(manager) = MANAGER.get() {
        manager.wake();
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn knows_window(element: &crate::tiling::WindowHandle) -> bool {
    MANAGER
        .get()
        .and_then(|manager| manager.tiler.try_lock().ok())
        .is_some_and(|tiler| {
            tiler
                .window_handles()
                .iter()
                .any(|(_, known)| known == element)
        })
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) fn set_bar_workspace_layout(
    workspace: &str,
    mode: Option<crate::tiling::tree::Mode>,
) -> Result<(), String> {
    MANAGER
        .get()
        .ok_or("Window management is unavailable.")?
        .set_bar_workspace_layout(workspace, mode)
}

impl Manager {
    /// The status with each Workspace's undo and redo steps.
    fn with_steps(&self, mut status: Value) -> Value {
        add_steps(&self.tiler.lock().unwrap(), &mut status);
        status
    }
}

/// Adds each Workspace's undo and redo steps, by name and the next one
/// first, to the status rows and their legacy `desks` copy.
fn add_steps(tiler: &crate::tiling::Tiler, status: &mut Value) {
    let Some(status) = status.as_object_mut() else {
        return;
    };
    let rows = status
        .iter_mut()
        .filter(|(field, _)| *field == "workspaces" || *field == "desks")
        .filter_map(|(_, rows)| rows.as_array_mut())
        .flatten();
    for row in rows {
        let Some(name) = row["name"].as_str() else {
            continue;
        };
        let steps = tiler.step_names(name);
        row["undoSteps"] = json!(steps.undo_steps);
        row["redoSteps"] = json!(steps.redo_steps);
    }
}

struct HiddenWindow {
    id: crate::tiling::WindowId,
    home: String,
    display: String,
    shown: String,
    floating: bool,
}

pub(crate) struct Busy;

pub(crate) fn drag_preview(
    modifiers: crate::tiling::zones::Modifiers,
) -> Result<Option<crate::dropzone::DropPreview>, Busy> {
    let Some(manager) = MANAGER.get() else {
        return Ok(None);
    };
    let state = manager.state.try_lock().map_err(|_| Busy)?;
    if !state.tiling() {
        return Ok(None);
    }
    let screens = state.screens().to_vec();
    let tiler = manager.tiler.try_lock().map_err(|_| Busy)?;
    Ok(tiler.drag_preview(&screens, modifiers))
}

pub(crate) fn zone_key_held(modifiers: crate::tiling::zones::Modifiers) -> Option<bool> {
    Some(
        MANAGER
            .get()?
            .tiler
            .try_lock()
            .ok()?
            .zone_key_held(modifiers),
    )
}

/// Whether Nimble is arranging windows, so a drag could move one between
/// tiles, or `None` when the manager is too busy to ask.
#[cfg(any(target_os = "linux", windows))]
pub(crate) fn tiling() -> Option<bool> {
    let Some(manager) = MANAGER.get() else {
        return Some(false);
    };
    manager.state.try_lock().ok().map(|state| state.tiling())
}

/// Whether a caught binding runs: a swipe's `bar-panel` command toggles its
/// panel, so it runs only when that goes the swipe's way.
fn gesture_runs(
    binding: &shortcuts::Binding,
    way: Option<crate::tiling::gestures::PanelWay>,
    open: impl Fn(&str) -> bool,
) -> bool {
    match (binding, way) {
        (shortcuts::Binding::Window(Action::BarPanel(panel)), Some(way)) => {
            open(panel) == (way == crate::tiling::gestures::PanelWay::Close)
        }
        _ => true,
    }
}

/// Runs a wheel, button or swipe binding on the key loop, as its key would.
/// With `panel`, a `bar-panel` command runs only to open or only to close
/// its panel. Returns whether Nimble knows the command, so the source
/// swallows only those.
pub(crate) fn run_gesture(
    run: &crate::tiling::gestures::Run,
    panel: Option<crate::tiling::gestures::PanelWay>,
) -> bool {
    let Some(binding) = shortcuts::gesture_binding(run) else {
        return false;
    };
    MANAGER
        .get()
        .and_then(|manager| manager.events.get())
        .is_some_and(|events| events.send(Event::Gesture(binding, panel)).is_ok())
}

pub(crate) fn swipes_on() -> bool {
    MANAGER
        .get()
        .is_some_and(|manager| manager.swipes_on.load(std::sync::atomic::Ordering::Acquire))
}

pub(crate) fn tiling_gestures(
    platform: crate::runtime::action::Platform,
) -> crate::tiling::gestures::Lookup {
    use crate::tiling::gestures::{Gestures, Lookup};
    let Some(manager) = MANAGER.get() else {
        return Lookup::Off;
    };
    if !manager
        .tiling_active
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Lookup::Off;
    }
    let Ok(cache) = manager.gestures.try_lock() else {
        return Lookup::Busy;
    };
    if cache.platform == Some(platform)
        && let Some(parsed) = &cache.parsed
    {
        return Lookup::Bound(parsed.clone());
    }
    if cache.parsed.is_some() {
        return Lookup::Bound(Gestures::new(&cache.raw, platform));
    }
    Lookup::Off
}

/// The tiling settings while Nimble arranges windows, for a move-key drag,
/// or `None` while it does not or is too busy to ask.
pub(crate) fn tiling_config() -> Option<crate::tiling::TilingConfig> {
    let manager = MANAGER.get()?;
    if !manager.state.try_lock().ok()?.tiling() {
        return None;
    }
    manager.tiler.try_lock().ok()?.config().cloned()
}

pub(crate) fn track_drag(moved: Option<&crate::tiling::WindowHandle>) -> bool {
    let Some(manager) = MANAGER.get() else {
        return false;
    };
    // A busy state only skips the pickup snapshot: the drop then starts its
    // undo step from the release instead.
    let screens = manager
        .state
        .try_lock()
        .ok()
        .map(|state| state.screens().to_vec());
    manager
        .tiler
        .try_lock()
        .ok()
        .is_some_and(|mut tiler| tiler.track_drag(moved, screens.as_deref()))
}

pub(crate) fn record_drop(modifiers: crate::tiling::zones::Modifiers, previewed_zones: bool) {
    if let Some(manager) = MANAGER.get() {
        let state = manager.state.lock().unwrap();
        let screens = state.screens().to_vec();
        manager
            .tiler
            .lock()
            .unwrap()
            .finish_drag(&screens, modifiers, previewed_zones);
    }
}

pub(crate) fn highlight_context(window: u64) -> Option<crate::highlight::Context> {
    let manager = MANAGER.get()?;
    let state = manager.state.try_lock().ok()?;
    Some(crate::highlight::Context {
        paused: state.paused && state.requested,
        desk_color: state.desks.color_of(window),
        hidden: state.isolation.is_parked_native(window),
    })
}

fn recipe(active: bool) {
    let mut early = EARLY_RECIPES.lock().unwrap();
    if let Some(manager) = MANAGER.get() {
        drop(early);
        manager.recipe(active);
        if let Some(tx) = manager.events.get() {
            let _ = tx.send(Event::Wake);
        }
    } else if active {
        *early += 1;
    } else {
        *early = early.saturating_sub(1);
    }
}

pub(crate) fn reserve_recipe() -> Recipe {
    recipe(true);
    Recipe
}

#[cfg(target_os = "macos")]
pub(crate) fn activate_leader_app(bundle_id: &str) -> Result<DeskOutcome, String> {
    MANAGER.get().map_or(Ok(DeskOutcome::OpenApp), |manager| {
        manager.leader_app(bundle_id)
    })
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn show_leader_app(
    app: &crate::runtime::action::AppId,
    windows: &[crate::tiling::WindowId],
) -> Result<DeskOutcome, String> {
    MANAGER.get().map_or(Ok(DeskOutcome::OpenApp), |manager| {
        manager.show_leader_app(app, windows)
    })
}

#[cfg(target_os = "macos")]
pub(crate) fn hidden_window_number(number: u64) -> bool {
    MANAGER.get().is_some_and(|manager| {
        manager
            .state
            .lock()
            .unwrap()
            .isolation
            .is_parked_native(number)
    })
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn hidden_windows() -> HiddenWindows {
    MANAGER
        .get()
        .map(|manager| manager.hidden_windows())
        .unwrap_or_default()
}

pub(crate) fn supports_workspaces() -> bool {
    MANAGER
        .get()
        .is_some_and(|manager| manager.state.lock().unwrap().observation.supported)
}

/// Switches to the Workspace an Open app Leader Cut opens its app on, before the app launches.
/// An unknown ID leaves the focused Workspace in place.
pub(crate) fn switch_for_opens_on(reference: &str) -> Result<(), String> {
    let Some(manager) = MANAGER.get() else {
        return Ok(());
    };
    manager.refresh();
    manager.switch_for_opens_on(reference)
}

pub(crate) fn expect_cut_launch(app: &crate::runtime::action::AppId) -> Option<std::time::Instant> {
    let mut state = MANAGER.get()?.state.lock().unwrap();
    (state.ownership() == Ownership::Manager).then(|| state.desks.expect_launch(app.clone()))
}

pub(crate) fn cancel_cut_launch(at: std::time::Instant) {
    if let Some(manager) = MANAGER.get() {
        manager.state.lock().unwrap().desks.cancel_launch(at);
    }
}

pub(crate) fn send_bench_window(
    pid: i32,
    element: &crate::tiling::WindowHandle,
    desk: &str,
) -> Result<(), String> {
    let manager = MANAGER.get().ok_or("Window management is unavailable.")?;
    manager.refresh();
    manager.send_bench(desk, |tiler| tiler.identify(pid, element))
}

pub(crate) fn focus_visible_after_bench() {
    if let Some(manager) = MANAGER.get() {
        manager.refresh();
        manager.focus_visible_after_bench();
    }
}

pub(crate) fn capture_bench_window(
    element: &crate::tiling::WindowHandle,
) -> (Result<(String, usize), String>, Option<crate::tiling::Rect>) {
    match MANAGER.get() {
        Some(manager) => manager.capture_window(element),
        None => (Err("Window management is unavailable.".into()), None),
    }
}

impl Manager {
    fn capture_window(
        &self,
        element: &crate::tiling::WindowHandle,
    ) -> (Result<(String, usize), String>, Option<crate::tiling::Rect>) {
        let state = self.state.lock().unwrap();
        let tiler = self.tiler.lock().unwrap();
        let matched_ids = equal_elements(
            element,
            tiler
                .window_handles()
                .into_iter()
                .map(|(id, candidate)| (candidate, id))
                .collect(),
        );
        if matched_ids.len() == 1
            && tiler
                .observed
                .iter()
                .any(|w| w.id == matched_ids[0] && state.tiling_config.excludes_by_rule(w.app()))
        {
            return (Err("Excluded · not positioned".into()), None);
        }
        let logical = captured_frame(element, tiler.window_handles(), |id| {
            state.isolation.parked_frame(id)
        });
        let assignment = if state.ownership() != Ownership::Manager || state.paused {
            Err("Turn on and resume window management to capture each window's Workspace and order.".into())
        } else if state.recovery_pending() {
            Err(
                "Restore the pending Workspace windows before capturing each window's Workspace and order."
                    .into(),
            )
        } else if state.desk_error.is_some() || state.tiling_error.is_some() {
            Err("Window management could not read the current Workspace layout.".into())
        } else {
            let windows = tiler
                .capture_windows()
                .into_iter()
                .filter(|(_, desk, _)| {
                    state
                        .desks
                        .config
                        .named
                        .iter()
                        .any(|named| named.name == *desk)
                })
                .collect();
            match_captured_element(element, windows)
        };
        (assignment, logical)
    }
}

fn equal_elements<T>(
    element: &crate::tiling::WindowHandle,
    candidates: Vec<(crate::tiling::WindowHandle, T)>,
) -> Vec<T> {
    candidates
        .into_iter()
        .filter(|(candidate, _)| candidate == element)
        .map(|(_, value)| value)
        .collect()
}

fn captured_frame(
    element: &crate::tiling::WindowHandle,
    known: Vec<(crate::tiling::WindowId, crate::tiling::WindowHandle)>,
    parked_frame: impl Fn(crate::tiling::WindowId) -> Option<crate::tiling::Rect>,
) -> Option<crate::tiling::Rect> {
    let ids = equal_elements(
        element,
        known
            .into_iter()
            .map(|(id, element)| (element, id))
            .collect(),
    );
    match ids.as_slice() {
        [id] => parked_frame(*id),
        _ => None,
    }
}

fn match_captured_element(
    element: &crate::tiling::WindowHandle,
    windows: Vec<(crate::tiling::WindowHandle, String, usize)>,
) -> Result<(String, usize), String> {
    let matches = equal_elements(
        element,
        windows
            .into_iter()
            .map(|(candidate, desk, order)| (candidate, (desk, order)))
            .collect(),
    );
    match matches.as_slice() {
        [(desk, order)] => Ok((desk.clone(), *order)),
        [] => Err("Nimble doesn't manage this window, so it has no Workspace or order.".into()),
        _ => Err("More than one managed Accessibility element matched; skipped.".into()),
    }
}

pub(crate) fn place_bench_frame(
    pid: i32,
    element: &crate::tiling::WindowHandle,
    frame: crate::tiling::Rect,
    place: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if let Some(manager) = MANAGER.get() {
        manager.place_bench(frame, |tiler| tiler.identify(pid, element), place)
    } else {
        place()
    }
}

/// Runs a Workspace or window key the desktop's shortcuts portal reported.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn portal_key(id: u32) {
    shortcuts::portal_key(id);
}

pub(crate) fn configured_keys(
    tiling: Option<&serde_json::Value>,
) -> Result<std::collections::BTreeSet<u32>, String> {
    let config = crate::tiling::TilingConfig::from_namespace(tiling)?;
    Ok(shortcuts::configured_keys(&config.shortcuts))
}

/// The app of the last window Nimble saw take focus, as this system's app ID,
/// so Add rule can offer it on Windows and Linux. Nimble's own windows are
/// skipped.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn last_local_app() -> Option<(String, crate::runtime::action::AppId)> {
    let manager = MANAGER.get()?;
    let state = manager.state.lock().unwrap();
    local_app_of(
        state.focused_window_app.as_ref()?,
        crate::runtime::action::Platform::current(),
    )
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn local_app_of(
    app: &FocusedWindowApp,
    platform: crate::runtime::action::Platform,
) -> Option<(String, crate::runtime::action::AppId)> {
    let name = app.name.clone().unwrap_or_default();
    if name.eq_ignore_ascii_case("nimble") {
        return None;
    }
    let id = app.app_ids.iter().find(|id| id.fits(platform))?.clone();
    Some((name, id))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ownership {
    Unsupported,
    Disabled,
    Conflict,
    PermissionRequired,
    WorkspaceRecipe,
    Manager,
}

impl Ownership {
    const ALL: [Self; 6] = [
        Self::Unsupported,
        Self::Disabled,
        Self::Conflict,
        Self::PermissionRequired,
        Self::WorkspaceRecipe,
        Self::Manager,
    ];

    const fn code(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::Disabled => "disabled",
            Self::Conflict => "conflict",
            Self::PermissionRequired => "permissionRequired",
            Self::WorkspaceRecipe => "workspaceRecipe",
            Self::Manager => "manager",
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|ownership| ownership.code() == code)
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    const fn keeps_workspaces(self) -> bool {
        matches!(self, Self::Manager | Self::WorkspaceRecipe)
    }

    const fn reason(self) -> Option<&'static str> {
        Some(match self {
            Self::Disabled => "window management is off",
            Self::Conflict => "another window manager is running",
            Self::PermissionRequired => "window management needs Accessibility permission",
            Self::Unsupported => "window management is not supported here",
            Self::WorkspaceRecipe => "another Bench is running",
            Self::Manager => return None,
        })
    }
}

impl serde::Serialize for Ownership {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

pub(crate) fn ownership_reason(code: &str) -> Option<&'static str> {
    Ownership::from_code(code)?.reason()
}

pub(crate) fn desks_unavailable() -> Option<&'static str> {
    let Some(manager) = MANAGER.get() else {
        return Some("window management is off");
    };
    let state = manager.state.lock().unwrap();
    match state.ownership() {
        Ownership::Manager | Ownership::WorkspaceRecipe if state.paused => {
            Some("window management is paused")
        }
        Ownership::Manager | Ownership::WorkspaceRecipe => None,
        ownership => ownership.reason(),
    }
}

pub(crate) fn set_bench_layout(desk: &str, mode: crate::tiling::tree::Mode) -> Result<(), String> {
    let manager = MANAGER.get().ok_or("Window management is unavailable.")?;
    manager.refresh();
    let resolved = manager.resolve_workspace(desk);
    manager.set_bench_layout(&resolved, mode)
}

pub(crate) fn order_bench_windows(
    desk: &str,
    windows: &[(i32, crate::tiling::WindowHandle)],
) -> Result<(), String> {
    let manager = MANAGER.get().ok_or("Window management is unavailable.")?;
    manager.refresh();
    let resolved = manager.resolve_workspace(desk);
    manager.order_bench(&resolved, |tiler| {
        windows
            .iter()
            .filter_map(|(pid, window)| tiler.identify(*pid, window).ok())
            .collect()
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) fn opens_on_elsewhere(reference: &str) -> bool {
    MANAGER.get().is_some_and(|manager| {
        manager.refresh();
        manager.opens_on_elsewhere(reference)
    })
}

pub(crate) fn workspace_id(reference: &str) -> String {
    MANAGER
        .get()
        .and_then(|manager| {
            let state = manager.state.lock().unwrap();
            Some(state.desks.config.find(reference)?.id.clone())
        })
        .unwrap_or_else(|| reference.to_owned())
}

pub(crate) fn bring_window_here(id: crate::tiling::WindowId) -> Result<(), String> {
    let manager = MANAGER.get().ok_or("Window management is unavailable.")?;
    manager.refresh();
    manager.bring_window_here(id)
}

pub(crate) fn select_bench_desk(desk: &str) -> Result<(), String> {
    let manager = MANAGER.get().ok_or("Window management is unavailable.")?;
    manager.refresh();
    manager.select_bench(desk)
}

/// What the menu bar icon's menu shows: the state as `nimble status` prints
/// it, and whether focus follows the pointer, or `None` where the desktop
/// decides that.
pub(crate) struct MenuState {
    pub snapshot: Value,
    pub pointer_focus: Option<bool>,
}

pub(crate) fn menu_state() -> Option<MenuState> {
    let manager = MANAGER.get()?;
    let hovers = manager.tiler.lock().unwrap().hovers();
    let state = manager.state.lock().unwrap();
    Some(MenuState {
        snapshot: state.snapshot(),
        pointer_focus: hovers.then_some(state.tiling_config.pointer.focus_follows),
    })
}

/// Waits until the state moves past `revision`, or `timeout` passes, and
/// returns the revision then. `None` before window management starts.
pub(crate) fn wait_for_change(revision: u64, timeout: std::time::Duration) -> Option<u64> {
    let manager = MANAGER.get()?;
    let state = manager.state.lock().unwrap();
    let (state, _) = manager
        .changed
        .wait_timeout_while(state, timeout, |s| s.revision == revision)
        .unwrap();
    Some(state.revision)
}

/// Runs a `nimble` command chosen from the menu bar icon's menu.
pub(crate) fn run_from_menu(command: &str, target: Option<&str>) -> Result<(), String> {
    let manager = MANAGER.get().ok_or("Window management is unavailable.")?;
    manager.refresh();
    menu_command(manager, command, target)
}

fn menu_command(manager: &Manager, command: &str, target: Option<&str>) -> Result<(), String> {
    endpoint::execute(
        manager,
        command_log::Source::Menu,
        command,
        target,
        false,
        false,
    )
    .unwrap_or_else(|| Err(format!("Nimble can't run {command} from the menu.")))
    .map_err(|error| {
        let snapshot = manager.state.lock().unwrap().snapshot();
        endpoint::explain(&error, &snapshot)
    })
}

pub(crate) fn recover() -> Result<(), String> {
    if let Some(manager) = MANAGER.get() {
        manager.refresh();
        return manager.recover(true);
    }
    Err("Window management is unavailable in this session.".into())
}

/// Keeps window management off after a restart that comes before setup's
/// first choice. Elsewhere Nimble already starts with the last choice.
pub(crate) fn stay_off_until_chosen<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager as _;
        last_choice::hold(app.state::<crate::runtime::RuntimeState>().data_folder())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok(())
}

pub(crate) async fn prepare_for_restart() {
    crate::background::note_restart(managing());
    if let Some(manager) = MANAGER.get() {
        match tauri::async_runtime::spawn_blocking(move || manager.exit()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                eprintln!("Could not recover Nimble's windows before restarting: {error}")
            }
            Err(error) => eprintln!("Could not complete restart recovery: {error}"),
        }
    }
}

/// Whether Nimble is managing windows now.
pub(crate) fn managing() -> bool {
    MANAGER
        .get()
        .is_some_and(|manager| manager.state.lock().unwrap().requested)
}

/// Turns window management back on after the windows were brought back for
/// an update that then failed to install. Returns what to tell the user when
/// it could not.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn resume_after_failed_install(managing: bool) -> Option<String> {
    crate::background::forget_restart();
    let manager = MANAGER.get()?;
    manager
        .resume_after_failed_install(managing)
        .err()
        .map(|error| {
            format!("Nimble brought your windows back for the update and could not turn window management on again ({error}). Turn it on from Workspaces.")
        })
}

pub(crate) fn recover_before_exit(
    app: &tauri::AppHandle,
    code: Option<i32>,
    api: &tauri::ExitRequestApi,
) {
    let Some(manager) = MANAGER.get() else {
        return;
    };
    if code == Some(tauri::RESTART_EXIT_CODE) {
        return;
    }
    match EXIT_RECOVERY.request(false) {
        quitting::Step::Quit => return,
        quitting::Step::Wait => {}
        quitting::Step::Recover => recover_then_quit(app, manager, code.unwrap_or(0)),
    }
    api.prevent_exit();
}

static EXIT_RECOVERY: quitting::Recovery = quitting::Recovery::new();

fn recover_then_quit(app: &tauri::AppHandle, manager: &'static Manager, code: i32) {
    let app = app.clone();
    std::thread::spawn(move || {
        let recovered = quitting::within(quitting::TIME_TO_RECOVER, move || manager.exit())
            .unwrap_or_else(|| Err("It took too long.".into()));
        if let Err(error) = recovered {
            eprintln!("Could not recover Nimble's windows before quitting: {error}");
        }
        let system_waits = EXIT_RECOVERY.finish();
        #[cfg(target_os = "macos")]
        if system_waits {
            let _ = app.run_on_main_thread(quitting::system::quit_now);
            return;
        }
        #[cfg(not(target_os = "macos"))]
        let _ = system_waits;
        app.exit(code);
    });
}

#[cfg(target_os = "macos")]
fn recover_before_system_quits(app: &tauri::AppHandle) {
    let app = app.clone();
    let asked = quitting::system::ask_before_quitting(move || {
        let Some(manager) = MANAGER.get() else {
            return true;
        };
        match EXIT_RECOVERY.request(true) {
            quitting::Step::Quit => true,
            quitting::Step::Wait => false,
            quitting::Step::Recover => {
                recover_then_quit(&app, manager, 0);
                false
            }
        }
    });
    if !asked {
        eprintln!("Quitting from the Dock can't bring hidden windows back first.");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn the_status_names_the_system_swipes_that_clash_while_swipes_are_on() {
        crate::tiling::swipe_clashes::assume_system_gestures(vec![
            crate::tiling::swipe_clashes::SystemGesture {
                name: "a system swipe",
                swipes: &[crate::tiling::gestures::Trigger::Swipe3Left],
                keeps: false,
            },
            crate::tiling::swipe_clashes::SystemGesture {
                name: "a swipe the system keeps",
                swipes: &[crate::tiling::gestures::Trigger::Swipe4Up],
                keeps: true,
            },
        ]);
        let manager = Manager::new(observation);
        manager.update(|state| {
            state.requested = true;
            true
        });
        manager.refresh();
        assert!(manager.state.lock().unwrap().tiling());
        assert_eq!(snapshot(&manager)["swipeClashes"], Value::Null);
        assert_eq!(snapshot(&manager)["swipesKept"], Value::Null);
        manager.state.lock().unwrap().tiling_config.pointer.swipes = true;
        assert_eq!(
            snapshot(&manager)["swipeClashes"],
            json!(["a system swipe"])
        );
        assert_eq!(snapshot(&manager)["swipesKept"], json!(["Swipe4Up"]));
    }

    #[test]
    fn a_swipe_opens_or_closes_a_bar_panel_only_its_own_way() {
        use crate::tiling::gestures::PanelWay;
        let overview = super::shortcuts::Binding::Window(super::Action::BarPanel("overview"));
        let shut = |_: &str| false;
        let shown = |panel: &str| panel == "overview";
        assert!(super::gesture_runs(&overview, Some(PanelWay::Open), shut));
        assert!(!super::gesture_runs(&overview, Some(PanelWay::Open), shown));
        assert!(super::gesture_runs(&overview, Some(PanelWay::Close), shown));
        assert!(!super::gesture_runs(&overview, Some(PanelWay::Close), shut));
        assert!(
            super::gesture_runs(&overview, None, shown),
            "a key or wheel toggles it"
        );
        let next = super::shortcuts::Binding::Window(super::Action::Next);
        assert!(super::gesture_runs(&next, Some(PanelWay::Close), shut));
    }

    use super::*;
    use std::{sync::Arc, time::Duration};

    fn observation() -> Observation {
        Observation {
            supported: true,
            permission: true,
            focused: None,
            displays: json!([]),
        }
    }

    fn snapshot(manager: &Manager) -> Value {
        manager.state.lock().unwrap().snapshot()
    }

    #[test]
    fn a_missing_gnome_extension_points_to_settings_permissions() {
        assert_eq!(
            Access::GnomeExtension.needed_by("Workspace recovery"),
            "Workspace recovery needs Nimble's GNOME extension, which is off. Turn it on in Settings → Permissions or in GNOME's Extensions app."
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn capture_requires_exactly_one_equal_retained_element() {
        use core_foundation::{base::TCFType, string::CFString};
        let a = crate::tiling::WindowHandle::new(CFString::new("window A").as_CFType());
        let equal = crate::tiling::WindowHandle::new(CFString::new("window A").as_CFType());
        let other = crate::tiling::WindowHandle::new(CFString::new("window B").as_CFType());
        assert_eq!(
            match_captured_element(&a, vec![(equal.clone(), "Code".into(), 2)]),
            Ok(("Code".into(), 2))
        );
        assert_eq!(
            match_captured_element(&a, vec![(other, "Code".into(), 2)]).unwrap_err(),
            "Nimble doesn't manage this window, so it has no Workspace or order."
        );
        assert!(
            match_captured_element(
                &a,
                vec![(a.clone(), "Code".into(), 1), (equal, "Mail".into(), 0)]
            )
            .unwrap_err()
            .contains("More than one")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn capture_reads_a_parked_window_by_its_logical_frame() {
        use core_foundation::{base::TCFType, string::CFString};
        let element = crate::tiling::WindowHandle::new(CFString::new("parked").as_CFType());
        let other = crate::tiling::WindowHandle::new(CFString::new("visible").as_CFType());
        let logical = crate::tiling::Rect {
            x: 1920,
            y: 0,
            width: 960,
            height: 1080,
        };
        let parked = |id: crate::tiling::WindowId| (id == 7).then_some(logical);
        assert_eq!(
            captured_frame(
                &element,
                vec![(3, other.clone()), (7, element.clone())],
                parked
            ),
            Some(logical)
        );
        assert_eq!(
            captured_frame(&element, vec![(3, element.clone())], parked),
            None
        );
        assert_eq!(captured_frame(&element, vec![(3, other)], parked), None);
        assert_eq!(
            captured_frame(
                &element,
                vec![(7, element.clone()), (8, element.clone())],
                parked
            ),
            None
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn pending_recovery_refuses_capture_even_with_manager_ownership() {
        use core_foundation::{base::TCFType, string::CFString};
        let folder = tempfile::tempdir().unwrap();
        let journal = folder.path().join("desk-recovery.json");
        std::fs::write(&journal, b"Unreadable journal").unwrap();
        let manager = Manager::new(observation);
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        assert_eq!(
            manager.state.lock().unwrap().ownership(),
            Ownership::Manager
        );
        let (assignment, _) = manager.capture_window(&crate::tiling::WindowHandle::new(
            CFString::new("window").as_CFType(),
        ));
        assert_eq!(
            assignment.unwrap_err(),
            "Restore the pending Workspace windows before capturing each window's Workspace and order."
        );
    }

    #[test]
    fn unfinished_setup_in_a_hidden_window_leaves_nimble_s_keys_working() {
        let manager = Manager::new(observation);
        manager.management(true).unwrap();
        let now = std::time::Instant::now();
        manager.record_keys(true, false);
        assert!(manager.state.lock().unwrap().key_scope(now) == shortcuts::Scope::All);
        manager.record_keys(true, true);
        assert!(manager.state.lock().unwrap().key_scope(now) == shortcuts::Scope::Off);
        manager.record_keys(true, false);
        assert!(manager.state.lock().unwrap().key_scope(now) == shortcuts::Scope::All);
    }

    #[test]
    fn recording_a_key_releases_nimble_s_keys_for_a_while() {
        let manager = Manager::new(observation);
        manager.update(|state| {
            state.requested = true;
            true
        });
        let now = std::time::Instant::now();
        assert!(manager.state.lock().unwrap().keys_active(now));
        manager.record_keys(true, true);
        let state = manager.state.lock().unwrap();
        assert!(!state.keys_active(now));
        assert!(state.keys_active(now + RECORD_KEYS_FOR + std::time::Duration::from_secs(1)));
        drop(state);
        manager.record_keys(false, true);
        assert!(manager.state.lock().unwrap().keys_active(now));
        manager.pause(true);
        assert!(!manager.state.lock().unwrap().keys_active(now));
    }

    #[test]
    fn a_normal_launch_manages_windows_without_the_login_preferences() {
        let manual = Manager::new(observation);
        manual.manage_at_launch(false, Ok(false), false);
        assert_eq!(snapshot(&manual)["ownership"], "manager");
        assert!(snapshot(&manual).get("loginManagementReason").is_none());

        let unchecked = Manager::new(observation);
        unchecked.manage_at_launch(false, Err("launchd".into()), false);
        assert_eq!(snapshot(&unchecked)["ownership"], "manager");
    }

    #[test]
    fn a_launch_elsewhere_keeps_the_last_choice_and_a_login_also_needs_the_setting() {
        for (left_on, login, opted_in, ownership) in [
            (false, false, true, "disabled"),
            (false, true, true, "disabled"),
            (true, false, false, "manager"),
            (true, true, false, "disabled"),
            (true, true, true, "manager"),
        ] {
            let manager = Manager::new(observation);
            manager.resume_at_launch(left_on, login, opted_in);
            assert_eq!(
                snapshot(&manager)["ownership"],
                ownership,
                "{left_on} {login} {opted_in}"
            );
        }
    }

    #[test]
    fn a_failed_install_after_recovery_turns_management_back_on() {
        let manager = Manager::new(observation);
        manager.management(true).unwrap();
        manager.exit().unwrap();
        assert_eq!(snapshot(&manager)["enabled"], false);
        assert_eq!(manager.management(true), Err("quitting".into()));
        manager.resume_after_failed_install(true).unwrap();
        assert_eq!(snapshot(&manager)["enabled"], true);
        assert_eq!(snapshot(&manager)["ownership"], "manager");

        let manager = Manager::new(observation);
        manager.exit().unwrap();
        manager.resume_after_failed_install(false).unwrap();
        assert_eq!(snapshot(&manager)["enabled"], false);
        manager.management(true).unwrap();
    }

    #[test]
    fn turning_management_on_or_off_is_remembered_but_quitting_is_not() {
        let choices = Arc::new(Mutex::new(Vec::new()));
        let seen = choices.clone();
        let mut manager = Manager::new(observation);
        manager.remember_choice = Some(Box::new(move |on| seen.lock().unwrap().push(on)));
        manager.management(true).unwrap();
        manager.management(false).unwrap();
        manager.management(true).unwrap();
        manager.exit().unwrap();
        assert_eq!(*choices.lock().unwrap(), [true, false, true]);
    }

    #[test]
    fn pausing_while_management_is_off_does_not_keep_it_paused_after_turning_it_on() {
        let manager = Manager::new(observation);
        manager.pause(true);
        assert_eq!(snapshot(&manager)["paused"], false);
        manager.management(true).unwrap();
        assert_eq!(snapshot(&manager)["paused"], false);
        assert_eq!(snapshot(&manager)["workspaceMode"], "isolated");
        manager.pause(true);
        assert_eq!(snapshot(&manager)["paused"], true);
    }

    #[test]
    fn turning_management_on_clears_why_it_stayed_off_at_login() {
        let manager = Manager::new(observation);
        manager.manage_at_launch(true, Ok(false), true);
        assert_eq!(
            snapshot(&manager)["loginManagementReason"],
            "Start at login is off."
        );
        manager.management(true).unwrap();
        assert_eq!(snapshot(&manager).get("loginManagementReason"), None);
    }

    #[test]
    fn add_rule_offers_the_last_local_app_but_never_nimble() {
        use crate::runtime::action::{AppId, Platform};
        let exe = AppId::Exe {
            path: "C:\\Tools\\code.exe".into(),
        };
        let app = |name: &str, ids: Vec<AppId>| FocusedWindowApp {
            window: None,
            name: Some(name.into()),
            bundle_id: None,
            app_ids: ids,
        };
        assert_eq!(
            local_app_of(&app("Code", vec![exe.clone()]), Platform::Windows),
            Some(("Code".into(), exe.clone()))
        );
        assert_eq!(
            local_app_of(&app("Code", vec![exe.clone()]), Platform::Linux),
            None
        );
        assert_eq!(
            local_app_of(&app("Nimble", vec![exe]), Platform::Windows),
            None
        );
    }

    #[test]
    fn automation_stays_off_where_the_backend_does_not_support_it() {
        let manager = Manager::new(observation);
        manager.management(true).unwrap();
        let now = std::time::Instant::now();
        assert!(manager.state.lock().unwrap().key_scope(now) == shortcuts::Scope::All);
        manager.state.lock().unwrap().support = Support {
            automation: false,
            ..Support::ALL
        };
        assert!(manager.state.lock().unwrap().key_scope(now) == shortcuts::Scope::Off);
        let capabilities = snapshot(&manager)["capabilities"].clone();
        assert_eq!(capabilities["automation"], false);
        for kind in ["management", "layout", "drag", "animation"] {
            assert_eq!(capabilities[kind], true, "{kind}");
        }
    }

    #[test]
    fn login_management_requires_both_preferences() {
        let login_disabled = Manager::new(observation);
        login_disabled.manage_at_launch(true, Ok(false), true);
        assert_eq!(snapshot(&login_disabled)["ownership"], "disabled");
        assert_eq!(
            snapshot(&login_disabled)["loginManagementReason"],
            "Start at login is off."
        );

        let unreadable = Manager::new(observation);
        unreadable.manage_at_launch(true, Err("launchd".into()), true);
        assert_eq!(snapshot(&unreadable)["ownership"], "disabled");
        assert_eq!(
            snapshot(&unreadable)["loginManagementReason"],
            "Could not check Start at login: launchd"
        );

        let resume_disabled = Manager::new(observation);
        resume_disabled.manage_at_launch(true, Ok(true), false);
        assert_eq!(snapshot(&resume_disabled)["ownership"], "disabled");
        assert_eq!(
            snapshot(&resume_disabled)["loginManagementReason"],
            "Resume window management at login is off."
        );

        let opted_in = Manager::new(observation);
        opted_in.manage_at_launch(true, Ok(true), true);
        assert_eq!(snapshot(&opted_in)["ownership"], "manager");
    }

    #[test]
    fn the_main_window_area_is_each_display_s_tiling_area() {
        let manager = Manager::new(|| Observation {
            displays: json!([
                {"id": "laptop", "name": "Built-in", "primary": true,
                    "workArea": {"x": 0, "y": 25, "width": 1440, "height": 875}},
                {"id": "wide", "name": "Wide", "primary": false,
                    "workArea": {"x": 1440, "y": 0, "width": 2560, "height": 1440}},
            ]),
            ..observation()
        });
        manager.refresh();
        let config: crate::tiling::TilingConfig =
            serde_json::from_value(json!({"outer": 10})).unwrap();
        let areas = manager.main_window_areas(&config);
        assert_eq!(areas.len(), 2);
        assert!(areas[0].primary && !areas[1].primary);
        assert_eq!(areas[0].work_area.height, 875);
        let tiling = areas[1].tiling;
        assert_eq!(
            (tiling.x, tiling.y, tiling.width, tiling.height),
            (1450, 10, 2540, 1420)
        );
    }

    #[test]
    fn a_normal_launch_keeps_the_safety_checks() {
        let without_permission = Manager::new(|| Observation {
            permission: false,
            ..observation()
        });
        without_permission.manage_at_launch(false, Ok(false), false);
        assert_eq!(snapshot(&without_permission)["ownership"], "disabled");
        assert_eq!(
            snapshot(&without_permission)["loginManagementReason"],
            "Window management needs Accessibility permission."
        );

        let competitor = Manager::new(observation).with_conflict_check(|| Some("yabai".into()));
        competitor.manage_at_launch(false, Ok(true), true);
        assert_eq!(snapshot(&competitor)["ownership"], "disabled");
        assert_eq!(
            snapshot(&competitor)["loginManagementReason"],
            "Another window manager was running: yabai."
        );

        let active_recipe = Manager::new(observation);
        active_recipe.recipe(true);
        active_recipe.manage_at_launch(false, Ok(false), false);
        assert_eq!(snapshot(&active_recipe)["ownership"], "disabled");
        assert_eq!(
            snapshot(&active_recipe)["loginManagementReason"],
            "A Bench was running."
        );
    }

    #[test]
    fn blocked_login_management_does_not_retry_after_permission_returns() {
        let observed = Arc::new(Mutex::new(Observation {
            permission: false,
            ..observation()
        }));
        let obs = observed.clone();
        let manager = Manager::new(move || obs.lock().unwrap().clone());
        manager.manage_at_launch(true, Ok(true), true);
        assert_eq!(snapshot(&manager)["ownership"], "disabled");
        assert!(
            snapshot(&manager)["loginManagementReason"]
                .as_str()
                .unwrap()
                .contains("Accessibility")
        );
        observed.lock().unwrap().permission = true;
        manager.refresh();
        assert_eq!(snapshot(&manager)["ownership"], "disabled");
    }

    #[test]
    fn login_management_leaves_placement_with_other_managers_and_recipes() {
        let competitor = Manager::new(observation).with_conflict_check(|| Some("AeroSpace".into()));
        competitor.manage_at_launch(true, Ok(true), true);
        assert_eq!(snapshot(&competitor)["ownership"], "disabled");
        assert!(
            snapshot(&competitor)["loginManagementReason"]
                .as_str()
                .unwrap()
                .contains("AeroSpace")
        );

        let active_recipe = Manager::new(observation);
        active_recipe.recipe(true);
        active_recipe.manage_at_launch(true, Ok(true), true);
        assert_eq!(snapshot(&active_recipe)["ownership"], "disabled");
        assert!(
            snapshot(&active_recipe)["loginManagementReason"]
                .as_str()
                .unwrap()
                .contains("Bench")
        );
        active_recipe.recipe(false);
        assert_eq!(snapshot(&active_recipe)["ownership"], "disabled");
    }

    #[test]
    fn login_management_attempts_journal_recovery_before_requesting_placement() {
        let folder = tempfile::tempdir().unwrap();
        let journal = folder.path().join("desk-recovery.json");
        std::fs::write(&journal, b"Unreadable journal").unwrap();
        let manager = Manager::new(observation);
        manager.state.lock().unwrap().isolation = Isolation::open(Ok(journal));
        assert!(snapshot(&manager)["recoveryError"].is_null());

        manager.manage_at_launch(true, Ok(true), true);

        assert_eq!(snapshot(&manager)["ownership"], "disabled");
        assert_eq!(snapshot(&manager)["deskMode"], "recoveryPending");
        assert!(
            snapshot(&manager)["recoveryError"]
                .as_str()
                .unwrap()
                .contains("journal")
        );
        assert_eq!(
            snapshot(&manager)["loginManagementReason"],
            "Workspace recovery was pending."
        );
    }

    #[test]
    fn pending_journal_blocks_placement_even_with_manager_ownership() {
        let folder = tempfile::tempdir().unwrap();
        let journal = folder.path().join("desk-recovery.json");
        std::fs::write(&journal, b"Unreadable journal").unwrap();
        let manager = Manager::new(observation);
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        let state = manager.state.lock().unwrap();
        assert_eq!(state.ownership(), Ownership::Manager);
        assert!(!state.tiling());
        assert_eq!(state.snapshot()["deskMode"], "recoveryPending");
        assert!(
            state.snapshot()["recoveryError"]
                .as_str()
                .unwrap()
                .contains("journal")
        );
        drop(state);
        assert!(
            manager
                .bench_frame(
                    |_| panic!("recovery must finish before identifying the bench window"),
                    || panic!("recovery must finish before writing the saved frame"),
                )
                .unwrap_err()
                .contains("pending Workspace windows")
        );
    }

    #[test]
    fn ownership_words_and_reasons_keep_their_spelling() {
        let words: Vec<_> = Ownership::ALL
            .into_iter()
            .map(|ownership| (json!(ownership), ownership_reason(ownership.code())))
            .collect();
        assert_eq!(
            words,
            [
                (
                    json!("unsupported"),
                    Some("window management is not supported here")
                ),
                (json!("disabled"), Some("window management is off")),
                (json!("conflict"), Some("another window manager is running")),
                (
                    json!("permissionRequired"),
                    Some("window management needs Accessibility permission")
                ),
                (json!("workspaceRecipe"), Some("another Bench is running")),
                (json!("manager"), None),
            ]
        );
        assert_eq!(ownership_reason("Window management is unavailable."), None);
    }

    #[test]
    fn environment_changes_yield_and_restore_requested_ownership() {
        let environment = Arc::new(Mutex::new(observation()));
        let observed = environment.clone();
        let manager = Manager::new(move || observed.lock().unwrap().clone());
        assert_eq!(snapshot(&manager)["ownership"], "disabled");
        manager.update(|state| {
            state.requested = true;
            true
        });
        assert_eq!(snapshot(&manager)["ownership"], "manager");
        environment.lock().unwrap().permission = false;
        manager.refresh();
        assert_eq!(snapshot(&manager)["ownership"], "permissionRequired");
        assert_eq!(snapshot(&manager)["enabled"], true);
        assert_eq!(snapshot(&manager)["revision"], 2);
        environment.lock().unwrap().permission = true;
        manager.refresh();
        assert_eq!(snapshot(&manager)["ownership"], "manager");
        manager.refresh();
        assert_eq!(snapshot(&manager)["revision"], 3);
    }

    #[test]
    fn access_granted_while_management_is_off_is_noticed_without_a_restart() {
        let environment = Arc::new(Mutex::new(Observation {
            permission: false,
            ..observation()
        }));
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (observed, counted) = (environment.clone(), reads.clone());
        let manager = Manager::new(move || {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            observed.lock().unwrap().clone()
        });
        manager.recheck_access();
        assert_eq!(snapshot(&manager)["permission"], false);
        environment.lock().unwrap().permission = true;
        manager.recheck_access();
        assert_eq!(snapshot(&manager)["permission"], true);
        assert_eq!(snapshot(&manager)["ownership"], "disabled");

        let settled = reads.load(std::sync::atomic::Ordering::Relaxed);
        manager.recheck_access();
        assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), settled);
    }

    #[test]
    fn another_window_manager_is_checked_at_launch_and_on_turn_on_but_not_on_refresh() {
        let running = Arc::new(Mutex::new(Some("yabai".to_owned())));
        let checks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let manager = {
            let running = running.clone();
            let checks = checks.clone();
            Manager::new(observation).with_conflict_check(move || {
                checks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                running.lock().unwrap().clone()
            })
        };
        let count = || checks.load(std::sync::atomic::Ordering::SeqCst);
        manager.manage_at_launch(false, Ok(false), false);
        assert_eq!(count(), 1);
        assert_eq!(snapshot(&manager)["ownership"], "disabled");
        assert_eq!(snapshot(&manager)["conflict"], "yabai");
        assert_eq!(
            snapshot(&manager)["loginManagementReason"],
            "Another window manager was running: yabai."
        );
        for _ in 0..3 {
            manager.refresh();
        }
        assert_eq!(count(), 1);
        assert_eq!(manager.management(true), Err("conflict".into()));
        assert_eq!(count(), 2);
        assert_eq!(snapshot(&manager)["enabled"], false);
        *running.lock().unwrap() = None;
        manager.refresh();
        assert_eq!(snapshot(&manager)["conflict"], "yabai");
        assert_eq!(manager.management(true), Ok(()));
        assert_eq!(count(), 3);
        assert_eq!(snapshot(&manager)["conflict"], Value::Null);
        assert_eq!(snapshot(&manager)["ownership"], "manager");
        *running.lock().unwrap() = Some("AeroSpace".into());
        manager.refresh();
        assert_eq!(count(), 3);
        assert_eq!(snapshot(&manager)["ownership"], "manager");
    }

    struct Fake(Arc<Mutex<Vec<crate::tiling::Move>>>);

    impl crate::tiling::Desktop for Fake {
        fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
            Ok(vec![crate::tiling::Observed {
                app_ids: Vec::new(),
                id: 1,
                bundle_id: None,
                app_name: "Editor".into(),
                traits: Default::default(),
                frame: crate::tiling::Rect {
                    x: 5,
                    y: 5,
                    width: 50,
                    height: 50,
                },
            }])
        }
        fn apply(&mut self, moves: &[crate::tiling::Move]) {
            self.0.lock().unwrap().extend_from_slice(moves);
        }
    }

    #[test]
    fn the_loop_tiles_only_while_owning_and_restores_on_request() {
        let manager = Manager::new(|| Observation {
            displays: json!([{"id": "A", "name": "Built-in", "primary": true,
                "workArea": {"x": 0, "y": 0, "width": 1000, "height": 500}}]),
            ..observation()
        });
        let applied = Arc::new(Mutex::new(Vec::new()));
        *manager.tiler.lock().unwrap() = crate::tiling::Tiler::new(Box::new(Fake(applied.clone())));
        let mut config = crate::tiling::TilingConfig::default();
        let settings = || {
            crate::tiling::TilingConfig::from_namespace(Some(
                &json!({"inner":32,"shortcuts":{"direct":{"Alt+Q":"next"}}}),
            ))
        };
        manager.tile(&mut config, settings);
        assert!(applied.lock().unwrap().is_empty());
        manager.update(|state| {
            state.requested = true;
            true
        });
        manager.tile(&mut config, settings);
        assert_eq!(applied.lock().unwrap().len(), 1);
        assert_eq!(snapshot(&manager)["tiledWindows"], 1);
        manager.recipe(true);
        manager.tile(&mut config, || Err("unused".into()));
        assert_eq!(snapshot(&manager)["tilingError"], Value::Null);
        manager.recipe(false);
        manager.tile(&mut config, || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({"shortcuts":{"direct":[]}})))
        });
        assert!(
            snapshot(&manager)["tilingError"]
                .as_str()
                .unwrap()
                .contains("tiling settings")
        );
        assert_eq!(config.inner, crate::tiling::rules::InnerGapInput::All(32));
        assert_eq!(config.shortcuts.direct["Alt+Q"], "next".into());
        manager.tile(&mut config, || Ok(Default::default()));
        assert_eq!(snapshot(&manager)["tilingError"], Value::Null);
        assert!(config.shortcuts.direct.is_empty());
        manager.recover(false).unwrap();
        let last = *applied.lock().unwrap().last().unwrap();
        assert_eq!((last.frame.x, last.frame.width), (5, 50));
        assert_eq!(snapshot(&manager)["tiledWindows"], 0);
    }

    #[test]
    fn settings_and_hooks_are_read_while_paused_but_not_while_disabled() {
        let manager = Manager::new(|| Observation {
            displays: json!([{"id": "A", "name": "Built-in", "primary": true,
                "workArea": {"x": 0, "y": 0, "width": 1000, "height": 500}}]),
            ..observation()
        });
        let applied = Arc::new(Mutex::new(Vec::new()));
        *manager.tiler.lock().unwrap() = crate::tiling::Tiler::new(Box::new(Fake(applied.clone())));
        let mut config = crate::tiling::TilingConfig::default();
        let settings = || {
            crate::tiling::TilingConfig::from_namespace(Some(
                &json!({"hooks":{"deskChanged":"bar"}}),
            ))
        };
        assert!(matches!(
            manager.tile(&mut config, settings),
            hooks::Sample::Off
        ));
        assert_eq!(config.hooks.desk_changed, None);
        manager.update(|state| {
            state.requested = true;
            state.paused = true;
            true
        });
        let sample = manager.tile(&mut config, settings);
        assert_eq!(config.hooks.desk_changed.as_deref(), Some("bar"));
        assert_eq!(sample.focused().unwrap().desk, "1");
        assert!(applied.lock().unwrap().is_empty());
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "1");
        manager.recipe(true);
        assert!(matches!(manager.hook_focus(), hooks::Sample::Yielded));
        manager.recipe(false);
    }

    #[test]
    fn effective_settings_float_the_overlay_and_resolve_partial_display_names() {
        let config = crate::tiling::TilingConfig::from_namespace(Some(
            &json!({"displays":[{"name":"u2720","inner":3}]}),
        ))
        .unwrap();
        let screens = crate::tiling::screens(&json!([
            {"id":"a","name":"DELL U2720Q","primary":true,
             "workArea":{"x":0,"y":0,"width":1000,"height":800}}
        ]));
        let effective = effective(&config, "OpenWhispr", &screens, &[]);
        assert_eq!(
            effective.inner_for("a", "DELL U2720Q"),
            crate::tiling::tree::InnerGaps::all(3)
        );
        assert!(effective.floats(None, "openwhispr"));
        assert_eq!(effective.shortcuts, config.shortcuts);
    }

    #[test]
    fn effective_settings_are_copied_only_when_a_display_rule_or_the_overlay_changes_them() {
        use std::borrow::Cow;
        let screens = crate::tiling::screens(&json!([
            {"id":"a","name":"DELL U2720Q","formerName":"Studio","primary":true,
             "workArea":{"x":0,"y":0,"width":1000,"height":800}}
        ]));
        let known = [crate::runtime::known_displays::KnownDisplay {
            id: "b".into(),
            name: "Studio".into(),
            ..Default::default()
        }];
        let plain =
            crate::tiling::TilingConfig::from_namespace(Some(&json!({"inner": 3}))).unwrap();
        let with_rule = crate::tiling::TilingConfig::from_namespace(Some(
            &json!({"displays":[{"name":"u2720","inner":3}]}),
        ))
        .unwrap();
        let excluding = crate::tiling::TilingConfig::from_namespace(Some(
            &json!({"exclude":[{"appName":"OpenWhispr"}]}),
        ))
        .unwrap();

        for (config, overlay, copied) in [
            (&plain, "", false),
            (&plain, "OpenWhispr", true),
            (&with_rule, "", true),
            (&excluding, "OpenWhispr", false),
        ] {
            let resolved = effective_ref(config, overlay, &screens, &known);
            assert_eq!(*resolved, effective(config, overlay, &screens, &known));
            assert_eq!(matches!(resolved, Cow::Owned(_)), copied, "{overlay:?}");
        }
    }

    #[test]
    fn effective_settings_ignore_name_only_zone_rules_when_a_remembered_display_shares_the_name() {
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "zoneLayout": "halves",
            "displays": [
                {"name": "Studio", "layout": "zones", "zoneLayout": "thirds"},
                {"id": "b", "layout": "zones", "zoneLayout": "main-and-sides"}
            ]
        })))
        .unwrap();
        let screens = crate::tiling::screens(&json!([
            {"id":"a","name":"Studio","primary":true,
             "workArea":{"x":0,"y":0,"width":1600,"height":900}}
        ]));
        let known = [
            crate::runtime::known_displays::KnownDisplay {
                id: "a".into(),
                name: "Studio".into(),
                ..Default::default()
            },
            crate::runtime::known_displays::KnownDisplay {
                id: "b".into(),
                name: "Studio".into(),
                ..Default::default()
            },
        ];
        let resolved = effective(&config, "", &screens, &known);
        assert_eq!(
            resolved.layout_for("a", "Studio"),
            crate::tiling::tree::Mode::Tiles
        );
        assert_eq!(resolved.zone_layout_id("a", "Studio"), None);
        assert_eq!(
            resolved.zone_layout_id("b", "Studio"),
            Some("main-and-sides")
        );
        let single = effective(&config, "", &screens, &known[..1]);
        assert_eq!(
            single.layout_for("a", "Studio"),
            crate::tiling::tree::Mode::Zones
        );
        assert_eq!(single.zone_layout_id("a", "Studio"), Some("thirds"));
    }

    #[test]
    fn a_displays_own_layout_and_gaps_follow_it_to_another_id() {
        let known = [crate::runtime::known_displays::KnownDisplay {
            id: "H1".into(),
            name: "HISENSE".into(),
            other_ids: vec!["H2".into()],
        }];
        for rule in [
            json!({"name": "HISENSE", "layout": "accordion"}),
            json!({"id": "H1", "layout": "accordion"}),
        ] {
            let config: crate::tiling::TilingConfig =
                serde_json::from_value(json!({"displays": [rule]})).unwrap();
            for id in ["H1", "H2"] {
                let screens = crate::tiling::screens(&json!([
                    {"id": id, "name": "HISENSE", "primary": true,
                     "workArea": {"x": 0, "y": 0, "width": 1600, "height": 900}}
                ]));
                assert_eq!(
                    effective(&config, "", &screens, &known).layout_for(id, "HISENSE"),
                    crate::tiling::tree::Mode::Accordion,
                    "{rule} on {id}"
                );
            }
        }
    }

    #[test]
    fn quitting_without_placements_needs_no_permission_and_stops_placement() {
        let manager = Manager::new(|| Observation {
            permission: false,
            ..observation()
        });
        manager.update(|state| {
            state.requested = true;
            true
        });
        assert_eq!(manager.exit(), Ok(()));
        assert_eq!(snapshot(&manager)["ownership"], "disabled");
        assert!(manager.recover(true).is_err());
    }

    struct Settling {
        windows: Arc<Mutex<Vec<crate::tiling::Observed>>>,
        applied: Arc<Mutex<Vec<crate::tiling::Move>>>,
        busy: bool,
    }

    impl crate::tiling::Desktop for Settling {
        fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
            Ok(self.windows.lock().unwrap().clone())
        }
        fn stale(&self) -> std::collections::BTreeSet<crate::tiling::WindowId> {
            if self.busy {
                self.windows.lock().unwrap().iter().map(|w| w.id).collect()
            } else {
                Default::default()
            }
        }
        fn focused(&self) -> Result<crate::tiling::WindowId, String> {
            Ok(1)
        }
        fn focus(&self, _: crate::tiling::WindowId) -> Result<(), String> {
            Ok(())
        }
        fn apply(&mut self, moves: &[crate::tiling::Move]) {
            self.applied.lock().unwrap().extend_from_slice(moves);
            if self.busy {
                return;
            }
            for m in moves {
                for w in self.windows.lock().unwrap().iter_mut() {
                    if w.id == m.id {
                        w.frame = m.frame;
                    }
                }
            }
        }
    }

    fn editor_at(x: i32) -> Arc<Mutex<Vec<crate::tiling::Observed>>> {
        Arc::new(Mutex::new(vec![crate::tiling::Observed {
            app_ids: Vec::new(),
            id: 1,
            bundle_id: None,
            app_name: "Editor".into(),
            traits: Default::default(),
            frame: crate::tiling::Rect {
                x,
                y: 5,
                width: 50,
                height: 50,
            },
        }]))
    }

    fn two_displays() -> Value {
        json!([
            {"id":"ext","name":"HISENSE","primary":true,
             "workArea":{"x":0,"y":0,"width":1000,"height":500}},
            {"id":"int","name":"Retina","primary":false,"builtIn":true,
             "workArea":{"x":1000,"y":0,"width":800,"height":500}}
        ])
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn overview_groups_the_manager_layout_and_lists_only_direct_switch_chords() {
        let manager = Manager::new(|| Observation {
            displays: two_displays(),
            ..observation()
        });
        *manager.tiler.lock().unwrap() =
            crate::tiling::Tiler::new(Box::new(Fake(Arc::new(Mutex::new(Vec::new())))));
        manager.update(|state| {
            state.requested = true;
            state.desks.config = serde_json::from_value(json!({
                "named": [
                    {"name": "Code", "display": "ext"},
                    {"name": "Mail", "display": "int"},
                    {"name": "Empty", "display": "ext"}
                ]
            }))
            .unwrap();
            state.desks.assign(1, "Code");
            true
        });
        let mut config = crate::tiling::TilingConfig::default();
        manager.tile(&mut config, || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({
                "shortcuts": {"direct": {
                    "Alt+1": "desk-send Code",
                    "Alt+2": "workspace-switch Code",
                    "Alt+3": "desk-send Empty",
                    "Alt+Shift+T": "choose-layout"
                }}
            })))
        });

        let data = manager.bar_overview();
        assert_eq!(data.layout_chord.as_deref(), Some("Alt+Shift+T"));
        let [external, internal] = data.displays.as_slice() else {
            panic!("expected two display groups, got {:?}", data.displays);
        };
        assert_eq!(
            (external.id.as_deref(), external.name.as_str()),
            (Some("ext"), "HISENSE")
        );
        assert_eq!(
            (internal.id.as_deref(), internal.name.as_str()),
            (Some("int"), "Retina")
        );
        let [code, empty] = external.workspaces.as_slice() else {
            panic!("expected both Workspaces on the external display");
        };
        assert_eq!(code.name, "Code");
        assert_eq!(code.chord.as_deref(), Some("Alt+2"));
        assert!(code.showing);
        assert_eq!(code.windows, 1);
        assert_eq!(empty.name, "Empty");
        assert!(!empty.showing);
        assert!(empty.chord.is_none());
        assert_eq!(empty.windows, 0);
        assert_eq!(internal.workspaces[0].name, "Mail");

        manager.update(|state| {
            state.set_displays(json!([]));
            true
        });
        let data = manager.bar_overview();
        let [unassigned] = data.displays.as_slice() else {
            panic!("expected a single unassigned group");
        };
        assert!(unassigned.id.is_none());
        assert_eq!(unassigned.name, "Unassigned");
        assert_eq!(unassigned.workspaces.len(), 3);
        assert!(unassigned.workspaces.iter().all(|row| !row.showing));
    }

    #[test]
    fn a_send_read_back_from_a_busy_app_is_not_undone() {
        let manager = Manager::new(|| Observation {
            displays: two_displays(),
            ..observation()
        });
        let applied = Arc::new(Mutex::new(Vec::new()));
        *manager.tiler.lock().unwrap() = crate::tiling::Tiler::new(Box::new(Settling {
            windows: editor_at(5),
            applied: applied.clone(),
            busy: true,
        }));
        manager.update(|state| {
            state.requested = true;
            true
        });
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("7"), false)
            .unwrap();
        let applied = applied.lock().unwrap();
        assert_eq!(applied.len(), 1, "the send must not be undone");
        assert_eq!(applied[0].frame.x, 1005);
    }

    #[test]
    fn explicit_recovery_restores_onto_the_displays_connected_now() {
        let displays = Arc::new(Mutex::new(two_displays()));
        let observed = displays.clone();
        let manager = Manager::new(move || Observation {
            displays: observed.lock().unwrap().clone(),
            ..observation()
        });
        let applied = Arc::new(Mutex::new(Vec::new()));
        *manager.tiler.lock().unwrap() = crate::tiling::Tiler::new(Box::new(Settling {
            windows: editor_at(1100),
            applied: applied.clone(),
            busy: false,
        }));
        manager.update(|state| {
            state.requested = true;
            true
        });
        manager.tile(&mut Default::default(), || Ok(Default::default()));
        manager.update(|state| {
            state.requested = false;
            true
        });
        *displays.lock().unwrap() = json!([two_displays()[0]]);
        manager.refresh();
        manager.recover(false).unwrap();
        let last = *applied.lock().unwrap().last().unwrap();
        assert_eq!((last.frame.x, last.frame.y), (0, 0));
    }

    #[test]
    fn quitting_an_unsupported_session_is_silent() {
        let manager = Manager::new(|| Observation {
            supported: false,
            ..observation()
        });
        assert_eq!(manager.exit(), Ok(()));
    }

    #[test]
    fn ten_desk_switches_focus_same_app_windows_without_starting_recipes() {
        use crate::tiling::{Desktop, Move, Observed, Rect, Tiler, WindowId};

        struct SameApp {
            focused: Arc<Mutex<WindowId>>,
        }

        impl Desktop for SameApp {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok([(1, 10), (2, 120), (3, 1010)]
                    .into_iter()
                    .map(|(id, x)| Observed {
                        app_ids: Vec::new(),
                        id,
                        bundle_id: Some("test.editor".into()),
                        app_name: "Editor".into(),
                        traits: Default::default(),
                        frame: Rect {
                            x,
                            y: 20,
                            width: 100,
                            height: 100,
                        },
                    })
                    .collect())
            }

            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }

            fn focus(&self, id: WindowId) -> Result<(), String> {
                *self.focused.lock().unwrap() = id;
                Ok(())
            }

            fn apply(&mut self, moves: &[Move]) {
                assert!(
                    moves.is_empty(),
                    "focus-only commands must leave frames alone"
                );
            }
        }

        let manager = Manager::new(|| Observation {
            displays: json!([
                {"id":"ext","name":"HISENSE","primary":true,"appKitScreenIndex":0,
                 "workArea":{"x":0,"y":0,"width":1000,"height":800}},
                {"id":"int","name":"Retina","primary":false,"builtIn":true,"appKitScreenIndex":1,
                 "workArea":{"x":1000,"y":0,"width":800,"height":500}}
            ]),
            ..observation()
        });
        let focused = Arc::new(Mutex::new(2));
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(SameApp {
            focused: focused.clone(),
        }));
        let (tx, events) = std::sync::mpsc::channel();
        manager.events.set(tx).ok().unwrap();
        assert!(matches!(manager.hook_focus(), hooks::Sample::Off));
        manager.update(|state| {
            state.requested = true;
            true
        });
        manager
            .desk_command(DeskVerb::Switch, Some("7"), false)
            .unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Wake)));
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("2"), false)
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 2);

        for (desk, window) in [("1", 1), ("2", 2)].into_iter().cycle().take(10) {
            manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
                .unwrap();
            assert_eq!(*focused.lock().unwrap(), window);
            let state = snapshot(&manager);
            let active = state["desks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|entry| entry["active"] == true)
                .map(|entry| entry["name"].as_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(active, [desk, "7"]);
            assert_eq!(state["desks"][6]["appKitScreenIndex"], 1);
        }
        assert_eq!(manager.state.lock().unwrap().recipe_starts, 0);
        let focus = manager.hook_focus().focused().unwrap();
        assert_eq!(focus.desk, "2");
        assert_eq!(focus.window, Some(2));
        assert_eq!(focus.app, "Editor");
        assert_eq!(focus.bundle_id, "test.editor");
        assert!(
            manager
                .desk_command(DeskVerb::Switch, Some("Absent"), false)
                .is_err()
        );
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "2");
    }

    #[test]
    fn desk_sends_tile_the_destination_tree_and_keep_or_follow_the_selection() {
        use crate::tiling::{Desktop, Move, Observed, Rect, Tiler, WindowId};

        struct Desk {
            windows: Arc<Mutex<Vec<Observed>>>,
            focused: Arc<Mutex<WindowId>>,
        }

        impl Desktop for Desk {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.lock().unwrap().clone())
            }
            fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
                self.windows
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.frame)
                    .ok_or("Window closed.".into())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                *self.focused.lock().unwrap() = id;
                Ok(())
            }
            fn apply(&mut self, moves: &[Move]) {
                for m in moves {
                    for w in self.windows.lock().unwrap().iter_mut() {
                        if w.id == m.id {
                            w.frame = m.frame;
                        }
                    }
                }
            }
        }

        let windows = Arc::new(Mutex::new(
            [(1, 10), (2, 100), (3, 1100)]
                .into_iter()
                .map(|(id, x)| Observed {
                    app_ids: Vec::new(),
                    id,
                    bundle_id: None,
                    app_name: "Editor".into(),
                    traits: Default::default(),
                    frame: Rect {
                        x,
                        y: 5,
                        width: 50,
                        height: 50,
                    },
                })
                .collect::<Vec<_>>(),
        ));
        let focused = Arc::new(Mutex::new(1));
        let manager = Manager::new(|| Observation {
            displays: two_displays(),
            ..observation()
        });
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(Desk {
            windows: windows.clone(),
            focused: focused.clone(),
        }));
        manager.update(|state| {
            state.requested = true;
            true
        });
        let no_gaps =
            || crate::tiling::TilingConfig::from_namespace(Some(&json!({"inner": 0, "outer": 0})));
        manager.tile(&mut Default::default(), no_gaps);
        let frame = |id: WindowId| {
            windows
                .lock()
                .unwrap()
                .iter()
                .find(|w| w.id == id)
                .unwrap()
                .frame
        };
        let active = |manager: &Manager| {
            snapshot(manager)["desks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|desk| desk["active"] == true)
                .map(|desk| desk["name"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(frame(1).width, 500);
        assert_eq!(frame(3).width, 800);
        assert_eq!(snapshot(&manager)["tiledWindows"], 3);

        let sent = frame(1);
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 2);
        assert_eq!(active(&manager), ["1", "6"]);
        assert_eq!(frame(1), sent);
        assert_eq!((frame(2).x, frame(2).width), (0, 1000));
        assert_eq!(snapshot(&manager)["tiledWindows"], 2);

        manager
            .desk_command(DeskVerb::SendAndFollow, Some("6"), false)
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 2);
        assert_eq!((frame(3).x, frame(3).width), (1000, 400));
        assert_eq!((frame(2).x, frame(2).width), (1400, 400));

        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 1);
        assert_eq!(active(&manager), ["2", "6"]);
        assert_eq!((frame(1).x, frame(1).width), (0, 1000));

        manager
            .desk_action(DeskVerb::Send, Some("2"), true, |_| Ok(Some(3)))
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 1);
        assert_eq!(active(&manager), ["2", "6"]);
        assert_eq!(
            manager
                .state
                .lock()
                .unwrap()
                .desks
                .view(&crate::tiling::screens(&two_displays()))
                .members[&3],
            "2"
        );
        assert_eq!((frame(3).x, frame(3).width), (500, 500));
        manager
            .desk_action(DeskVerb::Switch, Some("6"), true, |_| Ok(None))
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 2);
        assert_eq!(active(&manager), ["2", "6"]);
        let before = frame(3);
        assert_eq!(
            manager.desk_action(DeskVerb::Send, Some("missing"), true, |_| Ok(Some(3))),
            Err("Unknown Workspace.".into())
        );
        assert_eq!(frame(3), before);
        let fallback = Rect {
            x: 1100,
            y: 30,
            width: 200,
            height: 300,
        };
        manager
            .bench_frame(
                |_| Ok(3),
                || {
                    windows
                        .lock()
                        .unwrap()
                        .iter_mut()
                        .find(|w| w.id == 3)
                        .unwrap()
                        .frame = fallback;
                    Ok(())
                },
            )
            .unwrap();
        for _ in 0..4 {
            manager.tile(&mut Default::default(), no_gaps);
        }
        assert_eq!(frame(3), fallback);
        assert_eq!(
            manager
                .state
                .lock()
                .unwrap()
                .desks
                .view(&crate::tiling::screens(&two_displays()))
                .members[&3],
            "2"
        );
        windows
            .lock()
            .unwrap()
            .iter_mut()
            .find(|w| w.id == 3)
            .unwrap()
            .frame
            .x += 30;
        for _ in 0..3 {
            manager.tile(&mut Default::default(), no_gaps);
        }
        assert_eq!(
            manager
                .state
                .lock()
                .unwrap()
                .desks
                .view(&crate::tiling::screens(&two_displays()))
                .members[&3],
            "6"
        );
        assert_eq!(manager.state.lock().unwrap().recipe_starts, 0);
    }

    #[test]
    fn bench_routes_require_active_unpaused_management() {
        let manager = Manager::new(observation);
        for (requested, paused, permission, conflict, supported, error) in [
            (false, false, true, None, true, "disabled"),
            (true, true, true, None, true, "Window management is paused."),
            (true, false, false, None, true, "permissionRequired"),
            (true, false, true, Some("Other tiler"), true, "conflict"),
            (true, false, true, None, false, "unsupported"),
        ] {
            manager.update(|state| {
                state.requested = requested;
                state.paused = paused;
                state.observation.permission = permission;
                state.conflict = conflict.map(str::to_owned);
                state.observation.supported = supported;
                true
            });
            assert_eq!(
                manager.desk_action(DeskVerb::Send, Some("1"), true, |_| panic!(
                    "must not read or identify a window"
                )),
                Err(error.into())
            );
        }
    }

    #[test]
    fn a_declined_focus_neither_undoes_a_switch_nor_selects_the_old_desk_again() {
        use crate::tiling::{Desktop, Move, Observed, Rect, Tiler, WindowId};

        struct Declining {
            focused: Arc<Mutex<WindowId>>,
            raised: Arc<Mutex<Vec<WindowId>>>,
        }

        impl Desktop for Declining {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok([(1, 10), (2, 400), (3, 700)]
                    .into_iter()
                    .map(|(id, x)| Observed {
                        app_ids: Vec::new(),
                        id,
                        bundle_id: None,
                        app_name: "Editor".into(),
                        traits: Default::default(),
                        frame: Rect {
                            x,
                            y: 5,
                            width: 50,
                            height: 50,
                        },
                    })
                    .collect())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                if id == 2 {
                    *self.focused.lock().unwrap() = 3;
                    return Err("The requested window did not receive focus.".into());
                }
                *self.focused.lock().unwrap() = id;
                Ok(())
            }
            fn raise(&self, id: WindowId) -> Result<(), String> {
                self.raised.lock().unwrap().push(id);
                Ok(())
            }
            fn apply(&mut self, moves: &[Move]) {
                assert!(moves.is_empty(), "desks here never move windows");
            }
        }

        let focused = Arc::new(Mutex::new(2));
        let raised = Arc::new(Mutex::new(Vec::new()));
        let manager = Manager::new(|| Observation {
            displays: two_displays(),
            ..observation()
        });
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(Declining {
            focused: focused.clone(),
            raised: raised.clone(),
        }));
        manager.update(|state| {
            state.requested = true;
            true
        });
        let first = || {
            snapshot(&manager)["desks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|desk| desk["active"] == true)
                .map(|desk| desk["name"].as_str().unwrap().to_owned())
        };
        manager.update(|state| {
            state.paused = true;
            true
        });
        manager.tile(&mut Default::default(), || Ok(Default::default()));
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 1);
        assert_eq!(*raised.lock().unwrap(), [3]);
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), 3);
        assert_eq!(first().as_deref(), Some("2"));
        manager.tile(&mut Default::default(), || Ok(Default::default()));
        assert_eq!(first().as_deref(), Some("2"));
    }

    #[test]
    fn a_window_sent_across_displays_reaches_its_tile_after_a_refused_resize() {
        use crate::tiling::{Desktop, Move, Observed, Rect, Tiler, WindowId};

        struct Crossing {
            windows: Arc<Mutex<Vec<Observed>>>,
            crossed: Arc<Mutex<bool>>,
        }

        impl Desktop for Crossing {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(self.windows.lock().unwrap().clone())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(1)
            }
            fn focus(&self, _: WindowId) -> Result<(), String> {
                Ok(())
            }
            fn apply(&mut self, moves: &[Move]) {
                for m in moves {
                    for w in self.windows.lock().unwrap().iter_mut() {
                        if w.id == m.id {
                            let crossing = (w.frame.x < 1000) != (m.frame.x < 1000);
                            let mut crossed = self.crossed.lock().unwrap();
                            if crossing {
                                *crossed = true;
                                w.frame.x = m.frame.x;
                                w.frame.y = m.frame.y;
                                w.frame.height = w.frame.height.min(500);
                            } else if std::mem::take(&mut *crossed) {
                            } else {
                                w.frame = m.frame;
                            }
                        }
                    }
                }
            }
        }

        let windows = Arc::new(Mutex::new(vec![Observed {
            app_ids: Vec::new(),
            id: 1,
            bundle_id: None,
            app_name: "TextEdit".into(),
            traits: Default::default(),
            frame: Rect {
                x: 10,
                y: 10,
                width: 600,
                height: 480,
            },
        }]));
        let manager = Manager::new(|| Observation {
            displays: two_displays(),
            ..observation()
        });
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(Crossing {
            windows: windows.clone(),
            crossed: Default::default(),
        }));
        manager.update(|state| {
            state.requested = true;
            true
        });
        let no_gaps =
            || crate::tiling::TilingConfig::from_namespace(Some(&json!({"inner": 0, "outer": 0})));
        let mut config = Default::default();
        manager.tile(&mut config, no_gaps);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("7"), false)
            .unwrap();
        for _ in 0..4 {
            manager.tile(&mut config, no_gaps);
        }
        let frame = windows.lock().unwrap()[0].frame;
        assert_eq!(
            (frame.x, frame.y, frame.width, frame.height),
            (1000, 0, 800, 500)
        );
    }

    #[test]
    fn nested_recipes_notify_and_yield_until_the_last_reservation_finishes() {
        let manager = Arc::new(Manager::new(observation));
        manager.update(|state| {
            state.requested = true;
            true
        });
        let (ready, waiting) = std::sync::mpsc::channel();
        let watching = manager.clone();
        let waiter = std::thread::spawn(move || {
            let state = watching.state.lock().unwrap();
            let revision = state.revision;
            ready.send(()).unwrap();
            let (state, timeout) = watching
                .changed
                .wait_timeout_while(state, Duration::from_secs(2), |state| {
                    state.revision == revision
                })
                .unwrap();
            assert!(!timeout.timed_out());
            assert_eq!(state.ownership(), Ownership::WorkspaceRecipe);
            assert_eq!(state.revision, revision + 1);
        });
        waiting.recv_timeout(Duration::from_secs(2)).unwrap();
        manager.recipe(true);
        waiter.join().unwrap();
        manager.recipe(true);
        assert_eq!(snapshot(&manager)["revision"], 2);
        manager.recipe(false);
        assert_eq!(snapshot(&manager)["ownership"], "workspaceRecipe");
        assert_eq!(snapshot(&manager)["revision"], 2);
        manager.recipe(false);
        assert_eq!(snapshot(&manager)["ownership"], "manager");
        assert_eq!(snapshot(&manager)["revision"], 3);
        manager.recipe(false);
        assert_eq!(snapshot(&manager)["revision"], 3);
    }

    struct IsolatedDesktopState {
        minimised: Option<std::collections::BTreeSet<crate::tiling::WindowId>>,
        windows: Vec<crate::tiling::Observed>,
        hidden_or_protected: std::collections::BTreeSet<crate::tiling::WindowId>,
        focused: Option<crate::tiling::WindowId>,
        raised: Vec<crate::tiling::WindowId>,
        closed: Vec<crate::tiling::WindowId>,
        topology: Topology,
        stale: std::collections::BTreeSet<crate::tiling::WindowId>,
        unavailable: std::collections::BTreeSet<crate::tiling::WindowId>,
        permission_lost: bool,
        fresh_snapshot: bool,
        refuse_parking: Option<(crate::tiling::WindowId, &'static [u32])>,
        written: Vec<crate::tiling::Move>,
        scans: usize,
        away: bool,
        motion: Motion,
    }

    #[derive(Default)]
    struct Motion {
        settles: bool,
        loses_permission_on_focus: bool,
        narrowest: Option<(crate::tiling::WindowId, i32)>,
        immovable: Option<crate::tiling::WindowId>,
        stage_manager: bool,
        stage_manager_reads: std::cell::Cell<usize>,
        unlisted: Option<crate::tiling::Observed>,
        hidden_apps: std::collections::BTreeSet<crate::tiling::WindowId>,
        resizes:
            std::collections::BTreeMap<crate::tiling::WindowId, std::collections::VecDeque<bool>>,
        tab: Option<(crate::tiling::WindowId, crate::tiling::isolation::Identity)>,
        tab_changes: Vec<crate::tiling::isolation::TabChange>,
    }

    struct IsolatedFake(Arc<Mutex<IsolatedDesktopState>>);

    impl IsolatedFake {
        fn app(window: &crate::tiling::Observed) -> i32 {
            window
                .bundle_id
                .iter()
                .flat_map(|id| id.bytes())
                .fold(1, |pid, byte| (pid * 31 + i32::from(byte)) % 1_000_003)
        }

        fn identity(
            id: crate::tiling::WindowId,
            bundle_id: &str,
        ) -> crate::tiling::isolation::Identity {
            crate::tiling::isolation::Identity {
                pid: 400 + (id as i32 / 100),
                started: (100, 200),
                bundle_id: bundle_id.to_owned(),
                identifier: format!("ax-win-{id}"),
                number: id as u32,
            }
        }
    }

    impl crate::tiling::Desktop for IsolatedFake {
        fn focused_unlisted(&self) -> Option<crate::tiling::Observed> {
            self.0.lock().unwrap().motion.unlisted.clone()
        }

        fn front_app_name(&self, bundle_id: &str) -> Option<String> {
            (bundle_id == "com.apple.finder").then(|| "Finder".into())
        }

        fn settle(&mut self) -> Result<bool, String> {
            Ok(self.0.lock().unwrap().motion.settles)
        }

        fn hiding(&self) -> crate::tiling::Hiding {
            match self.0.lock().unwrap().minimised {
                Some(_) => crate::tiling::Hiding::Minimise,
                None => crate::tiling::Hiding::Park,
            }
        }

        fn minimised(&self, id: crate::tiling::WindowId) -> Result<bool, String> {
            let state = self.0.lock().unwrap();
            Ok(state
                .minimised
                .as_ref()
                .is_some_and(|ids| ids.contains(&id)))
        }

        fn set_minimised(
            &mut self,
            id: crate::tiling::WindowId,
            minimise: bool,
        ) -> Result<(), String> {
            let mut state = self.0.lock().unwrap();
            let ids = state.minimised.as_mut().ok_or("Minimising is off.")?;
            if minimise {
                ids.insert(id);
            } else {
                ids.remove(&id);
            }
            Ok(())
        }

        fn away(&mut self) -> bool {
            self.0.lock().unwrap().away
        }

        fn stage_manager(&self) -> bool {
            let state = self.0.lock().unwrap();
            let reads = &state.motion.stage_manager_reads;
            reads.set(reads.get() + 1);
            state.motion.stage_manager
        }

        fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
            let mut state = self.0.lock().unwrap();
            state.scans += 1;
            if state.permission_lost {
                return Err("Accessibility permission required.".into());
            }
            Ok(state
                .windows
                .iter()
                .filter(|w| !state.hidden_or_protected.contains(&w.id))
                .cloned()
                .collect())
        }

        fn focused(&self) -> Result<crate::tiling::WindowId, String> {
            let state = self.0.lock().unwrap();
            if state.permission_lost {
                return Err("Accessibility permission required.".into());
            }
            state
                .focused
                .filter(|id| !state.hidden_or_protected.contains(id))
                .ok_or_else(|| "No eligible focused window.".into())
        }

        fn focus_owner(&self) -> Option<crate::tiling::FocusOwner> {
            let state = self.0.lock().unwrap();
            let window = state.windows.iter().find(|w| Some(w.id) == state.focused)?;
            Some(crate::tiling::FocusOwner {
                app: Self::app(window),
                window: Some(window.id),
            })
        }

        fn frontmost(
            &self,
            candidates: &[crate::tiling::WindowId],
        ) -> Option<crate::tiling::WindowId> {
            let state = self.0.lock().unwrap();
            state.focused.filter(|id| candidates.contains(id))
        }

        fn app_shown(&self, pid: i32) -> bool {
            let state = self.0.lock().unwrap();
            state
                .windows
                .iter()
                .any(|w| Self::app(w) == pid && !state.hidden_or_protected.contains(&w.id))
        }

        fn window_number(&self, id: crate::tiling::WindowId) -> Option<u32> {
            u32::try_from(id + 100).ok()
        }

        fn live_frame(&self, id: crate::tiling::WindowId) -> Result<crate::tiling::Rect, String> {
            let state = self.0.lock().unwrap();
            if state.hidden_or_protected.contains(&id) {
                return Err("Window is not eligible.".into());
            }
            state
                .windows
                .iter()
                .find(|w| w.id == id)
                .map(|w| w.frame)
                .ok_or_else(|| "Window closed.".into())
        }

        fn focus(&self, id: crate::tiling::WindowId) -> Result<(), String> {
            let mut state = self.0.lock().unwrap();
            state.focused = Some(id);
            if state.motion.loses_permission_on_focus {
                state.permission_lost = true;
                state.fresh_snapshot = false;
            }
            Ok(())
        }

        fn focus_desktop(&self) {
            self.0.lock().unwrap().focused = None;
        }

        fn raise(&self, id: crate::tiling::WindowId) -> Result<(), String> {
            self.0.lock().unwrap().raised.push(id);
            Ok(())
        }

        fn close(&self, id: crate::tiling::WindowId) -> Result<(), String> {
            let mut state = self.0.lock().unwrap();
            state.closed.push(id);
            state.windows.retain(|w| w.id != id);
            Ok(())
        }

        fn known_ids(&self) -> Option<std::collections::BTreeSet<crate::tiling::WindowId>> {
            Some(
                self.0
                    .lock()
                    .unwrap()
                    .windows
                    .iter()
                    .map(|w| w.id)
                    .collect(),
            )
        }

        fn stale(&self) -> std::collections::BTreeSet<crate::tiling::WindowId> {
            self.0.lock().unwrap().stale.clone()
        }

        fn isolation_topology(&self) -> Result<Topology, String> {
            Ok(self.0.lock().unwrap().topology.clone())
        }

        fn fresh_isolation_snapshot(&self) -> bool {
            self.0.lock().unwrap().fresh_snapshot
        }

        fn isolation_identity(
            &self,
            id: crate::tiling::WindowId,
        ) -> Result<crate::tiling::isolation::Identity, crate::tiling::isolation::IdentityError>
        {
            use crate::tiling::isolation::IdentityError;
            let state = self.0.lock().unwrap();
            if state.permission_lost {
                return Err(IdentityError::Read(
                    "Accessibility permission required.".into(),
                ));
            }
            if state.unavailable.contains(&id) {
                return Err(IdentityError::Window {
                    number: None,
                    reason: "Ambiguous or protected window identity.",
                });
            }
            let window = state
                .windows
                .iter()
                .find(|w| w.id == id && !state.hidden_or_protected.contains(&w.id))
                .ok_or_else(|| "Window unavailable.".to_owned())?;
            let bundle = window.bundle_id.as_deref().unwrap_or("org.nimble.App");
            Ok(Self::identity(id, bundle))
        }

        fn resolve_isolation(
            &mut self,
            key: &crate::tiling::isolation::Identity,
        ) -> Result<
            Option<(crate::tiling::WindowId, crate::tiling::Rect)>,
            crate::tiling::isolation::IdentityError,
        > {
            let mut state = self.0.lock().unwrap();
            let id = u64::from(key.number);
            if state
                .motion
                .resizes
                .get_mut(&id)
                .and_then(|steps| steps.pop_front())
                == Some(true)
                && let Some(window) = state.windows.iter_mut().find(|w| w.id == id)
            {
                window.frame.width -= 1;
            }
            if state.permission_lost {
                return Err(crate::tiling::isolation::IdentityError::Read(
                    "Accessibility permission required.".into(),
                ));
            }
            if state.unavailable.contains(&id) || state.hidden_or_protected.contains(&id) {
                return Err(key.refusal("Protected, stale or ambiguous identity."));
            }
            let tab = state.motion.tab.as_ref();
            let id = match tab.filter(|(_, tab)| tab == key) {
                Some((id, _)) => {
                    return Ok(state
                        .windows
                        .iter()
                        .find(|w| w.id == *id)
                        .map(|w| (w.id, w.frame)));
                }
                None if tab.is_some_and(|(changed, _)| *changed == id) => return Ok(None),
                None => id,
            };
            Ok(state.windows.iter().find(|w| w.id == id).and_then(|w| {
                let bundle = w.bundle_id.as_deref().unwrap_or("org.nimble.App");
                (Self::identity(id, bundle) == *key).then_some((id, w.frame))
            }))
        }

        fn resolve_for_recovery(
            &mut self,
            key: &crate::tiling::isolation::Identity,
        ) -> Result<
            Option<(crate::tiling::WindowId, crate::tiling::Rect)>,
            crate::tiling::isolation::IdentityError,
        > {
            let hidden = {
                let mut state = self.0.lock().unwrap();
                let id = u64::from(key.number);
                state.motion.hidden_apps.contains(&id) && state.hidden_or_protected.remove(&id)
            };
            let found = self.resolve_isolation(key);
            if hidden {
                let mut state = self.0.lock().unwrap();
                state.hidden_or_protected.insert(u64::from(key.number));
            }
            found
        }

        fn tab_changes(&self) -> Vec<crate::tiling::isolation::TabChange> {
            self.0.lock().unwrap().motion.tab_changes.clone()
        }

        fn tab_changes_saved(&mut self) {
            self.0.lock().unwrap().motion.tab_changes.clear();
        }

        fn isolation_window_visible(
            &self,
            identity: &crate::tiling::isolation::Identity,
            topology: &Topology,
        ) -> bool {
            let state = self.0.lock().unwrap();
            let id = u64::from(identity.number);
            !state.hidden_or_protected.contains(&id)
                && state
                    .windows
                    .iter()
                    .find(|window| window.id == id)
                    .is_some_and(|window| {
                        let (x, y) = window.frame.centre();
                        topology.iter().any(|(_, bounds)| bounds.contains(x, y))
                    })
        }

        fn apply(&mut self, moves: &[crate::tiling::Move]) {
            let mut state = self.0.lock().unwrap();
            for &movement in moves {
                state.written.push(movement);
                if state.motion.immovable == Some(movement.id) {
                    continue;
                }
                if state.refuse_parking.is_some_and(|(id, displays)| {
                    id == movement.id
                        && state.topology.iter().any(|(display, bounds)| {
                            displays.contains(display)
                                && movement.frame.y == bounds.y + bounds.height - 1
                        })
                }) {
                    continue;
                }
                let narrowest = state.motion.narrowest;
                if let Some(window) = state.windows.iter_mut().find(|w| w.id == movement.id) {
                    window.frame = movement.frame;
                    if let Some((_, width)) = narrowest.filter(|&(id, _)| id == movement.id) {
                        window.frame.width = window.frame.width.max(width);
                    }
                }
            }
        }
    }

    fn isolated_displays() -> Value {
        json!([
            {"id":"ext","name":"HISENSE","primary":true,"appKitScreenIndex":0,
             "workArea":{"x":0,"y":20,"width":1000,"height":760}},
            {"id":"int","name":"Retina","primary":false,"builtIn":true,"appKitScreenIndex":1,
             "workArea":{"x":1000,"y":20,"width":800,"height":480}}
        ])
    }

    fn isolated_topology() -> Topology {
        vec![
            (
                1,
                crate::tiling::Rect {
                    x: 0,
                    y: 0,
                    width: 1000,
                    height: 800,
                },
            ),
            (
                2,
                crate::tiling::Rect {
                    x: 1000,
                    y: 0,
                    width: 800,
                    height: 500,
                },
            ),
        ]
    }

    fn observed_win(
        id: crate::tiling::WindowId,
        bundle_id: &str,
        app_name: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> crate::tiling::Observed {
        crate::tiling::Observed {
            app_ids: Vec::new(),
            id,
            bundle_id: Some(bundle_id.into()),
            app_name: app_name.into(),
            traits: Default::default(),
            frame: crate::tiling::Rect {
                x,
                y,
                width,
                height,
            },
        }
    }

    fn isolated_manager(
        desktop: Arc<Mutex<IsolatedDesktopState>>,
        obs: Arc<Mutex<Observation>>,
        journal: std::path::PathBuf,
    ) -> Manager {
        let obs_reader = obs.clone();
        let manager = Manager::with_config(
            move || obs_reader.lock().unwrap().clone(),
            move || Ok(desks::Config::legacy()),
            Box::new(IsolatedFake(desktop)),
        );
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        manager
    }

    struct FocusJourney {
        desktop: Arc<Mutex<IsolatedDesktopState>>,
        observation: Arc<Mutex<Observation>>,
        manager: Manager,
        _dir: tempfile::TempDir,
    }

    impl FocusJourney {
        fn start() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
                minimised: None,
                windows: vec![
                    observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                    observed_win(2, "com.example.Browser", "Browser", 20, 40, 300, 300),
                    observed_win(3, "com.example.Browser", "Browser", 30, 40, 300, 300),
                ],
                hidden_or_protected: Default::default(),
                focused: Some(1),
                raised: Vec::new(),
                closed: Vec::new(),
                topology: isolated_topology(),
                stale: Default::default(),
                unavailable: Default::default(),
                permission_lost: false,
                fresh_snapshot: true,
                refuse_parking: None,
                written: Vec::new(),
                scans: 0,
                away: false,
                motion: Motion::default(),
            }));
            let observation = Arc::new(Mutex::new(Observation {
                displays: isolated_displays(),
                ..observation()
            }));
            let manager = isolated_manager(
                desktop.clone(),
                observation.clone(),
                dir.path().join("recovery.json"),
            );
            let journey = Self {
                desktop,
                observation,
                manager,
                _dir: dir,
            };
            journey.tick();
            journey.focus(2);
            journey
                .manager
                .desk_command(DeskVerb::Send, Some("2"), false)
                .unwrap();
            journey.focus(1);
            journey.wait_and_tick();
            assert_eq!(journey.workspace(), "1");
            assert!(journey.parked(2));
            journey
        }

        fn focus(&self, id: crate::tiling::WindowId) {
            self.desktop.lock().unwrap().focused = Some(id);
        }

        fn tick(&self) {
            self.manager
                .tile(&mut rider_config(false), || Ok(rider_config(false)));
        }

        fn wait_and_tick(&self) {
            std::thread::sleep(std::time::Duration::from_millis(520));
            self.tick();
        }

        fn change_displays(&self, displays: Value, topology: Topology) {
            self.observation.lock().unwrap().displays = displays;
            self.desktop.lock().unwrap().topology = topology;
            for _ in 0..3 {
                std::thread::sleep(std::time::Duration::from_millis(520));
                self.manager
                    .tick(true, &mut rider_config(false), || Ok(rider_config(false)));
            }
        }

        fn workspace(&self) -> String {
            self.manager.state.lock().unwrap().desks.focus().0.into()
        }

        fn parked(&self, id: crate::tiling::WindowId) -> bool {
            let state = self.manager.state.lock().unwrap();
            state.isolation.parked_frame(id).is_some()
        }
    }

    fn only_the_first_display() -> (Value, Topology) {
        (
            json!([isolated_displays()[0]]),
            isolated_topology()[..1].to_vec(),
        )
    }

    #[test]
    fn clicking_the_window_that_kept_focus_makes_its_workspace_current() {
        let journey = FocusJourney::start();
        let click = |at| {
            journey.manager.clicked(|| Some(at));
            journey.wait_and_tick();
        };
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("7"), false)
            .unwrap();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "7");
        assert_eq!(journey.desktop.lock().unwrap().focused, Some(1));

        click((1400, 200));
        assert_eq!(journey.workspace(), "7");
        click(frame_in(&journey.desktop, 1).centre());
        assert_eq!(journey.workspace(), "1");
        assert!(!journey.manager.click_back.clicked(|| unreachable!()));
    }

    impl FocusJourney {
        fn put(&self, id: crate::tiling::WindowId, frame: crate::tiling::Rect) {
            let mut desktop = self.desktop.lock().unwrap();
            let window = desktop.windows.iter_mut().find(|w| w.id == id).unwrap();
            window.frame = frame;
        }

        fn in_view(&self, id: crate::tiling::WindowId) -> bool {
            !crate::tiling::isolation::hidden(frame_in(&self.desktop, id), &isolated_topology())
        }

        fn switch(&self, desk: &str) {
            self.manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
                .unwrap();
            self.wait_and_tick();
        }
    }

    #[test]
    fn a_hidden_window_that_macos_puts_back_in_view_is_hidden_again_and_the_others_stay_hidden() {
        let journey = FocusJourney::start();
        journey.focus(3);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        let put_back = crate::tiling::Rect {
            x: 108,
            y: 85,
            width: 673,
            height: 439,
        };
        journey.put(2, put_back);
        for _ in 0..3 {
            journey.wait_and_tick();
            assert!(!journey.in_view(2));
            assert!(!journey.in_view(3));
            assert!(snapshot(&journey.manager)["workspaceFallbackReason"].is_null());
        }
        assert!(journey.in_view(1));
        assert_eq!(journey.workspace(), "1");

        journey.put(2, put_back);
        journey.switch("2");
        assert_eq!(journey.workspace(), "2");
        assert!(journey.in_view(2) && journey.in_view(3));
        assert!(!journey.in_view(1));
    }

    fn open_overlay_on_the_first_display(journey: &FocusJourney) {
        journey.desktop.lock().unwrap().windows.extend([
            observed_win(4, "com.example.Side", "Side", 1100, 60, 300, 300),
            observed_win(9, "com.example.Whispr", "OpenWhispr", 300, 300, 200, 80),
        ]);
        journey.wait_and_tick();
        journey.focus(4);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("6"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        assert!(journey.parked(2));
    }

    #[test]
    fn an_overlay_busy_as_focus_crosses_displays_follows_later_and_keeps_workspaces_hidden() {
        for noticed in [false, true] {
            let journey = FocusJourney::start();
            open_overlay_on_the_first_display(&journey);
            let written = {
                let mut desktop = journey.desktop.lock().unwrap();
                desktop.focused = Some(4);
                desktop.motion.immovable = Some(9);
                if noticed {
                    desktop.stale = [9].into();
                }
                desktop.written.len()
            };
            journey.wait_and_tick();
            assert!(journey.parked(2) && !journey.in_view(2));
            {
                let mut desktop = journey.desktop.lock().unwrap();
                let tried = desktop.written[written..].iter().any(|m| m.id == 9);
                assert_eq!(tried, !noticed);
                desktop.motion.immovable = None;
                desktop.stale.clear();
            }
            for _ in 0..3 {
                journey.wait_and_tick();
            }
            assert!(frame_in(&journey.desktop, 9).x >= 1000);
            assert!(journey.parked(2) && !journey.in_view(2));
        }
    }

    #[test]
    fn an_overlay_that_keeps_its_place_is_left_there_and_lets_workspaces_switch() {
        let journey = FocusJourney::start();
        open_overlay_on_the_first_display(&journey);
        journey.desktop.lock().unwrap().motion.immovable = Some(9);
        let tries = || {
            let desktop = journey.desktop.lock().unwrap();
            desktop.written.iter().filter(|m| m.id == 9).count()
        };
        journey.focus(4);
        for _ in 0..4 {
            journey.wait_and_tick();
        }
        let given_up = tries();
        journey.wait_and_tick();
        assert_eq!(tries(), given_up);
        assert!(journey.parked(2) && !journey.in_view(2));

        for (workspace, hidden) in [("7", 2), ("2", 1), ("7", 1), ("1", 2)] {
            journey.switch(workspace);
            journey.wait_and_tick();
            assert_eq!(journey.workspace(), workspace);
            assert!(
                journey.parked(hidden) && !journey.in_view(hidden),
                "{workspace}"
            );
        }
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated");
    }

    #[test]
    fn choosing_a_hidden_window_that_macos_put_back_in_view_goes_to_its_workspace() {
        let journey = FocusJourney::start();
        journey.put(2, frame_in(&journey.desktop, 1));
        journey.focus(2);
        journey.wait_and_tick();
        journey.manager.follow_focus();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        assert!(journey.in_view(2));
        assert!(!journey.in_view(1));
    }

    #[test]
    fn a_hidden_window_that_will_not_hide_again_brings_every_window_back() {
        let journey = FocusJourney::start();
        journey.put(2, frame_in(&journey.desktop, 1));
        journey.desktop.lock().unwrap().motion.immovable = Some(2);
        journey.wait_and_tick();
        assert!(journey.parked(2));
        for _ in 0..5 {
            journey.wait_and_tick();
        }
        assert!(!journey.parked(2));
        assert_eq!(
            snapshot(&journey.manager)["workspaceFallbackReason"],
            "Could not confirm the parked windows' current frames."
        );
    }

    #[test]
    fn an_empty_workspace_stays_in_view_while_stage_manager_shows_hidden_windows_as_thumbnails() {
        let journey = FocusJourney::start();
        journey.desktop.lock().unwrap().motion.stage_manager = true;
        journey.switch("4");
        let thumbnail = crate::tiling::Rect {
            x: 15,
            y: 346,
            width: 45,
            height: 107,
        };
        journey.put(3, thumbnail);
        journey.desktop.lock().unwrap().motion.immovable = Some(3);
        for _ in 0..7 {
            journey.wait_and_tick();
            journey.manager.follow_focus();
            assert_eq!(journey.workspace(), "4");
            assert!(journey.parked(1) && journey.parked(2) && journey.parked(3));
        }
        assert!(!journey.in_view(1));
        assert!(snapshot(&journey.manager)["workspaceFallbackReason"].is_null());
        let writes = journey.desktop.lock().unwrap().written.len();
        journey.wait_and_tick();
        assert_eq!(journey.desktop.lock().unwrap().written.len(), writes);

        journey.desktop.lock().unwrap().motion.immovable = None;
        journey.desktop.lock().unwrap().motion.stage_manager = false;
        journey.wait_and_tick();
        assert!(!journey.in_view(3));
        assert_eq!(journey.workspace(), "4");

        journey.desktop.lock().unwrap().motion.stage_manager = true;
        journey.put(3, thumbnail);
        journey.switch("1");
        assert_eq!(journey.workspace(), "1");
        assert!(journey.in_view(1) && !journey.in_view(2));
        assert_ne!(frame_in(&journey.desktop, 3), thumbnail);
    }

    #[test]
    fn a_full_size_window_that_will_not_hide_again_brings_every_window_back_with_stage_manager_on()
    {
        let journey = FocusJourney::start();
        journey.desktop.lock().unwrap().motion.stage_manager = true;
        journey.put(2, frame_in(&journey.desktop, 1));
        journey.desktop.lock().unwrap().motion.immovable = Some(2);
        for _ in 0..6 {
            journey.wait_and_tick();
        }
        assert!(!journey.parked(2));
        assert_eq!(
            snapshot(&journey.manager)["workspaceFallbackReason"],
            "Could not confirm the parked windows' current frames."
        );
    }

    #[test]
    fn a_thumbnail_that_grows_to_full_size_is_hidden_again() {
        let journey = FocusJourney::start();
        journey.desktop.lock().unwrap().motion.stage_manager = true;
        journey.switch("4");
        let thumbnail = crate::tiling::Rect {
            x: 15,
            y: 346,
            width: 45,
            height: 107,
        };
        for _ in 0..6 {
            journey.put(2, thumbnail);
            journey.put(3, thumbnail);
            journey.wait_and_tick();
        }
        assert_eq!(frame_in(&journey.desktop, 2), thumbnail);
        assert_eq!(frame_in(&journey.desktop, 3), thumbnail);
        let reads = |journey: &FocusJourney| {
            let state = journey.desktop.lock().unwrap();
            (state.scans, state.motion.stage_manager_reads.get())
        };
        let before = reads(&journey);
        journey.wait_and_tick();
        let after = reads(&journey);
        assert!(after.1 > before.1);
        assert!(after.1 - before.1 <= after.0 - before.0);

        journey.put(
            2,
            crate::tiling::Rect {
                x: 100,
                y: 100,
                width: 800,
                height: 600,
            },
        );
        journey.wait_and_tick();
        assert!(journey.parked(2) && !journey.in_view(2));
        assert_eq!(frame_in(&journey.desktop, 3), thumbnail);
    }

    #[test]
    fn back_returns_to_the_workspace_of_a_display_that_went_away() {
        let journey = FocusJourney::start();
        let run = |verb, target| journey.manager.desk_command(verb, target, false).unwrap();
        run(DeskVerb::Switch, Some("6"));
        journey.wait_and_tick();
        let (displays, topology) = only_the_first_display();
        journey.change_displays(displays, topology);
        assert_eq!(journey.workspace(), "1");
        run(DeskVerb::Back, None);
        assert_eq!(journey.workspace(), "6");
    }

    #[test]
    fn keys_act_on_the_display_left_after_the_one_stepped_onto_went_away() {
        let journey = FocusJourney::start();
        journey
            .manager
            .display_action(Toward::parse("next").unwrap(), false)
            .unwrap();
        journey.tick();
        assert!(
            journey
                .manager
                .tiler
                .lock()
                .unwrap()
                .key_display()
                .is_some()
        );
        let (displays, topology) = only_the_first_display();
        journey.change_displays(displays, topology);
        assert_ne!(
            journey
                .manager
                .desk_command(DeskVerb::MoveToDisplay, Some("here 3"), false),
            Err("No displays available.".into())
        );
        assert_eq!(journey.manager.tiler.lock().unwrap().key_display(), None);
    }

    #[test]
    fn the_focus_event_names_an_app_in_front_without_a_window() {
        let journey = FocusJourney::start();
        journey.observation.lock().unwrap().focused = Some("com.apple.finder".into());
        journey.desktop.lock().unwrap().focused = None;
        journey.manager.refresh();
        journey.tick();
        let state = journey.manager.state.lock().unwrap();
        let tiler = journey.manager.tiler.lock().unwrap();
        let hooks::Sample::Focused(focus) = Manager::hook_sample(&state, &tiler, None) else {
            panic!("expected a focus sample");
        };
        assert_eq!(
            (focus.app.as_str(), focus.bundle_id.as_str()),
            ("Finder", "com.apple.finder")
        );
    }

    #[test]
    fn an_app_cut_leaves_the_workspace_alone_while_paused() {
        let journey = FocusJourney::start();
        journey.manager.pause(true);
        journey.manager.switch_for_opens_on("2").unwrap();
        assert_eq!(journey.workspace(), "1");
        journey.manager.pause(false);
        journey.manager.switch_for_opens_on("2").unwrap();
        assert_eq!(journey.workspace(), "2");
    }

    #[test]
    fn window_and_display_commands_name_what_stops_window_management() {
        let journey = FocusJourney::start();
        let refusals = |change: fn(&mut State)| {
            journey.manager.update(|state| {
                state.requested = true;
                state.paused = false;
                state.conflict = None;
                state.recipes = 0;
                change(state);
                true
            });
            let snapshot = snapshot(&journey.manager);
            let explain =
                |result: Result<(), String>| endpoint::explain(&result.unwrap_err(), &snapshot);
            let next = Toward::parse("next").unwrap();
            [
                explain(
                    journey
                        .manager
                        .window_action(Action::Float, &rider_config(false)),
                ),
                explain(journey.manager.display_action(next, false)),
                explain(
                    journey
                        .manager
                        .desk_command(DeskVerb::MoveToDisplay, Some("next"), false),
                ),
            ]
        };
        for refusal in refusals(|state| state.conflict = Some("AeroSpace".into())) {
            assert!(refusal.contains("AeroSpace is running"), "{refusal}");
        }
        let refused = journey
            .manager
            .window_action(Action::Float, &rider_config(false));
        journey.manager.complete_command(refused, None);
        let shown = journey
            .manager
            .state
            .lock()
            .unwrap()
            .key_action_error
            .clone();
        assert!(shown.unwrap().contains("AeroSpace is running"));
        for refusal in refusals(|state| state.recipes = 1) {
            assert!(
                refusal.contains("A Bench is arranging windows"),
                "{refusal}"
            );
        }
        for refusal in refusals(|state| state.paused = true) {
            assert_eq!(refusal, "Turn on and resume window management first.");
        }
    }

    #[test]
    fn a_hidden_apps_window_waits_while_its_workspace_shows_and_returns_with_the_app() {
        let journey = FocusJourney::start();
        let switch = |desk| {
            journey
                .manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
        };
        let hide_apps = |ids: &[crate::tiling::WindowId]| {
            journey.desktop.lock().unwrap().hidden_or_protected = ids.iter().copied().collect();
        };
        journey.focus(3);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("3"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        assert!(journey.parked(2) && journey.parked(3));

        hide_apps(&[2]);
        journey.wait_and_tick();
        switch("2").unwrap();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        assert!(journey.parked(1) && journey.parked(3));
        assert!(frame_in(&journey.desktop, 2).x >= 999);
        assert!(frame_in(&journey.desktop, 3).x >= 999);

        switch("3").unwrap();
        assert!(journey.parked(1) && journey.parked(2) && !journey.parked(3));
        switch("2").unwrap();

        hide_apps(&[]);
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        assert!(!journey.parked(2));
        assert!(frame_in(&journey.desktop, 2).x < 999);
        assert!(journey.parked(1) && journey.parked(3));
    }

    #[test]
    fn an_app_that_stops_responding_leaves_only_its_own_windows_behind_on_a_switch() {
        let journey = FocusJourney::start();
        let switch = |desk| {
            journey
                .manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
        };
        let silence = |ids: &[crate::tiling::WindowId]| {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale = ids.iter().copied().collect();
            desktop.fresh_snapshot = false;
        };
        let answer = || {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale.clear();
            desktop.fresh_snapshot = true;
        };

        silence(&[]);
        switch("4").unwrap();
        assert!([1, 2, 3].iter().all(|&id| journey.parked(id)));
        answer();
        switch("1").unwrap();
        journey.wait_and_tick();

        silence(&[3]);
        let left = frame_in(&journey.desktop, 3);
        switch("2").unwrap();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        assert!(journey.parked(1) && !journey.parked(2) && !journey.parked(3));
        assert_eq!(frame_in(&journey.desktop, 3), left);
        answer();
        journey.wait_and_tick();
        assert!(journey.parked(3), "hidden once its app answered");

        silence(&[1]);
        switch("1").unwrap();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(1) && journey.parked(2) && !journey.parked(3));
        answer();
        journey.wait_and_tick();
        assert!(!journey.parked(1), "shown once its app answered");
        assert!(frame_in(&journey.desktop, 1).x < 999);
    }

    #[test]
    fn sending_a_window_whose_app_does_not_answer_keeps_other_workspaces_hidden() {
        let journey = FocusJourney::start();
        journey.focus(3);
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale.insert(3);
            desktop.fresh_snapshot = false;
        }
        assert_eq!(
            journey
                .manager
                .desk_command(DeskVerb::Send, Some("6"), false),
            Err("The window's app isn't responding. Try again when it does.".into())
        );
        journey.wait_and_tick();
        assert!(journey.parked(2));
        assert!(frame_in(&journey.desktop, 2).x >= 999);
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated");
    }

    #[test]
    fn a_window_too_wide_for_a_smaller_display_goes_there_and_hidden_windows_stay_hidden() {
        for hidden_first in [false, true] {
            let journey = FocusJourney::start();
            let command = |verb, desk| journey.manager.desk_command(verb, Some(desk), false);
            {
                let mut desktop = journey.desktop.lock().unwrap();
                desktop.motion.narrowest = Some((3, 900));
                desktop.windows.retain(|window| window.id != 1);
                desktop.focused = Some(3);
            }
            journey.wait_and_tick();
            assert_eq!(frame_in(&journey.desktop, 3).width, 1000);

            if hidden_first {
                command(DeskVerb::Send, "7").unwrap();
                journey.wait_and_tick();
                assert!(journey.parked(3));
                command(DeskVerb::Switch, "7").unwrap();
            } else {
                command(DeskVerb::Send, "6").unwrap();
            }
            journey.wait_and_tick();
            assert!(!journey.parked(3));
            let landed = frame_in(&journey.desktop, 3);
            assert_eq!((landed.x, landed.width), (1000, 900));
            assert!(journey.parked(2));
            assert!(frame_in(&journey.desktop, 2).x >= 999);
        }
    }

    #[test]
    fn quitting_brings_back_the_hidden_window_of_an_app_that_is_itself_hidden() {
        let journey = FocusJourney::start();
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.hidden_or_protected.insert(2);
            desktop.motion.hidden_apps.insert(2);
        }
        journey.wait_and_tick();
        assert!(journey.parked(2));
        assert_eq!(journey.manager.exit(), Ok(()));
        assert!(frame_in(&journey.desktop, 2).x < 999);
        assert!(!journey.parked(2));
        assert!(
            journey
                .desktop
                .lock()
                .unwrap()
                .hidden_or_protected
                .contains(&2)
        );
    }

    #[test]
    fn excluding_an_app_that_is_itself_hidden_lets_go_of_it_and_keeps_workspaces_working() {
        let journey = FocusJourney::start();
        let excluding = || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({
                "inner": 0,
                "outer": 0,
                "exclude": [{"bundleId": "com.example.Browser"}]
            })))
            .unwrap()
        };
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.hidden_or_protected = [2, 3].into();
            desktop.motion.hidden_apps = [2, 3].into();
        }
        journey.wait_and_tick();
        assert!(journey.parked(2));

        journey.manager.tile(&mut excluding(), || Ok(excluding()));
        let shown = snapshot(&journey.manager);
        assert_eq!(shown["pendingExclusionReleases"], json!([]));
        assert!(!journey.parked(2));
        assert!(frame_in(&journey.desktop, 2).x < 999);
        assert!(
            journey
                .manager
                .desk_command(DeskVerb::Switch, Some("3"), false)
                .is_ok()
        );
        assert_eq!(journey.workspace(), "3");
        assert!(journey.parked(1));
    }

    #[test]
    fn choosing_a_window_that_was_away_when_its_workspace_left_switches_back_to_it() {
        let journey = FocusJourney::start();
        let away = |ids: &[crate::tiling::WindowId]| {
            journey.desktop.lock().unwrap().hidden_or_protected = ids.iter().copied().collect();
        };
        away(&[1]);
        journey.focus(3);
        journey.wait_and_tick();
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        assert!(!journey.parked(1) && journey.parked(3));

        away(&[]);
        journey.focus(1);
        journey.tick();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(2));
        assert!(!journey.parked(1) && !journey.parked(3));
    }

    #[test]
    fn a_window_in_view_on_another_displays_workspace_needs_no_switch() {
        let journey = FocusJourney::start();
        journey.focus(3);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("6"), false)
            .unwrap();
        journey.wait_and_tick();
        let written = journey.desktop.lock().unwrap().written.len();
        journey.focus(1);
        journey.wait_and_tick();
        journey.focus(3);
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "6");
        assert!(!journey.parked(1) && !journey.parked(3) && journey.parked(2));
        assert_eq!(journey.desktop.lock().unwrap().written.len(), written);
    }

    #[test]
    fn quitting_while_a_bench_runs_brings_hidden_windows_back() {
        let journey = FocusJourney::start();
        journey.manager.recipe(true);
        journey.manager.refresh();
        assert!(frame_in(&journey.desktop, 2).x >= 999);
        assert_eq!(journey.manager.exit(), Ok(()));
        assert!(frame_in(&journey.desktop, 2).x < 999);
        assert!(!journey.parked(2));
    }

    #[test]
    fn nimbles_window_rejoins_the_workspace_showing_where_it_is() {
        let journey = FocusJourney::start();
        let member = || {
            let state = journey.manager.state.lock().unwrap();
            state.desks.member(3).map(str::to_owned)
        };
        let leave = || {
            let mut state = journey.manager.state.lock().unwrap();
            state.desks.assign(3, "2");
        };

        leave();
        let mut released = false;
        journey.manager.rejoin(103, || released = true);
        assert!(released);
        assert_eq!(member().as_deref(), Some("1"));
        journey.wait_and_tick();
        assert!(!journey.parked(3));

        leave();
        for window in &mut journey.desktop.lock().unwrap().windows {
            if window.id == 3 {
                window.frame.x = 1100;
            }
        }
        journey.manager.rejoin(103, || {});
        assert_eq!(member().as_deref(), Some("6"));

        journey.manager.rejoin(999, || released = false);
        assert!(!released);
    }

    #[test]
    fn moving_the_focused_workspace_to_another_display_shows_it_there() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                observed_win(2, "com.example.Notes", "Notes", 1010, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let config = |code: &str| -> desks::Config {
            serde_json::from_value(json!({"named": [
                {"name": "Code", "display": code},
                {"name": "Notes", "display": "int"},
                {"name": "Mail", "display": "ext"}
            ]}))
            .unwrap()
        };
        let current = Arc::new(Mutex::new(config("ext")));
        let read = current.clone();
        let manager = Manager::with_config(
            || Observation {
                displays: isolated_displays(),
                ..observation()
            },
            move || Ok(read.lock().unwrap().clone()),
            Box::new(IsolatedFake(desktop.clone())),
        );
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
            true
        });
        manager.refresh();
        let tick = || {
            std::thread::sleep(std::time::Duration::from_millis(520));
            manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        };
        tick();
        tick();
        let parked = |id| {
            let state = manager.state.lock().unwrap();
            state.isolation.parked_frame(id).is_some()
        };
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "Code");
        assert!(!parked(1) && !parked(2));

        *current.lock().unwrap() = config("int");
        manager.refresh();
        tick();
        tick();

        let state = manager.state.lock().unwrap();
        let screens = state.screens().to_vec();
        assert_eq!(state.desks.focus().0, "Code");
        let selected = state.desks.view(&screens).selected;
        assert_eq!(selected.get("int").map(String::as_str), Some("Code"));
        assert_eq!(selected.get("ext").map(String::as_str), Some("Mail"));
        let rows = state.desks.bar_rows(&screens);
        let row = |name: &str| rows.iter().find(|row| row.name == name).unwrap().clone();
        assert!(row("Code").showing && row("Code").focused);
        assert_eq!(row("Code").display_id.as_deref(), Some("int"));
        assert!(!row("Notes").showing);
        assert!(row("Mail").showing);
        drop(state);
        assert!(!parked(1), "Code's window shows on its new display");
        assert!(parked(2), "Notes' window is hidden");
    }

    #[test]
    fn unplugging_while_on_a_workspace_that_stays_hides_the_other_ones_windows() {
        for (with_window, mid_read) in [(true, false), (false, false), (true, true), (false, true)]
        {
            let dir = tempfile::tempdir().unwrap();
            let mut windows = vec![observed_win(
                1,
                "com.example.Mail",
                "Mail",
                10,
                40,
                300,
                300,
            )];
            if with_window {
                windows.push(observed_win(
                    2,
                    "com.example.Chat",
                    "Chat",
                    1010,
                    40,
                    300,
                    300,
                ));
            }
            let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
                minimised: None,
                windows,
                hidden_or_protected: Default::default(),
                focused: Some(1),
                raised: Vec::new(),
                closed: Vec::new(),
                topology: isolated_topology(),
                stale: Default::default(),
                unavailable: Default::default(),
                permission_lost: false,
                fresh_snapshot: true,
                refuse_parking: None,
                written: Vec::new(),
                scans: 0,
                away: false,
                motion: Motion::default(),
            }));
            let displays = Arc::new(Mutex::new(isolated_displays()));
            let (read, arriving) = (displays.clone(), desktop.clone());
            let saved = crate::runtime::known_displays::SavedDisplays::of(Some(&json!({
                "deskDisplays": {"top": "Retina"},
                "workspacesOnlyWhenConnected": ["top"],
            })));
            let config = desks::Config::parse(Some(&json!({"named": [
                {"name": "Mail"}, {"name": "Top", "label": "T"}
            ]})))
            .unwrap()
            .with_saved(&saved);
            let manager = Manager::with_config(
                move || {
                    let displays = read.lock().unwrap().clone();
                    let connected = displays.as_array().unwrap().len();
                    arriving.lock().unwrap().topology.truncate(connected);
                    Observation {
                        displays,
                        ..observation()
                    }
                },
                move || Ok(config.clone()),
                Box::new(IsolatedFake(desktop.clone())),
            );
            manager.update(|state| {
                state.requested = true;
                state.isolation = Isolation::open(Ok(dir.path().join("recovery.json")));
                true
            });
            manager.refresh();
            let tick = |refresh| {
                std::thread::sleep(std::time::Duration::from_millis(520));
                manager.tick(refresh, &mut rider_config(false), || {
                    Ok(rider_config(false))
                });
            };
            tick(false);
            tick(false);
            let current = || manager.state.lock().unwrap().desks.focus().0.to_owned();
            let parked = |id| {
                let state = manager.state.lock().unwrap();
                state.isolation.parked_frame(id).is_some()
            };
            manager
                .desk_command(DeskVerb::Switch, Some("Top"), false)
                .unwrap();
            assert_eq!(current(), "Top");
            assert!(!parked(1), "each display shows its own Workspace");

            {
                let first = displays.lock().unwrap()[0].clone();
                *displays.lock().unwrap() = json!([first]);
                let mut state = desktop.lock().unwrap();
                state.focused = if mid_read {
                    with_window.then_some(2)
                } else {
                    state.topology.truncate(1);
                    Some(1)
                };
            }
            tick(true);
            tick(true);
            tick(false);

            assert_eq!(
                current(),
                "Top",
                "with a window: {with_window}, mid-read: {mid_read}"
            );
            assert!(
                parked(1),
                "Mail's window hides, with a window: {with_window}, mid-read: {mid_read}"
            );
            assert!(!with_window || !parked(2));
            assert_eq!(
                desktop.lock().unwrap().focused,
                with_window.then_some(2),
                "with a window: {with_window}, mid-read: {mid_read}"
            );
        }
    }

    #[test]
    fn resuming_hides_the_other_workspaces_windows_again() {
        let journey = FocusJourney::start();
        journey.manager.pause(true);
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert!(!journey.parked(2));
        journey.manager.pause(false);
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(2));
        assert!(!journey.parked(1));
    }

    #[test]
    fn display_changes_leave_only_each_displays_own_workspace_in_view() {
        let journey = FocusJourney::start();
        journey.desktop.lock().unwrap().windows.push(observed_win(
            4,
            "com.example.Mail",
            "Mail",
            1010,
            40,
            300,
            300,
        ));
        journey.focus(4);
        journey.wait_and_tick();
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("6"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        assert!(!journey.parked(4));
        journey.desktop.lock().unwrap().raised.clear();
        assert_eq!(
            journey.manager.state.lock().unwrap().desks.member(4),
            Some("6")
        );

        let mut unplugged = isolated_displays();
        unplugged.as_array_mut().unwrap().truncate(1);
        journey.change_displays(unplugged, isolated_topology()[..1].to_vec());
        assert_eq!(journey.workspace(), "1");
        assert!(!journey.parked(1));
        assert!(journey.parked(2), "Workspace 2 stays hidden");
        assert!(
            journey.parked(4),
            "Workspace 6 waits hidden on this display"
        );

        journey.change_displays(isolated_displays(), isolated_topology());
        assert_eq!(journey.workspace(), "1");
        assert!(!journey.parked(1));
        assert!(journey.parked(2), "Workspace 2 stays hidden");
        assert!(!journey.parked(4), "Workspace 6 shows on its display again");
        assert!(frame_in(&journey.desktop, 4).x >= 1000);

        let mut smaller = isolated_displays();
        smaller[0]["workArea"]["height"] = json!(560);
        let mut topology = isolated_topology();
        topology[0].1.height = 600;
        journey.change_displays(smaller, topology);
        assert!(!journey.parked(1));
        assert!(journey.parked(2), "a new resolution hides Workspace 2 too");

        let desktop = journey.desktop.lock().unwrap();
        assert_eq!(desktop.focused, Some(1), "the focus stays");
        assert!(desktop.raised.is_empty());
    }

    #[test]
    fn hiding_again_after_a_display_change_takes_the_focus_off_a_hidden_window() {
        let journey = FocusJourney::start();
        journey.focus(2);
        let mut unplugged = isolated_displays();
        unplugged.as_array_mut().unwrap().truncate(1);
        journey.change_displays(unplugged, isolated_topology()[..1].to_vec());
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(2));
        assert_ne!(journey.desktop.lock().unwrap().focused, Some(2));
    }

    #[test]
    fn a_failure_to_hide_windows_again_keeps_the_current_workspace() {
        let journey = FocusJourney::start();
        journey.manager.pause(true);
        journey.wait_and_tick();
        journey.desktop.lock().unwrap().refuse_parking = Some((2, &[1, 2]));
        journey.manager.pause(false);
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert!(!journey.parked(2));
        assert_eq!(journey.workspace(), "1");
        assert!(journey.manager.state.lock().unwrap().tiling());
    }

    #[test]
    fn a_hidden_window_whose_tab_changes_returns_to_its_own_workspace() {
        let journey = FocusJourney::start();
        {
            let mut desktop = journey.desktop.lock().unwrap();
            let before = IsolatedFake::identity(2, "com.example.Browser");
            let now = crate::tiling::isolation::Identity {
                number: 92,
                ..before.clone()
            };
            desktop.motion.tab = Some((2, now.clone()));
            desktop.motion.tab_changes = vec![(before, now)];
        }
        journey.tick();
        assert!(
            journey
                .desktop
                .lock()
                .unwrap()
                .motion
                .tab_changes
                .is_empty()
        );
        assert!(journey.parked(2));
        let saved = std::fs::read_to_string(journey._dir.path().join("recovery.json")).unwrap();
        assert!(saved.contains("\"number\":92") && !saved.contains("\"number\":2,"));
        assert_eq!(journey.workspace(), "1");

        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(!journey.parked(2) && journey.parked(1));
        assert!(frame_in(&journey.desktop, 2).x < 999);
    }

    #[test]
    fn hiding_again_waits_for_a_window_that_keeps_moving() {
        let journey = FocusJourney::start();
        journey.desktop.lock().unwrap().motion.settles = true;
        journey.manager.pause(true);
        journey.wait_and_tick();
        assert!(!journey.parked(2));
        let restless: std::collections::VecDeque<bool> = [true; 8].into();
        journey
            .desktop
            .lock()
            .unwrap()
            .motion
            .resizes
            .insert(2, restless);
        journey.manager.pause(false);
        journey.wait_and_tick();
        assert!(!journey.parked(2), "still moving");
        for _ in 0..4 {
            journey.wait_and_tick();
        }
        assert!(journey.parked(2));
        assert_eq!(journey.workspace(), "1");
        assert!(!journey.manager.state.lock().unwrap().recovery_pending());

        journey.manager.pause(true);
        journey.wait_and_tick();
        let restless: std::collections::VecDeque<bool> = [true; 400].into();
        journey
            .desktop
            .lock()
            .unwrap()
            .motion
            .resizes
            .insert(2, restless);
        journey.manager.pause(false);
        let left = || journey.desktop.lock().unwrap().motion.resizes[&2].len();
        for _ in 0..=REHIDE_TRIES {
            journey.tick();
        }
        let given_up = left();
        journey.tick();
        journey.tick();
        assert_eq!(left(), given_up, "stops trying");
        assert!(given_up > 0);
    }

    #[test]
    fn a_display_change_while_away_hides_other_workspaces_once_a_slow_app_answers() {
        let journey = FocusJourney::start();
        let tick = || {
            std::thread::sleep(std::time::Duration::from_millis(520));
            journey
                .manager
                .tick(true, &mut rider_config(false), || Ok(rider_config(false)));
        };
        journey.desktop.lock().unwrap().away = true;
        tick();
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.away = false;
            desktop.stale = [3].into();
            desktop.fresh_snapshot = false;
        }
        tick();
        let (displays, topology) = only_the_first_display();
        journey.observation.lock().unwrap().displays = displays;
        journey.desktop.lock().unwrap().topology = topology;
        for _ in 0..4 {
            tick();
        }
        assert!(!journey.parked(2), "still waiting for the slow app");
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale.clear();
            desktop.fresh_snapshot = true;
        }
        for _ in 0..4 {
            tick();
        }
        assert!(journey.parked(2));
        assert_eq!(journey.workspace(), "1");
    }

    fn hide_app_beside_another_hidden_workspace(journey: &FocusJourney) {
        journey.focus(3);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("3"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        assert!(journey.parked(2) && journey.parked(3));
        journey
            .desktop
            .lock()
            .unwrap()
            .hidden_or_protected
            .insert(2);
        journey.wait_and_tick();
    }

    #[track_caller]
    fn assert_still_hidden(journey: &FocusJourney, step: &str) {
        for id in [2, 3] {
            assert!(journey.parked(id), "{step}: window {id}");
        }
        assert!(frame_in(&journey.desktop, 3).x >= 999, "{step}");
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated", "{step}");
    }

    #[test]
    fn a_hidden_app_keeps_no_other_workspace_in_view_when_windows_come_back_and_hide_again() {
        let unplug = |journey: &FocusJourney| {
            let mut unplugged = isolated_displays();
            unplugged.as_array_mut().unwrap().truncate(1);
            journey.change_displays(unplugged, isolated_topology()[..1].to_vec());
        };
        let pause = |journey: &FocusJourney| {
            journey.manager.pause(true);
            journey.wait_and_tick();
            journey.manager.pause(false);
        };
        let reconfigure = |journey: &FocusJourney| {
            journey.manager.update(|state| {
                state.isolation.reset_gate();
                state.rehide = Rehide::Waiting;
                true
            });
        };
        type Step<'a> = (&'a str, &'a dyn Fn(&FocusJourney));
        let steps: [Step; 3] = [
            ("unplug", &unplug),
            ("pause", &pause),
            ("reconfigure", &reconfigure),
        ];
        for (step, act) in steps {
            for relocated in [false, true] {
                let journey = FocusJourney::start();
                hide_app_beside_another_hidden_workspace(&journey);
                act(&journey);
                journey.wait_and_tick();
                journey.wait_and_tick();
                assert_still_hidden(&journey, step);
                {
                    let mut desktop = journey.desktop.lock().unwrap();
                    if relocated {
                        let window = desktop.windows.iter_mut().find(|w| w.id == 2).unwrap();
                        (window.frame.x, window.frame.y) = (200, 100);
                    }
                    desktop.hidden_or_protected.clear();
                }
                journey.wait_and_tick();
                journey.wait_and_tick();
                assert_still_hidden(&journey, step);
                assert!(frame_in(&journey.desktop, 2).x >= 999, "{step}");
                journey
                    .manager
                    .desk_command(DeskVerb::Switch, Some("2"), false)
                    .unwrap();
                assert!(!journey.parked(2) && journey.parked(1) && journey.parked(3));
                assert!(frame_in(&journey.desktop, 2).x < 999, "{step}");
            }
        }
    }

    #[test]
    fn a_hidden_app_whose_workspace_shows_comes_back_there_after_the_displays_change() {
        let journey = FocusJourney::start();
        hide_app_beside_another_hidden_workspace(&journey);
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        let mut unplugged = isolated_displays();
        unplugged.as_array_mut().unwrap().truncate(1);
        journey.change_displays(unplugged, isolated_topology()[..1].to_vec());
        assert_eq!(journey.workspace(), "2");
        assert!(journey.parked(1) && journey.parked(2) && journey.parked(3));
        {
            let mut desktop = journey.desktop.lock().unwrap();
            let window = desktop.windows.iter_mut().find(|w| w.id == 2).unwrap();
            (window.frame.x, window.frame.y) = (200, 100);
            desktop.hidden_or_protected.clear();
        }
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert!(!journey.parked(2) && journey.parked(1) && journey.parked(3));
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated");
    }

    #[test]
    fn nimble_manages_windows_again_after_quitting_beside_a_window_it_could_not_reach() {
        let journey = FocusJourney::start();
        journey
            .desktop
            .lock()
            .unwrap()
            .hidden_or_protected
            .insert(2);
        journey.wait_and_tick();
        assert!(journey.manager.exit().is_err());
        assert!(frame_in(&journey.desktop, 2).x >= 999);

        let observation = journey.observation.clone();
        let next = Manager::with_config(
            move || observation.lock().unwrap().clone(),
            || Ok(desks::Config::legacy()),
            Box::new(IsolatedFake(journey.desktop.clone())),
        );
        next.update(|state| {
            state.isolation = Isolation::open(Ok(journey._dir.path().join("recovery.json")));
            true
        });
        next.manage_at_launch(false, Ok(true), true);
        let tick = || next.tile(&mut rider_config(false), || Ok(rider_config(false)));
        tick();
        tick();
        assert_eq!(snapshot(&next)["ownership"], "manager");
        assert_eq!(snapshot(&next)["deskMode"], "isolated");
        next.desk_command(DeskVerb::Switch, Some("3"), false)
            .unwrap();
        assert!(frame_in(&journey.desktop, 1).x >= 999);

        next.exit().unwrap_err();
        assert!(frame_in(&journey.desktop, 1).x < 999);
        assert_eq!(
            Isolation::open(Ok(journey._dir.path().join("recovery.json"))).count_for("2"),
            1,
            "the window stays recorded until Nimble can reach it"
        );
    }

    #[test]
    fn choosing_a_window_whose_app_does_not_answer_keeps_other_workspaces_hidden() {
        let journey = FocusJourney::start();
        journey.focus(3);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("3"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale.insert(2);
            desktop.focused = Some(2);
        }
        journey.manager.follow_choice();
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert!(journey.parked(3));
        assert!(frame_in(&journey.desktop, 3).x >= 999);
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated");

        journey.desktop.lock().unwrap().stale.clear();
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert!(journey.parked(3));
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated");
        journey.focus(1);
        journey.wait_and_tick();
        journey.desktop.lock().unwrap().focused = Some(2);
        journey.manager.follow_choice();
        assert_eq!(journey.workspace(), "2");
        assert!(!journey.parked(2) && journey.parked(1) && journey.parked(3));
        assert!(frame_in(&journey.desktop, 2).x < 999);
    }

    #[test]
    fn a_refused_choice_that_brings_windows_back_hides_them_again() {
        let journey = FocusJourney::start();
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale.insert(2);
            desktop.refuse_parking = Some((2, &[1, 2]));
            desktop.focused = Some(2);
        }
        journey.manager.follow_choice();
        assert!(journey.manager.state.lock().unwrap().recovery_pending());
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.stale.clear();
            desktop.refuse_parking = None;
        }
        journey.focus(1);
        for _ in 0..3 {
            journey.wait_and_tick();
        }
        assert!(journey.parked(2));
        assert_eq!(journey.workspace(), "1");
        assert!(frame_in(&journey.desktop, 2).x >= 999);
    }

    #[test]
    fn a_refused_choice_hides_the_window_it_showed_early_again() {
        let journey = FocusJourney::start();
        let topology = isolated_topology();
        {
            let mut state = journey.manager.state.lock().unwrap();
            let mut tiler = journey.manager.tiler.lock().unwrap();
            assert!(
                state
                    .isolation
                    .reveal_early(tiler.desktop(), 2, Some(&topology))
            );
            assert!(frame_in(&journey.desktop, 2).x < 999);
            assert!(!state.isolation.finish_reveal(tiler.desktop()));
        }
        assert!(journey.parked(2));
        assert!(frame_in(&journey.desktop, 2).x >= 999);
        journey.wait_and_tick();
        assert_eq!(snapshot(&journey.manager)["deskMode"], "isolated");
    }

    #[test]
    fn changing_a_tiling_setting_leaves_hidden_windows_hidden() {
        let journey = FocusJourney::start();
        let parked_at = frame_in(&journey.desktop, 2);
        let mut config = rider_config(false);
        journey
            .manager
            .tile(&mut config, || Ok(rider_config(false)));
        for change in [
            json!({"inner": 20}),
            json!({"inner": 0, "outer": 0, "pointer": {"focusFollows": true}}),
            json!({"inner": 0, "outer": 0, "animation": {"retile": true}}),
            json!({"inner": 0, "outer": 0,
                "rules": [{"bundleId": "com.example.Other", "manage": "float"}]}),
        ] {
            let next = crate::tiling::TilingConfig::from_namespace(Some(&change)).unwrap();
            assert_ne!(next, config);
            journey.desktop.lock().unwrap().written.clear();
            for _ in 0..2 {
                std::thread::sleep(std::time::Duration::from_millis(520));
                journey.manager.tile(&mut config, || Ok(next.clone()));
            }
            assert!(journey.parked(2), "{change}");
            assert_eq!(frame_in(&journey.desktop, 2), parked_at, "{change}");
            let desktop = journey.desktop.lock().unwrap();
            assert!(
                desktop.written.iter().all(|moved| moved.id != 2),
                "{change}"
            );
        }
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(!journey.parked(2));
        assert!(journey.parked(1));
    }

    #[test]
    fn a_command_counts_once_when_it_works_and_not_when_it_repeats_or_fails() {
        let journey = FocusJourney::start();
        let manager = &journey.manager;
        let desk = |name: &str| {
            let command =
                crate::tiling::actions::DeskCommand::from_args("workspace-switch", &[name]);
            manager.complete_desk_key(&command.unwrap());
        };
        let counted = crate::statistics::counted(|| {
            desk("3");
            desk("1");
            desk("missing");
            let next = Action::parse("next").unwrap();
            manager.complete_window_command(next, Ok(()), None, false);
            manager.complete_window_command(next, Ok(()), None, true);
            manager.complete_window_command(next, Ok(()), None, true);
            manager.complete_window_command(next, Err("No window.".into()), None, false);
            let snap = Action::parse("snap left").unwrap();
            manager.complete_window_command(snap, Ok(()), None, false);
            manager
                .set_bar_workspace_layout("1", Some(crate::tiling::tree::Mode::Accordion))
                .unwrap();
        });
        assert_eq!(
            counted,
            json!({
                "workspaceSwitch": 2,
                "windowFocusMove": 1,
                "snap": 1,
                "cli": 0,
                "layouts": ["accordion"],
            })
        );
    }

    #[test]
    fn turning_management_on_from_nimbles_own_window_leaves_the_focus_there() {
        let journey = FocusJourney::start();
        for on in [false, true] {
            journey.desktop.lock().unwrap().focused = None;
            journey.desktop.lock().unwrap().raised.clear();
            journey.manager.management(on).unwrap();
            journey.wait_and_tick();
            journey.wait_and_tick();
        }
        assert!(journey.parked(2));
        assert!(!journey.parked(1));
        let desktop = journey.desktop.lock().unwrap();
        assert_eq!(desktop.focused, None);
        assert!(desktop.raised.is_empty());
    }

    #[test]
    fn resuming_keeps_the_previous_workspace_for_workspace_back() {
        let journey = FocusJourney::start();
        let screens = journey.manager.state.lock().unwrap().screens().to_vec();
        let other = {
            let state = journey.manager.state.lock().unwrap();
            state
                .desks
                .view(&screens)
                .selected
                .into_values()
                .find(|desk| desk != "1")
        };
        assert!(other.is_some(), "the other display has a Workspace");
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("3"), false)
            .unwrap();
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        journey.manager.pause(true);
        journey.wait_and_tick();
        journey.wait_and_tick();
        journey.manager.pause(false);
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "1");
        journey
            .manager
            .desk_command(DeskVerb::Back, None, false)
            .unwrap();
        assert_eq!(journey.workspace(), "3");
    }

    #[test]
    fn a_toggled_workspace_key_goes_back_on_a_second_press() {
        let journey = FocusJourney::start();
        let press = |name| {
            journey
                .manager
                .key_desk_action(
                    &crate::tiling::actions::DeskCommand::parse(&format!(
                        "workspace-switch --toggle {name}"
                    ))
                    .unwrap(),
                )
                .unwrap();
        };
        press("3");
        assert_eq!(journey.workspace(), "3");
        press("1");
        assert_eq!(journey.workspace(), "1");
        press("1");
        assert_eq!(journey.workspace(), "3");
        press("3");
        assert_eq!(journey.workspace(), "1");
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(journey.workspace(), "1", "without --toggle it stays");
    }

    #[test]
    fn turning_management_back_on_hides_the_other_workspaces_windows_again() {
        let journey = FocusJourney::start();
        journey.manager.management(false).unwrap();
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert!(!journey.parked(2));
        journey.manager.management(true).unwrap();
        journey.wait_and_tick();
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(2));
        assert!(!journey.parked(1));
    }

    #[test]
    fn a_workspace_switch_reads_the_windows_once_and_the_next_tick_reuses_that_read() {
        let journey = FocusJourney::start();
        let scans = || journey.desktop.lock().unwrap().scans;
        for workspace in ["2", "1"] {
            journey
                .manager
                .desk_command(DeskVerb::Switch, Some(workspace), false)
                .unwrap();
            journey.wait_and_tick();
            journey.wait_and_tick();
        }
        journey.desktop.lock().unwrap().scans = 0;
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(journey.workspace(), "2");
        assert!(journey.parked(1));
        assert!(!journey.parked(2));
        assert_eq!(scans(), 1);
        journey.tick();
        assert_eq!(scans(), 1);
        assert_eq!(journey.workspace(), "2");
        journey.wait_and_tick();
        assert_eq!(scans(), 2);
        assert_eq!(journey.workspace(), "2");
        assert!(journey.parked(1));
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    type BarUpdates = Arc<Mutex<Vec<(String, Option<crate::tiling::WindowId>)>>>;

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn follow_bar(journey: &FocusJourney) -> BarUpdates {
        let updates = BarUpdates::default();
        let (seen, desktop) = (updates.clone(), journey.desktop.clone());
        let send = move |workspaces: crate::bar::Workspaces| {
            let current = workspaces.rows.iter().find(|row| row.focused).unwrap();
            let focused = desktop.lock().unwrap().focused;
            seen.lock().unwrap().push((current.name.clone(), focused));
        };
        assert!(journey.manager.bar_rows.send.set(Box::new(send)).is_ok());
        updates
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn the_bar_shows_the_new_workspace_before_its_window_takes_focus() {
        let journey = FocusJourney::start();
        let updates = follow_bar(&journey);
        journey.manager.show_in_bar();
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(journey.desktop.lock().unwrap().focused, Some(2));
        journey.manager.show_in_bar();
        assert_eq!(
            *updates.lock().unwrap(),
            [("1".to_owned(), Some(1)), ("2".to_owned(), Some(1))]
        );
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn the_bar_shows_the_new_workspace_before_any_window_moves() {
        let journey = FocusJourney::start();
        let updates = Arc::new(Mutex::new(Vec::new()));
        let (seen, desktop) = (updates.clone(), journey.desktop.clone());
        let send = move |workspaces: crate::bar::Workspaces| {
            let current = workspaces.rows.iter().find(|row| row.focused).unwrap();
            let moved = desktop.lock().unwrap().written.len();
            seen.lock().unwrap().push((current.name.clone(), moved));
        };
        assert!(journey.manager.bar_rows.send.set(Box::new(send)).is_ok());
        journey.manager.show_in_bar();
        journey.desktop.lock().unwrap().written.clear();
        updates.lock().unwrap().clear();

        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();

        assert!(!journey.desktop.lock().unwrap().written.is_empty());
        assert_eq!(*updates.lock().unwrap(), [("2".to_owned(), 0)]);
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn a_bench_leaves_the_bars_workspaces_alone_and_refuses_a_switch_until_it_ends() {
        let journey = FocusJourney::start();
        let manager = &journey.manager;
        let updates = Arc::new(Mutex::new(Vec::new()));
        let seen = updates.clone();
        let send = move |workspaces: crate::bar::Workspaces| seen.lock().unwrap().push(workspaces);
        assert!(manager.bar_rows.send.set(Box::new(send)).is_ok());
        manager.show_in_bar();
        let overview = manager.bar_overview();
        assert!(!overview.displays.is_empty());

        manager.recipe(true);
        journey.wait_and_tick();
        manager.show_in_bar();
        let shown = updates.lock().unwrap().clone();
        assert_eq!(shown.len(), 1, "the bar was redrawn: {shown:?}");
        assert!(shown[0].managing && !shown[0].rows.is_empty());
        assert_eq!(manager.bar_overview(), overview);
        assert_eq!(
            editor::switch_workspace_on(manager, "2").unwrap_err(),
            "Wait for the Bench to finish."
        );
        assert_eq!(
            manager
                .set_bar_workspace_layout("1", Some(crate::tiling::tree::Mode::Accordion))
                .unwrap_err(),
            "Wait for the Bench to finish."
        );
        assert_eq!(journey.workspace(), "1");

        manager.recipe(false);
        journey.wait_and_tick();
        manager.show_in_bar();
        assert_eq!(updates.lock().unwrap().len(), 1);
        editor::switch_workspace_on(manager, "2").unwrap();
        assert_eq!(journey.workspace(), "2");
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn the_bar_shows_that_management_is_off_or_blocked_even_during_a_bench() {
        let journey = FocusJourney::start();
        let manager = &journey.manager;
        manager.recipe(true);
        assert!(manager.bar_workspaces().managing);
        let blocks: [fn(&mut State, bool); 3] = [
            |state, blocked| state.requested = !blocked,
            |state, blocked| state.conflict = blocked.then(|| "yabai".into()),
            |state, blocked| state.observation.permission = !blocked,
        ];
        for block in blocks {
            block(&mut manager.state.lock().unwrap(), true);
            assert_eq!(manager.bar_workspaces(), crate::bar::Workspaces::default());
            assert!(manager.bar_overview().displays.is_empty());
            block(&mut manager.state.lock().unwrap(), false);
        }
        assert!(manager.bar_workspaces().managing);
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn a_switch_updates_no_bar_while_none_shows() {
        let journey = FocusJourney::start();
        let updates = follow_bar(&journey);
        journey.manager.show_in_bar();
        journey.manager.bar_rows.forget();
        updates.lock().unwrap().clear();
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(updates.lock().unwrap().is_empty());
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn the_bar_goes_back_when_a_switch_fails_after_it_showed_the_new_workspace() {
        let journey = FocusJourney::start();
        let updates = follow_bar(&journey);
        journey.manager.show_in_bar();
        journey
            .desktop
            .lock()
            .unwrap()
            .motion
            .loses_permission_on_focus = true;
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap_err();
        assert_eq!(journey.workspace(), "1");
        let shown = updates.lock().unwrap();
        let names: Vec<_> = shown.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["1", "2", "1"]);
    }

    #[test]
    fn nothing_moves_while_the_screen_is_locked_or_the_display_sleeps() {
        let journey = FocusJourney::start();
        journey.wait_and_tick();
        let displays = journey
            .manager
            .state
            .lock()
            .unwrap()
            .observation
            .displays
            .clone();
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.away = true;
            desktop.hidden_or_protected = [1, 2, 3].into();
            desktop.written.clear();
            desktop.scans = 0;
        }
        *journey.manager.observe.lock().unwrap() = Box::new(|| Observation {
            displays: json!([]),
            ..observation()
        });
        journey.manager.refresh();
        journey.wait_and_tick();
        assert_eq!(journey.desktop.lock().unwrap().scans, 0);
        assert!(journey.desktop.lock().unwrap().written.is_empty());
        assert_eq!(
            journey.manager.state.lock().unwrap().observation.displays,
            displays
        );
        let back = displays.clone();
        *journey.manager.observe.lock().unwrap() = Box::new(move || Observation {
            displays: back.clone(),
            ..observation()
        });
        {
            let mut desktop = journey.desktop.lock().unwrap();
            desktop.away = false;
            desktop.hidden_or_protected.clear();
        }
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(2));
        assert!(!journey.parked(1));
        assert!(!journey.parked(3));
    }

    #[test]
    fn a_window_closed_in_a_hidden_workspace_leaves_no_gap_there() {
        let journey = FocusJourney::start();
        journey.focus(3);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        journey.focus(1);
        journey.wait_and_tick();
        assert!(journey.parked(2) && journey.parked(3));
        journey
            .desktop
            .lock()
            .unwrap()
            .windows
            .retain(|w| w.id != 2);
        journey.wait_and_tick();
        assert!(!journey.parked(2));
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        journey.wait_and_tick();
        journey.wait_and_tick();
        let alone = journey.desktop.lock().unwrap().windows[1].clone();
        assert_eq!(alone.id, 3);
        assert_eq!(alone.frame.width, 1000);
    }

    #[test]
    fn choosing_a_hidden_window_in_mission_control_switches_to_its_workspace() {
        let journey = FocusJourney::start();
        journey.focus(2);
        journey.tick();
        assert_eq!(journey.workspace(), "2");
        assert!(!journey.parked(2));
        assert!(journey.parked(1));
        assert_eq!(journey.desktop.lock().unwrap().focused, Some(2));

        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        journey.focus(1);
        journey.tick();
        assert_eq!(journey.workspace(), "1");
        assert!(journey.parked(2));
    }

    #[test]
    fn a_mission_control_choice_appears_first_and_is_never_hidden_again() {
        let journey = FocusJourney::start();
        let before = journey.desktop.lock().unwrap().written.len();
        journey.focus(2);
        assert!(journey.manager.follow_choice());
        assert_eq!(journey.workspace(), "2");
        assert!(!journey.parked(2));
        assert!(journey.parked(1));
        {
            let desktop = journey.desktop.lock().unwrap();
            let written = &desktop.written[before..];
            assert_eq!(written[0].id, 2);
            assert!(
                written
                    .iter()
                    .filter(|movement| movement.id == 2)
                    .all(|movement| !crate::tiling::isolation::hidden(
                        movement.frame,
                        &desktop.topology
                    ))
            );
        }
        journey.wait_and_tick();
        assert_eq!(journey.workspace(), "2");
        assert_eq!(journey.manager.state.lock().unwrap().tiling_error, None);
    }

    #[test]
    fn a_failed_switch_after_an_early_reveal_brings_every_window_back() {
        let journey = FocusJourney::start();
        journey.desktop.lock().unwrap().refuse_parking = Some((1, &[1, 2]));
        journey.focus(2);
        assert!(journey.manager.follow_choice());
        journey.desktop.lock().unwrap().refuse_parking = None;
        journey.tick();
        let desktop = journey.desktop.lock().unwrap();
        assert!(
            desktop
                .windows
                .iter()
                .all(|window| !crate::tiling::isolation::hidden(window.frame, &desktop.topology))
        );
    }

    #[test]
    fn choosing_another_window_of_the_same_app_switches_to_its_workspace() {
        let journey = FocusJourney::start();
        journey.focus(3);
        journey.tick();
        assert_eq!(journey.workspace(), "1");
        journey.focus(2);
        journey.tick();
        assert_eq!(journey.workspace(), "2");
    }

    #[test]
    fn closing_quitting_or_hiding_does_not_pull_you_to_another_workspace() {
        let closed = FocusJourney::start();
        closed.focus(3);
        closed.tick();
        closed.desktop.lock().unwrap().windows.retain(|w| w.id != 3);
        closed.focus(2);
        closed.tick();
        assert_eq!(closed.workspace(), "1");

        let quit = FocusJourney::start();
        quit.desktop.lock().unwrap().windows.retain(|w| w.id != 1);
        quit.focus(2);
        quit.tick();
        assert_eq!(quit.workspace(), "1");

        let hidden = FocusJourney::start();
        hidden.desktop.lock().unwrap().hidden_or_protected.insert(1);
        hidden.focus(2);
        hidden.tick();
        assert_eq!(hidden.workspace(), "1");
    }

    #[test]
    fn an_empty_workspace_stays_open_while_macos_keeps_the_old_window_focused() {
        let journey = FocusJourney::start();
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("3"), false)
            .unwrap();
        journey.wait_and_tick();
        journey.tick();
        assert_eq!(journey.workspace(), "3");
        journey.focus(2);
        journey.tick();
        assert_eq!(journey.workspace(), "2");
    }

    #[test]
    fn restoring_a_minimised_window_switches_to_its_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: Some(Default::default()),
            windows: vec![
                observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                observed_win(2, "com.example.Notes", "Notes", 20, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(2),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let observation = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(
            desktop.clone(),
            observation,
            dir.path().join("recovery.json"),
        );
        let mut config = rider_config(false);
        manager.tile(&mut config, || Ok(rider_config(false)));
        let minimised = || desktop.lock().unwrap().minimised.clone().unwrap();

        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        assert_eq!(minimised(), [2].into());
        manager.show_restored_window();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");

        {
            let mut state = desktop.lock().unwrap();
            state.minimised = Some(Default::default());
            state.focused = Some(2);
            let window = state.windows.iter_mut().find(|w| w.id == 2).unwrap();
            window.frame.x += 7;
        }
        manager.tile(&mut config, || Ok(rider_config(false)));
        manager.show_restored_window();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
        assert_eq!(desktop.lock().unwrap().focused, Some(2));
        assert_eq!(minimised(), [1].into());

        manager.recover(false).unwrap();
        assert!(minimised().is_empty());
    }

    #[test]
    fn a_window_back_from_the_taskbar_or_another_virtual_desktop_switches_to_its_workspace() {
        for (focus_lags, at_once) in [(false, false), (true, false), (false, true)] {
            let (desktop, manager, _dir) = minimising_manager(vec![
                observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                observed_win(2, "com.example.Notes", "Notes", 20, 40, 300, 300),
                observed_win(3, "com.example.Mail", "Mail", 30, 40, 300, 300),
            ]);
            let mut config = rider_config(false);
            let mut tick = || {
                manager.tile(&mut config, || Ok(rider_config(false)));
                manager.show_restored_window();
                manager.state.lock().unwrap().desks.focus().0.to_owned()
            };
            tick();
            manager
                .desk_command(DeskVerb::Send, Some("Post"), false)
                .unwrap();
            desktop.lock().unwrap().focused = Some(2);
            tick();
            desktop.lock().unwrap().hidden_or_protected = [2].into();
            desktop.lock().unwrap().focused = Some(3);
            tick();
            manager
                .desk_command(DeskVerb::Switch, Some("Post"), false)
                .unwrap();
            if !at_once {
                assert_eq!(tick(), "Post");
                assert_eq!(tick(), "Post");
            }
            assert_eq!(desktop.lock().unwrap().minimised, Some([3].into()));

            desktop.lock().unwrap().hidden_or_protected.clear();
            if focus_lags {
                desktop.lock().unwrap().focused = Some(1);
                assert_eq!(
                    tick(),
                    "Post",
                    "a window that only comes back takes nothing"
                );
            }
            desktop.lock().unwrap().focused = Some(2);
            assert_eq!(tick(), "1", "focus lags: {focus_lags}, at once: {at_once}");
            assert_eq!(desktop.lock().unwrap().focused, Some(2));
            assert_eq!(desktop.lock().unwrap().minimised, Some([1].into()));
            assert_eq!(tick(), "1");
        }
    }

    fn minimising_manager(
        windows: Vec<crate::tiling::Observed>,
    ) -> (Arc<Mutex<IsolatedDesktopState>>, Manager, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: Some(Default::default()),
            focused: windows.first().map(|window| window.id),
            windows,
            hidden_or_protected: Default::default(),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let observation = Observation {
            displays: isolated_displays(),
            ..observation()
        };
        let manager = Manager::with_config(
            move || observation.clone(),
            || {
                let mut config = desks::Config::legacy();
                config.named[1].id = "mail".into();
                config.named[1].name = "Post".into();
                Ok(config)
            },
            Box::new(IsolatedFake(desktop.clone())),
        );
        let journal = dir.path().join("recovery.json");
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        (desktop, manager, dir)
    }

    fn local_window(id: crate::tiling::WindowId, app: &str, x: i32) -> crate::tiling::Observed {
        crate::tiling::Observed {
            bundle_id: None,
            app_ids: vec![crate::runtime::action::AppId::DesktopId { id: app.into() }],
            ..observed_win(id, app, app, x, 40, 300, 300)
        }
    }

    #[test]
    fn a_bench_puts_its_windows_in_their_saved_order_and_leaves_the_others_in_place() {
        let (_desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
            local_window(3, "editor", 30),
            local_window(4, "music", 40),
        ]);
        let order = |desk: &str| -> Vec<_> {
            let tiler = manager.tiler.lock().unwrap();
            tiler
                .capture_order()
                .into_iter()
                .filter(|(_, member, _)| member == desk)
                .map(|(id, ..)| id)
                .collect()
        };
        assert_eq!(order("1"), [1, 2, 3, 4]);
        manager.order_bench("1", |_| vec![4, 3, 1]).unwrap();
        assert_eq!(order("1"), [4, 2, 3, 1]);
        manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        assert_eq!(order("1"), [4, 2, 3, 1]);

        manager
            .set_bench_layout("1", crate::tiling::tree::Mode::MainAndStack)
            .unwrap();
        manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        manager.order_bench("1", |_| vec![1, 2, 3, 4]).unwrap();
        manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        assert_eq!(order("1"), [1, 2, 3, 4]);

        for id in [3, 2] {
            manager.send_bench("mail", |_| Ok(id)).unwrap();
        }
        assert_eq!(order("Post"), [3, 2]);
        manager.order_bench("Post", |_| vec![2, 3]).unwrap();
        assert_eq!(order("Post"), [2, 3]);
        assert!(manager.order_bench("Gone", |_| vec![1]).is_err());
        manager.pause(true);
        assert_eq!(
            manager.order_bench("1", |_| vec![1, 4]),
            Err("Window management is paused.".into())
        );
    }

    #[test]
    fn a_local_app_cut_shows_the_workspace_of_the_window_nimble_minimised() {
        let app = |id: &str| crate::runtime::action::AppId::DesktopId { id: id.into() };
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
            local_window(3, "browser", 30),
        ]);
        let minimised = || desktop.lock().unwrap().minimised.clone().unwrap();
        let workspace = || manager.state.lock().unwrap().desks.focus().0.to_owned();
        manager.send_bench("mail", |_| Ok(2)).unwrap();
        manager.send_bench("mail", |_| Ok(3)).unwrap();
        assert_eq!((workspace(), minimised()), ("1".into(), [2, 3].into()));

        assert_eq!(
            manager.show_leader_app(&app("browser"), &[2]),
            Ok(DeskOutcome::Done)
        );
        assert_eq!((workspace(), minimised()), ("Post".into(), [1].into()));
        assert_eq!(desktop.lock().unwrap().focused, Some(2));

        assert_eq!(
            manager.show_leader_app(&app("terminal.desktop"), &[]),
            Ok(DeskOutcome::Done)
        );
        assert_eq!((workspace(), minimised()), ("1".into(), [2, 3].into()));
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
        assert_eq!(
            manager.show_leader_app(&app("editor"), &[]),
            Ok(DeskOutcome::OpenApp)
        );

        manager.state.lock().unwrap().paused = true;
        assert_eq!(
            manager.show_leader_app(&app("browser"), &[2]),
            Ok(DeskOutcome::OpenApp)
        );
        assert_eq!(workspace(), "1");
    }

    #[test]
    fn a_local_app_cut_shows_the_workspace_of_a_window_you_minimised() {
        let app = crate::runtime::action::AppId::DesktopId {
            id: "browser".into(),
        };
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
        ]);
        let workspace = || manager.state.lock().unwrap().desks.focus().0.to_owned();
        desktop.lock().unwrap().hidden_or_protected.insert(2);
        manager.refresh();
        assert_eq!(
            manager.show_leader_app(&app, &[2]),
            Ok(DeskOutcome::OpenApp)
        );
        manager
            .desk_command(DeskVerb::Switch, Some("mail"), false)
            .unwrap();
        assert_eq!(workspace(), "Post");
        assert_eq!(
            manager.hidden_windows(),
            HiddenWindows {
                minimised: [1].into(),
                elsewhere: [1, 2].into()
            }
        );
        assert_eq!(manager.show_leader_app(&app, &[2]), Ok(DeskOutcome::Done));
        assert_eq!(workspace(), "1");
    }

    #[test]
    fn a_bench_sends_a_window_that_moves_while_it_is_being_hidden() {
        for drift in [vec![true], vec![false, true], vec![true, true]] {
            let (desktop, manager, _dir) = minimising_manager(vec![
                local_window(1, "terminal", 10),
                local_window(2, "browser", 20),
                local_window(3, "editor", 30),
            ]);
            let minimised = || desktop.lock().unwrap().minimised.clone().unwrap();
            desktop.lock().unwrap().motion.settles = true;
            manager.send_bench("mail", |_| Ok(2)).unwrap();

            desktop
                .lock()
                .unwrap()
                .motion
                .resizes
                .insert(3, drift.clone().into());
            assert_eq!(
                manager.send_bench("mail", |_| Ok(3)),
                Ok(()),
                "moves {drift:?}"
            );
            assert_eq!(minimised(), [2, 3].into());

            desktop
                .lock()
                .unwrap()
                .motion
                .resizes
                .insert(1, drift.clone().into());
            assert_eq!(manager.select_bench("mail"), Ok(()), "moves {drift:?}");
            assert_eq!(minimised(), [1].into());
        }
    }

    #[test]
    fn a_workspace_command_waits_for_a_window_that_moves_while_it_is_being_hidden() {
        for drift in [vec![true], vec![false, true], vec![true, true]] {
            let (desktop, manager, _dir) = minimising_manager(vec![
                local_window(1, "terminal", 10),
                local_window(2, "browser", 20),
                local_window(3, "editor", 30),
            ]);
            let minimised = || desktop.lock().unwrap().minimised.clone().unwrap();
            let send = |window| {
                desktop.lock().unwrap().focused = Some(window);
                manager.desk_command(DeskVerb::Send, Some("mail"), false)
            };
            desktop.lock().unwrap().motion.settles = true;
            send(2).unwrap();

            desktop
                .lock()
                .unwrap()
                .motion
                .resizes
                .insert(3, drift.clone().into());
            assert_eq!(send(3), Ok(()), "moves {drift:?}");
            assert_eq!(minimised(), [2, 3].into());

            desktop
                .lock()
                .unwrap()
                .motion
                .resizes
                .insert(1, drift.clone().into());
            assert_eq!(
                manager.desk_command(DeskVerb::Switch, Some("mail"), false),
                Ok(()),
                "moves {drift:?}"
            );
            assert_eq!(minimised(), [1].into());
        }
    }

    #[test]
    fn a_workspace_command_that_gives_up_on_a_moving_window_leaves_the_others_hidden() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
            local_window(3, "editor", 30),
        ]);
        let minimised = || desktop.lock().unwrap().minimised.clone().unwrap();
        let send = |window| {
            desktop.lock().unwrap().focused = Some(window);
            manager.desk_command(DeskVerb::Send, Some("mail"), false)
        };
        desktop.lock().unwrap().motion.settles = true;
        send(2).unwrap();

        let restless: std::collections::VecDeque<bool> = [true; 40].into();
        desktop.lock().unwrap().motion.resizes.insert(3, restless);
        assert_eq!(send(3), Err("A window kept moving. Try again.".into()));
        manager.refresh();
        assert_eq!(minimised(), [2].into());
        assert!(!manager.state.lock().unwrap().recovery_pending());

        desktop.lock().unwrap().motion.resizes.clear();
        assert_eq!(send(3), Ok(()));
        assert_eq!(minimised(), [2, 3].into());
    }

    #[test]
    fn a_window_that_never_holds_still_leaves_hidden_workspaces_hidden() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
            local_window(3, "editor", 30),
        ]);
        let minimised = || desktop.lock().unwrap().minimised.clone().unwrap();
        desktop.lock().unwrap().motion.settles = true;
        manager.send_bench("mail", |_| Ok(2)).unwrap();

        let restless: std::collections::VecDeque<bool> = [true; 40].into();
        desktop.lock().unwrap().motion.resizes.insert(3, restless);
        assert_eq!(
            manager.send_bench("mail", |_| Ok(3)),
            Err(WINDOW_MOVING.into())
        );
        manager.refresh();
        assert_eq!(minimised(), [2].into());
        assert!(!manager.state.lock().unwrap().recovery_pending());

        desktop.lock().unwrap().motion.resizes.clear();
        manager.send_bench("mail", |_| Ok(3)).unwrap();
        assert_eq!(minimised(), [2, 3].into());
    }

    #[test]
    fn a_bench_asks_you_to_restore_a_window_you_minimised() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
        ]);
        {
            let mut desktop = desktop.lock().unwrap();
            desktop.hidden_or_protected.insert(2);
            desktop.minimised.as_mut().unwrap().insert(2);
        }
        assert_eq!(
            manager.send_bench("mail", |_| Ok(2)),
            Err(WINDOW_MINIMISED.into())
        );
    }

    fn hidden_on_the_first_display(desktop: &Arc<Mutex<IsolatedDesktopState>>, manager: &Manager) {
        desktop.lock().unwrap().motion.settles = true;
        manager.send_bench("mail", |_| Ok(2)).unwrap();
        assert!(
            desktop
                .lock()
                .unwrap()
                .minimised
                .as_ref()
                .unwrap()
                .contains(&2)
        );
    }

    #[test]
    fn a_bench_waits_to_move_a_hidden_window_to_another_display() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
        ]);
        hidden_on_the_first_display(&desktop, &manager);
        let moved_once = [true].into();
        desktop.lock().unwrap().motion.resizes.insert(1, moved_once);
        assert_eq!(manager.send_bench("6", |_| Ok(2)), Ok(()));
        assert!(frame_in(&desktop, 2).x >= 1000);
    }

    #[test]
    fn a_bench_says_when_it_could_not_move_a_window_back() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
        ]);
        hidden_on_the_first_display(&desktop, &manager);
        let looks = std::cell::Cell::new(0);
        let sent = manager.send_bench("6", |_| {
            looks.set(looks.get() + 1);
            if looks.get() == 2 {
                let restless = std::iter::repeat_n(true, 400).collect();
                desktop.lock().unwrap().motion.resizes.insert(2, restless);
            }
            Ok(2)
        });
        assert_eq!(
            sent,
            Err(format!(
                "{WINDOW_MOVING} Nimble could not put the window back in Workspace 'Post'. {WINDOW_MOVING}"
            ))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_bench_fills_and_shows_workspaces_through_the_gnome_extension() {
        use crate::{
            tiling::WindowId,
            wayland::fake::{Step, desktop, display, frame, window},
        };
        let dir = tempfile::tempdir().unwrap();
        let (fake, gnome) = desktop(vec![
            window(1, 40, "terminal"),
            window(2, 41, "browser"),
            window(3, 41, "editor"),
        ]);
        *fake.displays.lock().unwrap() = vec![
            display(0, frame(0, 0, 1000, 800)),
            display(1, frame(1000, 0, 800, 500)),
        ];
        *fake.focused.lock().unwrap() = 1;
        let observation = Observation {
            displays: isolated_displays(),
            ..observation()
        };
        let manager = Manager::with_config(
            move || observation.clone(),
            || {
                let mut config = desks::Config::legacy();
                config.named[1].id = "mail".into();
                config.named[1].name = "Post".into();
                Ok(config)
            },
            Box::new(gnome),
        );
        let journal = dir.path().join("recovery.json");
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        let send = |id: WindowId, desk: &str| {
            manager.send_bench(desk, |tiler| {
                tiler.identify(41, &crate::tiling::WindowHandle::new(id))
            })
        };
        let hidden = || -> Vec<_> {
            let windows = fake.windows.lock().unwrap();
            let hidden = windows.iter().filter(|w| w.minimised && w.hidden_by_nimble);
            hidden.map(|w| w.id).collect()
        };

        *fake.steps.lock().unwrap() = (1..=20)
            .map(|step| Step::Frame(2, frame(500, 20, 500 - step, 380)))
            .collect();
        assert_eq!(send(2, "mail"), Ok(()));
        assert_eq!(hidden(), [2]);

        *fake.redraw.lock().unwrap() = 12;
        fake.windows.lock().unwrap()[2].frame = frame(0, 0, 1000, 800);
        assert_eq!(send(3, "6"), Ok(()));
        assert_eq!(
            hidden(),
            [2],
            "a move across displays keeps Workspaces hidden"
        );
        assert!(fake.windows.lock().unwrap()[2].frame.x >= 1000);
        *fake.redraw.lock().unwrap() = 0;

        assert_eq!(manager.select_bench("mail"), Ok(()));
        assert_eq!(hidden(), [1]);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "Post");

        let looks = std::cell::Cell::new(0);
        let failed = manager.send_bench("mail", |tiler| {
            looks.set(looks.get() + 1);
            let found = tiler.identify(41, &crate::tiling::WindowHandle::new(3 as WindowId));
            if looks.get() == 2 {
                *fake.steps.lock().unwrap() = [Step::Fails].into();
                *fake.reads.lock().unwrap() = 0;
            }
            found
        });
        assert_eq!(failed, Err("GNOME Shell did not answer.".into()));
        assert_eq!(*fake.reads.lock().unwrap(), 1);
    }

    #[cfg(target_os = "linux")]
    fn wayland_manager(
        windows: Vec<crate::wayland::model::Window>,
    ) -> (
        Arc<crate::wayland::fake::Fake>,
        Arc<Mutex<Observation>>,
        Manager,
        tempfile::TempDir,
    ) {
        use crate::wayland::fake::{desktop, display, frame};
        let dir = tempfile::tempdir().unwrap();
        let (fake, desktop) = desktop(windows);
        *fake.displays.lock().unwrap() = vec![
            display(0, frame(0, 0, 1000, 800)),
            display(1, frame(1000, 0, 800, 500)),
        ];
        *fake.focused.lock().unwrap() = 1;
        let observation = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let seen = observation.clone();
        let manager = Manager::with_config(
            move || seen.lock().unwrap().clone(),
            || {
                let mut config = desks::Config::legacy();
                config.named[1].id = "mail".into();
                config.named[1].name = "Post".into();
                Ok(config)
            },
            Box::new(desktop),
        );
        let journal = dir.path().join("recovery.json");
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        (fake, observation, manager, dir)
    }

    #[cfg(target_os = "linux")]
    fn hidden_for_a_workspace(fake: &crate::wayland::fake::Fake) -> Vec<crate::tiling::WindowId> {
        let windows = fake.windows.lock().unwrap();
        let hidden = windows.iter().filter(|w| w.minimised && w.hidden_by_nimble);
        hidden.map(|w| w.id).collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_screen_window_hides_and_returns_with_its_workspace() {
        use crate::wayland::fake::{frame, window};
        let mut opened_full_screen = window(3, 42, "game");
        opened_full_screen.fullscreen = true;
        opened_full_screen.frame = frame(1000, 0, 800, 500);
        let (fake, _, manager, _dir) = wayland_manager(vec![
            window(1, 40, "terminal"),
            window(2, 41, "browser"),
            opened_full_screen,
        ]);
        let tick = || manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
        let switch = |desk: &str| {
            manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
                .unwrap();
            tick();
        };
        {
            let mut windows = fake.windows.lock().unwrap();
            windows[1].fullscreen = true;
            windows[1].frame = frame(0, 0, 1000, 800);
        }
        *fake.focused.lock().unwrap() = 2;
        tick();
        fake.moves.lock().unwrap().clear();

        switch("mail");
        assert_eq!(hidden_for_a_workspace(&fake), [1, 2]);
        switch("1");
        assert!(hidden_for_a_workspace(&fake).is_empty());
        assert_eq!(*fake.focused.lock().unwrap(), 2);
        let moved = |id| fake.moves.lock().unwrap().iter().any(|(at, _)| *at == id);
        assert!(!moved(2), "a full screen window keeps its place");

        let other = manager
            .state
            .lock()
            .unwrap()
            .desks
            .member(3)
            .unwrap()
            .to_owned();
        assert_ne!(other, "1", "the second display has its own Workspace");
        manager.refresh();
        assert!(!moved(3));

        switch("mail");
        fake.windows.lock().unwrap()[1].fullscreen = false;
        tick();
        assert_eq!(
            hidden_for_a_workspace(&fake),
            [1, 2],
            "it stays hidden when it leaves full screen"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn nimble_waits_while_no_display_is_connected() {
        use crate::wayland::fake::window;
        let (fake, observation, manager, _dir) =
            wayland_manager(vec![window(1, 40, "terminal"), window(2, 41, "browser")]);
        let config = || {
            crate::tiling::TilingConfig::from_namespace(Some(
                &json!({"rules": [{"title": "terminal", "manage": "float"}]}),
            ))
            .unwrap()
        };
        let tick = || manager.tile(&mut config(), || Ok(config()));
        tick();
        let displays = std::mem::take(&mut *fake.displays.lock().unwrap());
        let seen = std::mem::take(&mut observation.lock().unwrap().displays);
        manager.refresh();
        tick();

        *fake.displays.lock().unwrap() = displays;
        observation.lock().unwrap().displays = seen;
        manager.refresh();
        tick();
        assert_eq!(manager.state.lock().unwrap().tiling_error, None);
        assert_eq!(manager.state.lock().unwrap().desks.member(1), Some("1"));
    }

    #[test]
    fn hiding_again_leaves_the_focus_in_an_excluded_app() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "recorder", 10),
            local_window(2, "terminal", 400),
        ]);
        let config = || {
            crate::tiling::TilingConfig::from_namespace(Some(
                &json!({"exclude": [{"desktopId": "recorder"}]}),
            ))
            .unwrap()
        };
        let tick = || manager.tile(&mut config(), || Ok(config()));
        let focus = |id| {
            desktop.lock().unwrap().focused = Some(id);
            tick();
        };
        focus(1);
        focus(2);
        manager
            .desk_command(DeskVerb::Send, Some("mail"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("mail"), false)
            .unwrap();
        tick();
        focus(1);
        {
            let state = manager.state.lock().unwrap();
            assert!(state.desks.is_excluded(1));
            assert_eq!(state.desks.member(1), Some("1"));
            assert_eq!(state.desks.focus().0, "Post");
        }
        desktop.lock().unwrap().raised.clear();
        manager.update(|state| {
            state.rehide = Rehide::Waiting;
            true
        });
        tick();
        tick();
        assert_ne!(manager.state.lock().unwrap().rehide, Rehide::Waiting);
        let desktop = desktop.lock().unwrap();
        assert_eq!(desktop.focused, Some(1));
        assert!(desktop.raised.is_empty());
    }

    #[test]
    fn switching_to_an_empty_workspace_moves_focus_off_the_window_it_hid() {
        let (desktop, manager, _dir) = minimising_manager(vec![local_window(1, "terminal", 10)]);
        let workspace = || manager.state.lock().unwrap().desks.focus().0.to_owned();
        manager
            .desk_command(DeskVerb::Switch, Some("mail"), false)
            .unwrap();
        assert_eq!(workspace(), "Post");
        assert_eq!(
            desktop.lock().unwrap().minimised.clone().unwrap(),
            [1].into()
        );
        assert_eq!(desktop.lock().unwrap().focused, None);

        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(workspace(), "1");
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
    }

    #[test]
    fn opens_on_only_prepares_a_switch_to_another_known_workspace() {
        let (_desktop, manager, _dir) = minimising_manager(vec![local_window(1, "terminal", 10)]);
        assert!(manager.opens_on_elsewhere("mail"));
        assert!(!manager.opens_on_elsewhere("1"));
        assert!(!manager.opens_on_elsewhere("gone"));
        manager.state.lock().unwrap().requested = false;
        assert!(!manager.opens_on_elsewhere("mail"));
    }

    fn fixed_size_window(id: crate::tiling::WindowId, app: &str) -> crate::tiling::Observed {
        let mut window = local_window(id, app, 20);
        window.traits.fixed_size = true;
        window
    }

    fn tile_with(manager: &Manager, off: &[&str]) {
        let config = || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({
                "inner": 0,
                "outer": 0,
                "builtInExclusions": {"off": off}
            })))
            .unwrap()
        };
        manager.tile(&mut config(), || Ok(config()));
    }

    #[test]
    fn switching_a_built_in_exclusion_on_brings_its_hidden_window_back() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            fixed_size_window(2, "wizard"),
        ]);
        let hidden = || desktop.lock().unwrap().minimised.clone().unwrap();
        tile_with(&manager, &["fixed-size-windows"]);
        manager
            .desk_command(DeskVerb::Switch, Some("mail"), false)
            .unwrap();
        assert_eq!(hidden(), [1, 2].into());
        tile_with(&manager, &[]);
        assert_eq!(hidden(), [1].into());
        assert_eq!(
            manager.state.lock().unwrap().isolation.parked_ids(),
            [1].into()
        );
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("mail"), false)
            .unwrap();
        assert_eq!(hidden(), [1].into(), "it stays in view on every Workspace");
    }

    #[test]
    fn a_window_that_becomes_fixed_size_while_hidden_comes_back() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "wizard", 20),
        ]);
        let hidden = || desktop.lock().unwrap().minimised.clone().unwrap();
        tile_with(&manager, &[]);
        manager
            .desk_command(DeskVerb::Switch, Some("mail"), false)
            .unwrap();
        assert_eq!(hidden(), [1, 2].into());
        desktop
            .lock()
            .unwrap()
            .windows
            .iter_mut()
            .find(|window| window.id == 2)
            .unwrap()
            .traits
            .fixed_size = true;
        for _reread_notice_release in 0..3 {
            tile_with(&manager, &[]);
        }
        assert_eq!(hidden(), [1].into());
    }

    #[test]
    fn benches_place_built_in_excluded_windows() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            fixed_size_window(2, "wizard"),
        ]);
        tile_with(&manager, &[]);
        manager.send_bench("mail", |_| Ok(2)).unwrap();
        assert_eq!(
            manager.state.lock().unwrap().desks.member(2),
            Some("Post"),
            "the window joins the Bench's Workspace"
        );
        assert_eq!(
            desktop.lock().unwrap().minimised.clone().unwrap(),
            [].into(),
            "and stays in view"
        );
        let placed = std::cell::Cell::new(false);
        manager
            .bench_frame(
                |_| Ok(2),
                || {
                    placed.set(true);
                    Ok(())
                },
            )
            .unwrap();
        assert!(placed.get());
    }

    #[test]
    fn bench_and_opens_on_targets_find_a_workspace_by_id() {
        let (desktop, manager, _dir) = minimising_manager(vec![
            local_window(1, "terminal", 10),
            local_window(2, "browser", 20),
        ]);
        let workspace = || manager.state.lock().unwrap().desks.focus().0.to_owned();
        manager.send_bench("mail", |_| Ok(2)).unwrap();
        assert_eq!(
            desktop.lock().unwrap().minimised.clone().unwrap(),
            [2].into()
        );
        assert_eq!(manager.resolve_workspace("mail"), "Post");
        manager.switch_for_opens_on("mail").unwrap();
        assert_eq!(workspace(), "Post");
        manager.switch_for_opens_on("gone").unwrap();
        assert_eq!(workspace(), "Post");
        assert_eq!(
            manager.send_bench("gone", |_| Ok(2)),
            Err("Unknown Workspace.".into())
        );
    }

    #[test]
    fn opens_on_switches_to_a_known_workspace_and_otherwise_stays_put() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                observed_win(2, "com.microsoft.edgemac", "Edge", 20, 40, 300, 300),
                observed_win(3, "com.example.Notes", "Notes", 30, 40, 300, 300),
                observed_win(5, "com.example.Mail", "Mail", 1050, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let observation = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(
            desktop.clone(),
            observation,
            dir.path().join("recovery.json"),
        );
        let mut config = rider_config(false);
        let settings = || Ok(rider_config(false));
        manager.tile(&mut config, settings);

        manager.switch_for_opens_on("2").unwrap();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
        manager.switch_for_opens_on("gone").unwrap();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
        manager.state.lock().unwrap().requested = false;
        assert_eq!(manager.switch_for_opens_on("1"), Ok(()));
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
    }

    #[test]
    fn leader_app_reveals_and_focuses_the_parked_window_in_one_switch() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                observed_win(2, "com.microsoft.edgemac", "Edge", 20, 40, 300, 300),
                observed_win(3, "com.example.Notes", "Notes", 30, 40, 300, 300),
                observed_win(5, "com.example.Mail", "Mail", 1050, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let observation = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(
            desktop.clone(),
            observation,
            dir.path().join("recovery.json"),
        );
        let mut config = rider_config(false);
        let settings = || Ok(rider_config(false));
        manager.tile(&mut config, settings);

        desktop.lock().unwrap().fresh_snapshot = false;
        let changes = desktop.lock().unwrap().written.len();
        assert_eq!(
            manager.leader_app("com.example.Mail"),
            Ok(DeskOutcome::Done)
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(5));
        assert_eq!(desktop.lock().unwrap().written.len(), changes);
        desktop.lock().unwrap().fresh_snapshot = true;

        desktop.lock().unwrap().focused = Some(2);
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        desktop.lock().unwrap().focused = Some(3);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("2"), false)
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(3));
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert!(
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(2)
                .is_some()
        );

        desktop.lock().unwrap().focused = Some(2);
        assert_eq!(
            manager.leader_app("com.microsoft.EdgeMac"),
            Ok(DeskOutcome::Done)
        );
        assert_eq!(manager.state.lock().unwrap().desks.focus(), ("2", Some(2)));
        assert!(
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(2)
                .is_none()
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(2));

        assert_eq!(
            manager.leader_app("com.example.Terminal"),
            Ok(DeskOutcome::Done)
        );
        assert_eq!(manager.state.lock().unwrap().desks.focus(), ("1", Some(1)));

        let park = {
            let mut state = desktop.lock().unwrap();
            let browser = state
                .windows
                .iter_mut()
                .find(|window| window.id == 2)
                .unwrap();
            let park = browser.frame;
            browser.frame.x = 20;
            browser.frame.y = 60;
            park
        };
        assert_eq!(
            manager.leader_app("com.microsoft.edgemac"),
            Ok(DeskOutcome::Done)
        );
        assert_eq!(manager.state.lock().unwrap().desks.focus(), ("2", Some(2)));
        assert!(
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(2)
                .is_none()
        );
        manager.leader_app("com.example.Terminal").unwrap();
        assert_eq!(
            manager.leader_app("com.example.Closed"),
            Ok(DeskOutcome::OpenApp)
        );
        desktop.lock().unwrap().windows.push(observed_win(
            4,
            "com.microsoft.edgemac",
            "Edge",
            40,
            40,
            300,
            300,
        ));
        {
            let mut state = desktop.lock().unwrap();
            let browser = state
                .windows
                .iter_mut()
                .find(|window| window.id == 2)
                .unwrap();
            browser.frame.x = 20;
            browser.frame.y = 60;
        }
        assert_eq!(
            manager.leader_app("com.microsoft.edgemac"),
            Ok(DeskOutcome::Done)
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(4));
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");

        assert_eq!(
            desktop
                .lock()
                .unwrap()
                .windows
                .iter()
                .find(|window| window.id == 2)
                .unwrap()
                .frame,
            park
        );
        assert!(
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(2)
                .is_some()
        );
        desktop.lock().unwrap().hidden_or_protected.insert(2);
        assert_eq!(
            manager.leader_app("com.microsoft.edgemac"),
            Ok(DeskOutcome::Done)
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(4));
        assert!(
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(2)
                .is_some()
        );

        {
            let mut state = desktop.lock().unwrap();
            state.hidden_or_protected.remove(&2);
            state.unavailable.insert(2);
            let browser = state
                .windows
                .iter_mut()
                .find(|window| window.id == 2)
                .unwrap();
            browser.frame.x = 20;
            browser.frame.y = 60;
        }
        assert!(manager.leader_app("com.microsoft.edgemac").is_err());
        assert!(manager.state.lock().unwrap().isolation.needs_recovery());

        manager.state.lock().unwrap().paused = true;
        assert_eq!(
            manager.leader_app("com.microsoft.edgemac"),
            Ok(DeskOutcome::OpenApp)
        );
    }

    #[test]
    fn switching_layout_saves_window_positions_without_needing_to_quit() {
        let dir = tempfile::tempdir().unwrap();
        let layout = dir.path().join("tiling-layout.json");
        let journal = dir.path().join("desk-recovery.json");
        let original = vec![
            observed_win(1, "com.example.Editor", "Editor", 20, 50, 300, 300),
            observed_win(2, "com.example.Editor", "Editor", 320, 50, 300, 300),
        ];
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: original.clone(),
            hidden_or_protected: Default::default(),
            focused: None,
            raised: Vec::new(),
            closed: Vec::new(),
            topology: vec![isolated_topology()[0]],
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: json!([isolated_displays()[0]]),
            ..observation()
        }));
        let start = || {
            let manager = isolated_manager(desktop.clone(), obs.clone(), journal.clone());
            manager.tiler.lock().unwrap().restart =
                crate::tiling::restart::Restart::open(layout.clone());
            manager
        };

        let old = start();
        let mut config = rider_config(false);
        old.tile(&mut config, || Ok(rider_config(false)));
        let tiled = [frame_in(&desktop, 1), frame_in(&desktop, 2)];
        old.window_action(Action::Layout, &config).unwrap();
        let accordion = [frame_in(&desktop, 1), frame_in(&desktop, 2)];
        assert_ne!(tiled, accordion);
        assert!(layout.exists());
        assert!(desktop.lock().unwrap().focused.is_none());
        drop(old);

        desktop.lock().unwrap().windows = original;
        let new = start();
        new.tile(&mut config, || Ok(rider_config(false)));
        assert_eq!([frame_in(&desktop, 1), frame_in(&desktop, 2)], accordion);
    }

    #[test]
    fn quitting_keeps_visible_tiles_and_recovers_hidden_windows_before_restart() {
        let dir = tempfile::tempdir().unwrap();
        let layout = dir.path().join("tiling-layout.json");
        let journal = dir.path().join("desk-recovery.json");
        let first = observed_win(1, "com.example.Editor", "Editor", 20, 50, 300, 300);
        let second = observed_win(2, "com.example.Editor", "Editor", 320, 50, 300, 300);
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![first.clone(), second.clone()],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let start = || {
            let manager = isolated_manager(desktop.clone(), obs.clone(), journal.clone());
            manager.tiler.lock().unwrap().restart =
                crate::tiling::restart::Restart::open(layout.clone());
            manager
        };
        let old = start();
        let mut config = rider_config(false);
        old.tile(&mut config, || Ok(rider_config(false)));
        old.update(|state| {
            let screens = state.screens().to_vec();
            state.desks.assign(2, "2");
            state
                .desks
                .restore_selection(&screens, &[("int".into(), "7".into())].into(), "1");
            true
        });
        old.tile(&mut config, || Ok(rider_config(false)));
        let first_tile = frame_in(&desktop, 1);
        old.desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(
            old.state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(1)
                .is_some()
        );
        let second_tile = frame_in(&desktop, 2);
        assert_ne!(second_tile, second.frame);
        desktop.lock().unwrap().written.clear();

        old.exit().unwrap();
        assert_eq!(frame_in(&desktop, 1), first_tile);
        assert_eq!(frame_in(&desktop, 2), second_tile);
        assert!(
            desktop
                .lock()
                .unwrap()
                .written
                .iter()
                .all(|movement| movement.id == 1)
        );
        assert!(!old.state.lock().unwrap().isolation.has_entries());
        assert!(layout.exists());

        let new = start();
        new.tile(&mut config, || Ok(rider_config(false)));
        assert!(!layout.exists());
        let state = new.state.lock().unwrap();
        let screens = state.screens().to_vec();
        let view = state.desks.view(&screens);
        assert_eq!(view.members[&1], "1");
        assert_eq!(view.members[&2], "2");
        assert_eq!(view.selected["ext"], "2");
        assert_eq!(view.selected["int"], "7");
        assert_eq!(state.desks.focus().0, "2");
    }

    fn rider_config(float_rider: bool) -> crate::tiling::TilingConfig {
        let float = if float_rider {
            json!([{"bundleId": "com.jetbrains.rider"}])
        } else {
            json!([])
        };
        crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "float": float
        })))
        .unwrap()
    }

    fn frame_in(
        desktop: &Arc<Mutex<IsolatedDesktopState>>,
        id: crate::tiling::WindowId,
    ) -> crate::tiling::Rect {
        desktop
            .lock()
            .unwrap()
            .windows
            .iter()
            .find(|w| w.id == id)
            .unwrap()
            .frame
    }

    #[test]
    fn hidden_windows_stay_hidden_when_only_the_usable_area_changes() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
                observed_win(2, "com.jetbrains.rider", "Rider", 180, 110, 420, 300),
                observed_win(3, "com.example.Notes", "Notes", 30, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(3),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs.clone(), dir.path().join("recovery"));
        let mut config = rider_config(true);
        let settings = || Ok(rider_config(true));
        manager.tile(&mut config, settings);
        let floating = frame_in(&desktop, 2);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("2"), false)
            .unwrap();
        manager.tile(&mut config, settings);
        let hidden = [frame_in(&desktop, 1), frame_in(&desktop, 2)];
        assert!(hidden.iter().all(|frame| frame.x >= 999), "{hidden:?}");
        assert_eq!(frame_in(&desktop, 3).height, 760);

        desktop.lock().unwrap().written.clear();
        for height in [700, 720] {
            let mut displays = isolated_displays();
            displays[0]["workArea"]["height"] = json!(height);
            displays[0]["systemBottomInset"] = json!(780 - height);
            obs.lock().unwrap().displays = displays;
            manager.refresh();
            manager.tile(&mut config, settings);
            manager.tile(&mut config, settings);
            assert_eq!(frame_in(&desktop, 3).height, height);
        }
        let moved: Vec<_> = desktop
            .lock()
            .unwrap()
            .written
            .iter()
            .map(|m| m.id)
            .collect();
        assert!(moved.iter().all(|id| *id == 3), "{moved:?}");
        assert_eq!([frame_in(&desktop, 1), frame_in(&desktop, 2)], hidden);

        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        manager.tile(&mut config, settings);
        assert_eq!(frame_in(&desktop, 1).height, 720);
        assert_eq!(frame_in(&desktop, 2), floating);
        assert!(frame_in(&desktop, 3).x >= 999);

        let mut displays = obs.lock().unwrap().displays.clone();
        displays[1]["workArea"]["y"] = json!(120);
        obs.lock().unwrap().displays = displays;
        desktop.lock().unwrap().topology[1].1.y = 100;
        manager.refresh();
        assert!(frame_in(&desktop, 3).x < 999);
    }

    #[test]
    fn a_hidden_window_that_shifts_in_its_corner_blocks_no_moves() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(
                    1,
                    "com.creality.crealityprint",
                    "Creality",
                    10,
                    40,
                    300,
                    300,
                ),
                observed_win(2, "com.microsoft.edgemac", "Edge", 20, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(2),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: json!([isolated_displays()[0]]),
            ..observation()
        }));
        desktop.lock().unwrap().topology.truncate(1);
        let manager = isolated_manager(desktop.clone(), obs, dir.path().join("recovery"));
        let mut config = rider_config(false);
        let settings = || Ok(rider_config(false));
        manager.tile(&mut config, settings);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("2"), false)
            .unwrap();

        let shifted = {
            let mut state = desktop.lock().unwrap();
            let window = state.windows.iter_mut().find(|w| w.id == 1).unwrap();
            window.frame.y -= 12;
            window.frame.width += 20;
            window.frame
        };
        manager.tile(&mut config, settings);
        assert_eq!(frame_in(&desktop, 1), shifted);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("3"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 1), shifted);
        assert_eq!(frame_in(&desktop, 2).width, 1000);

        manager
            .desk_command(DeskVerb::SendAndFollow, Some("1"), false)
            .unwrap();
        manager.tile(&mut config, settings);
        assert_eq!(frame_in(&desktop, 1).width, 500);
        assert_eq!(frame_in(&desktop, 2).width, 500);
    }

    #[test]
    fn isolated_rider_rule_alt_x_empty_desk_duplicate_titles_and_rule_changes() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let rider_a_initial = crate::tiling::Rect {
            x: 120,
            y: 90,
            width: 420,
            height: 300,
        };
        let rider_b_initial = crate::tiling::Rect {
            x: 560,
            y: 130,
            width: 360,
            height: 260,
        };
        let overlay_initial = crate::tiling::Rect {
            x: 420,
            y: 700,
            width: 120,
            height: 40,
        };
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
                observed_win(2, "com.jetbrains.rider", "Rider", 120, 90, 420, 300),
                observed_win(3, "com.jetbrains.rider", "Rider", 560, 130, 360, 260),
                observed_win(4, "com.apple.Safari", "Safari", 40, 40, 300, 300),
                observed_win(5, "com.openwhispr.app", "OpenWhispr", 420, 700, 120, 40),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs.clone(), journal);
        let mut config = rider_config(true);
        let float_on = || Ok(rider_config(true));

        manager.tile(&mut config, float_on);
        assert_eq!(snapshot(&manager)["tiledWindows"], 2);
        assert_eq!(frame_in(&desktop, 2), rider_a_initial);
        assert_eq!(frame_in(&desktop, 3), rider_b_initial);

        desktop.lock().unwrap().focused = Some(4);
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        assert_eq!(snapshot(&manager)["deskMode"], "isolated");
        assert_eq!(snapshot(&manager)["tiledWindows"], 1);
        assert!(frame_in(&desktop, 4).x >= 999 || frame_in(&desktop, 4).y >= 799);

        let rider_a_moved = crate::tiling::Rect {
            x: 180,
            y: 110,
            width: 450,
            height: 320,
        };
        let rider_b_moved = crate::tiling::Rect {
            x: 520,
            y: 220,
            width: 340,
            height: 250,
        };
        for w in &mut desktop.lock().unwrap().windows {
            if w.id == 2 {
                w.frame = rider_a_moved;
            } else if w.id == 3 {
                w.frame = rider_b_moved;
            }
        }
        manager.tile(&mut config, float_on);

        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(snapshot(&manager)["deskMode"], "isolated");
        for id in [1, 2, 3] {
            let f = frame_in(&desktop, id);
            assert!(f.x >= 999 && f.y >= 799, "window {id} should park: {f:?}");
        }
        assert_eq!(
            frame_in(&desktop, 4),
            crate::tiling::Rect {
                x: 0,
                y: 20,
                width: 1000,
                height: 760
            }
        );
        assert_eq!(frame_in(&desktop, 5), overlay_initial);

        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 2), rider_a_moved);
        assert_eq!(frame_in(&desktop, 3), rider_b_moved);
        assert_eq!(snapshot(&manager)["tiledWindows"], 1);

        manager
            .desk_command(DeskVerb::Switch, Some("3"), false)
            .unwrap();
        assert_eq!(snapshot(&manager)["deskMode"], "isolated");
        for id in [1, 2, 3] {
            let f = frame_in(&desktop, id);
            assert!(
                f.x >= 999 && f.y >= 799,
                "window {id} should park on empty desk"
            );
        }
        assert_eq!(frame_in(&desktop, 5), overlay_initial);
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 2), rider_a_moved);
        assert_eq!(frame_in(&desktop, 3), rider_b_moved);

        desktop.lock().unwrap().focused = Some(1);
        manager.window_action(Action::Float, &config).unwrap();
        assert_eq!(snapshot(&manager)["tiledWindows"], 0);
        let ghostty_moved = crate::tiling::Rect {
            x: 40,
            y: 60,
            width: 380,
            height: 280,
        };
        desktop.lock().unwrap().windows[0].frame = ghostty_moved;
        manager.tile(&mut config, float_on);
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(frame_in(&desktop, 1).x >= 999);
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 1), ghostty_moved);
        assert_eq!(snapshot(&manager)["tiledWindows"], 0);

        desktop.lock().unwrap().focused = Some(1);
        manager.window_action(Action::Float, &config).unwrap();
        desktop.lock().unwrap().focused = Some(2);
        manager.window_action(Action::Float, &config).unwrap();
        assert_eq!(snapshot(&manager)["tiledWindows"], 2);
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(frame_in(&desktop, 2).x >= 999);
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 2).width, 500);
        desktop.lock().unwrap().focused = Some(2);
        manager.window_action(Action::Float, &config).unwrap();
        assert_eq!(frame_in(&desktop, 2), rider_a_moved);
        assert_eq!(snapshot(&manager)["tiledWindows"], 1);

        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(frame_in(&desktop, 2).x >= 999);
        manager.tile(&mut config, || Ok(rider_config(false)));
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert_eq!(snapshot(&manager)["tiledWindows"], 3);
        assert_eq!(
            frame_in(&desktop, 2).width + frame_in(&desktop, 3).width + frame_in(&desktop, 1).width,
            1000
        );
    }

    #[test]
    fn sticky_overlay_follows_and_close_others_stays_tiled_only() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
                observed_win(2, "com.apple.Safari", "Safari", 20, 40, 300, 300),
                observed_win(3, "com.jetbrains.rider", "Rider", 150, 120, 400, 300),
                observed_win(4, "com.apple.mail", "Mail", 1050, 40, 300, 300),
                observed_win(5, "com.openwhispr.app", "OpenWhispr", 400, 700, 120, 40),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));

        let iso_mgr = isolated_manager(desktop.clone(), obs, journal);
        let mut config = rider_config(true);
        let float_on = || Ok(rider_config(true));
        let overlay_on_ext = crate::tiling::Rect {
            x: 400,
            y: 700,
            width: 120,
            height: 40,
        };
        desktop.lock().unwrap().windows[4].frame = overlay_on_ext;
        desktop.lock().unwrap().focused = Some(1);
        iso_mgr.tile(&mut config, float_on);
        iso_mgr
            .desk_command(DeskVerb::Switch, Some("6"), false)
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(4));
        assert!(frame_in(&desktop, 5).x >= 1000 && frame_in(&desktop, 5).x < 1799);

        desktop.lock().unwrap().focused = Some(5);
        assert!(iso_mgr.window_action(Action::Float, &config).is_err());
        assert!(
            iso_mgr
                .desk_command(DeskVerb::Send, Some("1"), false)
                .is_err()
        );

        iso_mgr
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        desktop.lock().unwrap().focused = Some(3);
        assert!(iso_mgr.window_action(Action::CloseOthers, &config).is_err());
        desktop.lock().unwrap().focused = Some(1);
        iso_mgr.window_action(Action::CloseOthers, &config).unwrap();
        assert_eq!(desktop.lock().unwrap().closed, vec![2]);
        assert!(desktop.lock().unwrap().windows.iter().any(|w| w.id == 3));
        assert!(desktop.lock().unwrap().windows.iter().any(|w| w.id == 5));

        iso_mgr
            .desk_command(DeskVerb::Switch, Some("6"), false)
            .unwrap();
        assert!(frame_in(&desktop, 5).x >= 1000);
        iso_mgr.recover(true).unwrap();
        assert_eq!(frame_in(&desktop, 5), overlay_on_ext);
    }

    #[test]
    fn a_mirrored_display_is_skipped_by_name_while_the_other_display_still_hides() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
                observed_win(2, "com.apple.Safari", "Safari", 20, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: vec![isolated_topology()[0]],
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, journal);
        let mut config = rider_config(false);
        let float_off = || Ok(rider_config(false));
        manager.tile(&mut config, float_off);
        desktop.lock().unwrap().focused = Some(2);
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        assert!(frame_in(&desktop, 2).x >= 999 || frame_in(&desktop, 2).y >= 799);
        let status = snapshot(&manager);
        assert_eq!(status["workspaceMode"], "isolated");
        let reason = status["workspaceFallbackReason"].as_str().unwrap();
        assert!(reason.contains("Skipped Retina"), "{reason}");
        assert!(!reason.contains("HISENSE"), "{reason}");
    }

    #[test]
    fn a_bench_that_hides_the_focused_window_hands_focus_to_a_visible_one() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.example.BenchA", "BenchA", 10, 40, 300, 300),
                observed_win(2, "com.example.BenchB", "BenchB", 20, 60, 300, 300),
                observed_win(3, "com.apple.mail", "Mail", 1050, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, dir.path().join("recovery"));
        let mut config = rider_config(false);
        let mut tick = || manager.tile(&mut config, || Ok(rider_config(false)));
        tick();
        desktop.lock().unwrap().focused = Some(2);
        tick();
        let focused = || desktop.lock().unwrap().focused;
        let parked = |id| {
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(id)
                .is_some()
        };
        let current = || manager.state.lock().unwrap().desks.focus().0.to_owned();
        let finish = || {
            manager.refresh();
            manager.focus_visible_after_bench();
        };

        // Run or Reapply without a Landing Workspace: the Bench parks BenchB on hidden
        // Workspace 2 while it has focus.
        manager.send_bench("2", |_| Ok(2)).unwrap();
        assert!(parked(2));
        assert_eq!(
            focused(),
            Some(2),
            "sending a Bench window never moves focus"
        );
        finish();
        assert_eq!(focused(), Some(1));
        assert_eq!(current(), "1", "focus stays on the visible Workspace");
        assert!(parked(2));

        finish();
        assert_eq!(focused(), Some(1), "a visible focused window keeps focus");
        desktop.lock().unwrap().focused = Some(3);
        finish();
        assert_eq!(
            focused(),
            Some(3),
            "the selected Workspace on the other display is visible"
        );

        // A run with a Landing Workspace lands there first and keeps it.
        desktop.lock().unwrap().focused = Some(1);
        manager.send_bench("2", |_| Ok(1)).unwrap();
        select_landing(&manager, "2");
        finish();
        assert_eq!(current(), "2");
        assert!(!parked(1) && !parked(2));
        assert!(matches!(focused(), Some(1 | 2)), "{:?}", focused());

        // Sending the last window away from the visible Workspace leaves focus alone,
        // as `desk-send` does.
        desktop.lock().unwrap().focused = Some(2);
        manager.send_bench("3", |_| Ok(1)).unwrap();
        manager.send_bench("3", |_| Ok(2)).unwrap();
        assert!(parked(1) && parked(2));
        finish();
        assert_eq!(focused(), Some(2));
        assert_eq!(current(), "2");

        manager.pause(true);
        desktop.lock().unwrap().focused = Some(2);
        finish();
        assert_eq!(
            focused(),
            Some(2),
            "paused window management changes nothing"
        );
    }

    fn select_landing(manager: &Manager, desk: &str) {
        manager.refresh();
        manager
            .desk_action(DeskVerb::Switch, Some(desk), true, |_| Ok(None))
            .unwrap();
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_bench_can_run_twice_from_either_workspace_with_windows_in_hidden_workspaces() {
        use crate::tiling::tree::Mode;

        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.t3", "T3", 10, 40, 300, 300),
                observed_win(2, "com.mitchellh.ghostty", "Ghostty", 20, 60, 300, 300),
                observed_win(3, "com.microsoft.VSCode", "Code", 30, 60, 300, 300),
                observed_win(4, "com.apple.mail", "Mail", 1050, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, journal.clone());
        let mut config = rider_config(false);
        let mut tick = || manager.tile(&mut config, || Ok(rider_config(false)));
        tick();
        let send = |id, desk: &str| {
            manager.desk_action(DeskVerb::Send, Some(desk), true, |_| Ok(Some(id)))
        };
        let show =
            |desk: &str| manager.desk_action(DeskVerb::Switch, Some(desk), true, |_| Ok(None));
        let parked = |id| {
            manager
                .state
                .lock()
                .unwrap()
                .isolation
                .parked_frame(id)
                .is_some()
        };
        for start in ["1", "2", "1", "2", "3"] {
            show(start).unwrap();
            tick();
            for (id, desk) in [(1, "1"), (2, "1"), (3, "2")] {
                send(id, desk).unwrap();
                tick();
            }
            manager.set_bench_layout("1", Mode::Accordion).unwrap();
            manager.set_bench_layout("2", Mode::Zones).unwrap();
            show("1").unwrap();
            tick();
            assert_eq!(
                [parked(1), parked(2), parked(3)],
                [false, false, true],
                "{start}"
            );
        }
        let counts = || {
            let reopened = Isolation::open(Ok(journal.clone()));
            let state = manager.state.lock().unwrap();
            ["1", "2", "3"].map(|desk| (state.isolation.count_for(desk), reopened.count_for(desk)))
        };
        assert_eq!(counts(), [(0, 0), (1, 1), (0, 0)]);
        send(3, "3").unwrap();
        assert_eq!(counts(), [(0, 0), (0, 0), (1, 1)]);
        tick();
        assert!(parked(3), "moved between hidden Workspaces");
        show("2").unwrap();
        assert!(parked(3));
        show("3").unwrap();
        assert!(!parked(3));
        show("1").unwrap();
        assert!(parked(3));
        send(3, "1").unwrap();
        tick();
        assert!(!parked(3), "brought into the Workspace in view");
        send(3, "2").unwrap();
        assert!(send(3, "6").unwrap_err().contains("hidden Workspace '2'"));
        manager.send_bench("7", |_| Ok(3)).unwrap();
        tick();
        assert!(parked(3), "moved to a hidden Workspace on another display");
        show("7").unwrap();
        assert!(frame_in(&desktop, 3).x >= 1000 && !parked(3));
        show("1").unwrap();

        let tiler = manager.tiler.lock().unwrap();
        let screens = manager.state.lock().unwrap().screens().to_vec();
        assert_eq!(
            tiler.workspace_mode(&screens, &rider_config(false), "2"),
            Mode::Zones
        );
        drop(tiler);
        assert!(manager.set_bench_layout("Gone", Mode::Tiles).is_err());
        manager.pause(true);
        assert_eq!(
            manager.set_bench_layout("1", Mode::Tiles),
            Err("Window management is paused.".into())
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_hidden_window_goes_home_when_another_display_refuses_it() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.t3", "T3", 10, 40, 300, 300),
                observed_win(2, "com.mitchellh.ghostty", "Ghostty", 20, 60, 300, 300),
                observed_win(3, "com.microsoft.VSCode", "Code", 30, 60, 300, 300),
                observed_win(4, "com.apple.mail", "Mail", 1050, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, journal.clone());
        let mut config = rider_config(false);
        let mut tick = || manager.tile(&mut config, || Ok(rider_config(false)));
        tick();
        for id in [2, 3] {
            manager.send_bench("2", |_| Ok(id)).unwrap();
            tick();
        }
        let placed = || {
            let state = manager.state.lock().unwrap();
            let home = state.desks.view(&[]).members[&3].clone();
            (home, state.isolation.parked_ids())
        };
        assert_eq!(placed(), ("2".into(), [2, 3].into()));

        let refused = Err("A window did not reach its requested frame.".into());
        desktop.lock().unwrap().refuse_parking = Some((3, &[2]));
        assert_eq!(manager.send_bench("7", |_| Ok(3)), refused);
        assert_eq!(placed(), ("2".into(), [2, 3].into()));
        assert_eq!(Isolation::open(Ok(journal)).count_for("2"), 2);
        assert!(!manager.state.lock().unwrap().recovery_pending());
        tick();
        assert_eq!(placed(), ("2".into(), [2, 3].into()));

        desktop.lock().unwrap().refuse_parking = Some((3, &[1, 2]));
        let stranded = Err("A window did not reach its requested frame. Nimble could not put the window back in Workspace '2'. A window did not reach its requested frame.".into());
        assert_eq!(manager.send_bench("7", |_| Ok(3)), stranded);
        assert!(frame_in(&desktop, 3).x < 999, "left in view");

        desktop.lock().unwrap().refuse_parking = None;
        manager.send_bench("7", |_| Ok(3)).unwrap();
        assert_eq!(placed().0, "7");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_second_launch_places_hidden_windows_with_and_without_a_workspace() {
        use crate::tiling::Rect;

        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.t3", "T3", 10, 40, 300, 300),
                observed_win(2, "com.jetbrains.rider", "Rider", 20, 60, 300, 300),
                observed_win(3, "com.microsoft.VSCode", "Code", 30, 60, 300, 300),
                observed_win(4, "com.apple.mail", "Mail", 1050, 40, 300, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, journal);
        let settings = || rider_config(true);
        let mut config = settings();
        let mut tick = || manager.tile(&mut config, || Ok(settings()));
        tick();
        let show =
            |desk: &str| manager.desk_action(DeskVerb::Switch, Some(desk), true, |_| Ok(None));
        let parked = |id| {
            let state = manager.state.lock().unwrap();
            state.isolation.parked_frame(id).is_some()
        };
        let home = |id| manager.state.lock().unwrap().desks.view(&[]).members[&id].clone();
        let place = |id, frame: Rect| {
            manager.place_bench(
                frame,
                |_| Ok(id),
                || {
                    let mut desktop = desktop.lock().unwrap();
                    let window = desktop.windows.iter_mut().find(|w| w.id == id).unwrap();
                    window.frame = frame;
                    Ok(())
                },
            )
        };
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let saved = rect(100, 120, 420, 310);
        for start in ["1", "2", "3", "2"] {
            show(start).unwrap();
            tick();
            manager.send_bench("2", |_| Ok(1)).unwrap();
            tick();
            place(2, saved).unwrap();
            tick();
            place(3, rect(0, 20, 500, 760)).unwrap();
            tick();
            assert_eq!([parked(2), parked(3)], [start != "1"; 2], "{start}");
            assert_eq!([home(1), home(2), home(3)], ["2", "1", "1"], "{start}");
            show("1").unwrap();
            tick();
            assert_eq!([parked(1), parked(2), parked(3)], [true, false, false]);
            assert_eq!(frame_in(&desktop, 2), saved, "{start}");
        }
        show("2").unwrap();
        tick();
        let refused = manager.place_bench(saved, |_| Ok(2), || Err("Too small.".into()));
        assert_eq!(refused, Err("Too small.".into()));
        assert!(parked(2), "a refused window goes back to its Workspace");
        place(2, rect(1100, 60, 300, 300)).unwrap();
        tick();
        assert!(!parked(2), "a place on another display brings it into view");
        assert_eq!(frame_in(&desktop, 2), rect(1100, 60, 300, 300));
    }

    #[test]
    fn sending_floats_across_displays_alone_in_move_all_and_via_bench_preserves_size_and_focus() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
                observed_win(2, "com.jetbrains.rider", "Rider", 80, 60, 920, 600),
                observed_win(3, "com.jetbrains.rider", "Rider", 650, 300, 320, 220),
                observed_win(4, "com.apple.mail", "Mail", 1050, 40, 300, 300),
                observed_win(5, "com.openwhispr.app", "OpenWhispr", 400, 700, 120, 40),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, journal);
        let mut config = rider_config(true);
        let float_on = || Ok(rider_config(true));
        manager.tile(&mut config, float_on);
        assert_eq!(snapshot(&manager)["tiledWindows"], 2);

        desktop.lock().unwrap().focused = Some(2);
        manager
            .desk_command(DeskVerb::Send, Some("6"), false)
            .unwrap();
        assert_eq!(
            frame_in(&desktop, 2),
            crate::tiling::Rect {
                x: 1000,
                y: 20,
                width: 800,
                height: 480,
            }
        );
        assert_eq!(
            frame_in(&desktop, 4),
            crate::tiling::Rect {
                x: 1000,
                y: 20,
                width: 800,
                height: 480,
            }
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "1");
        assert!(frame_in(&desktop, 5).x < 1000);
        assert_eq!(snapshot(&manager)["tiledWindows"], 2);

        desktop.lock().unwrap().focused = Some(3);
        manager
            .desk_command(DeskVerb::Send, Some("7"), false)
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
        assert!(frame_in(&desktop, 3).x >= 1799 && frame_in(&desktop, 3).y >= 499);
        manager
            .desk_command(DeskVerb::Switch, Some("7"), false)
            .unwrap();
        let rider_3_on_int = frame_in(&desktop, 3);
        assert_eq!((rider_3_on_int.width, rider_3_on_int.height), (320, 220));
        assert!(rider_3_on_int.x >= 1000 && rider_3_on_int.x + rider_3_on_int.width <= 1800);
        assert!(rider_3_on_int.y >= 20 && rider_3_on_int.y + rider_3_on_int.height <= 500);
        assert_eq!(snapshot(&manager)["tiledWindows"], 1);

        desktop.lock().unwrap().focused = Some(3);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("1"), false)
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(3));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "1");
        assert_eq!(
            (frame_in(&desktop, 3).width, frame_in(&desktop, 3).height),
            (320, 220)
        );
        assert!(frame_in(&desktop, 3).x < 1000);
        assert!(frame_in(&desktop, 5).x < 1000);

        desktop.lock().unwrap().focused = Some(1);
        manager
            .desk_action(DeskVerb::Send, Some("7"), true, |_| Ok(Some(3)))
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
        assert_eq!(
            (frame_in(&desktop, 3).width, frame_in(&desktop, 3).height),
            (320, 220)
        );
        assert!(frame_in(&desktop, 3).x >= 1000 && frame_in(&desktop, 3).x < 1799);
        assert_eq!(snapshot(&manager)["tiledWindows"], 1);

        manager
            .desk_action(DeskVerb::Send, Some("1"), true, |_| Ok(Some(3)))
            .unwrap();
        desktop.lock().unwrap().focused = Some(1);
        manager
            .desk_command(DeskVerb::MoveAllThenSwitch, Some("6"), false)
            .unwrap();
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "6");
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
        assert_eq!(snapshot(&manager)["tiledWindows"], 2);
        assert_eq!(frame_in(&desktop, 1).width, 400);
        assert_eq!(frame_in(&desktop, 4).width, 400);
        assert_eq!(
            (frame_in(&desktop, 3).width, frame_in(&desktop, 3).height),
            (320, 220)
        );
        assert!(frame_in(&desktop, 3).x >= 1000 && frame_in(&desktop, 3).x + 320 <= 1800);
        assert!(frame_in(&desktop, 5).x >= 1000);
    }

    #[test]
    fn all_refused_switch_selects_the_destination_and_retries_without_reset() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.apple.TextEdit", "TextEdit", 1100, 60, 200, 200),
                observed_win(2, "com.apple.TextEdit", "TextEdit", 1400, 80, 250, 230),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: vec![],
            closed: vec![],
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: [1, 2].into(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: vec![],
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, journal.clone());
        let mut config = rider_config(false);
        let mut tick = || manager.tile(&mut config, || Ok(rider_config(false)));
        let select = |desk| {
            manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
                .unwrap()
        };
        tick();
        select("6");
        let before = [frame_in(&desktop, 1), frame_in(&desktop, 2)];
        desktop.lock().unwrap().written.clear();
        select("7");
        tick();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "7");
        let status = snapshot(&manager);
        assert_eq!(status["workspaceMode"], "isolated");
        let reason = status["workspaceFallbackReason"].as_str().unwrap();
        for id in [1, 2] {
            assert!(reason.contains(&format!("TextEdit tracked window {id}")));
        }
        assert_eq!([frame_in(&desktop, 1), frame_in(&desktop, 2)], before);
        assert!(desktop.lock().unwrap().written.is_empty());
        assert!(!journal.exists());

        desktop.lock().unwrap().windows.retain(|w| w.id == 1);
        tick();
        assert!(
            !snapshot(&manager)["workspaceFallbackReason"]
                .as_str()
                .unwrap()
                .contains("window 2")
        );
        desktop.lock().unwrap().unavailable.clear();
        select("6");
        assert!(snapshot(&manager)["workspaceFallbackReason"].is_null());
        let original = frame_in(&desktop, 1);
        select("7");
        assert_eq!(snapshot(&manager)["workspaceMode"], "isolated");
        assert!(frame_in(&desktop, 1).x >= 1799);
        select("6");
        assert_eq!(frame_in(&desktop, 1), original);
    }

    #[test]
    fn hidden_windows_stay_hidden_while_their_app_is_slow_to_answer() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(
                    1,
                    "com.microsoft.edgemac",
                    "Microsoft Edge",
                    10,
                    40,
                    300,
                    300,
                ),
                observed_win(2, "com.jetbrains.rider", "Rider", 180, 110, 420, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, dir.path().join("recovery.json"));
        let mut config = rider_config(true);
        let settings = || Ok(rider_config(true));
        manager.tile(&mut config, settings);
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        let hidden = [frame_in(&desktop, 1), frame_in(&desktop, 2)];
        assert!(hidden.iter().all(|frame| frame.x >= 999));

        desktop.lock().unwrap().stale.extend([1, 2]);
        manager.tile(&mut config, settings);
        manager.tile(&mut config, settings);
        assert_eq!([frame_in(&desktop, 1), frame_in(&desktop, 2)], hidden);
        assert!(snapshot(&manager)["workspaceFallbackReason"].is_null());

        desktop.lock().unwrap().stale.clear();
        desktop.lock().unwrap().windows[0].frame.x = 100;
        desktop.lock().unwrap().motion.immovable = Some(1);
        manager.tile(&mut config, settings);
        assert!(snapshot(&manager)["workspaceFallbackReason"].is_null());
        std::thread::sleep(std::time::Duration::from_millis(2100));
        manager.tile(&mut config, settings);
        assert_eq!(
            snapshot(&manager)["workspaceFallbackReason"],
            "Could not confirm the parked windows' current frames."
        );
    }

    #[test]
    fn the_next_switch_retries_hiding_after_a_verified_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(
                    1,
                    "com.microsoft.edgemac",
                    "Microsoft Edge",
                    10,
                    40,
                    300,
                    300,
                ),
                observed_win(2, "com.jetbrains.rider", "Rider", 180, 110, 420, 300),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, dir.path().join("recovery.json"));
        let mut config = rider_config(true);
        manager.tile(&mut config, || Ok(rider_config(true)));
        let original = [frame_in(&desktop, 1), frame_in(&desktop, 2)];
        desktop.lock().unwrap().refuse_parking = Some((2, &[1, 2]));

        let switch = |target| manager.desk_command(DeskVerb::Switch, Some(target), false);
        let error = switch("2").unwrap_err();
        assert_eq!(error, "A window did not reach its requested frame.");
        assert_eq!([frame_in(&desktop, 1), frame_in(&desktop, 2)], original);
        manager.refresh();
        assert!(!manager.state.lock().unwrap().recovery_pending());
        assert_eq!(snapshot(&manager)["workspaceFallbackReason"], error);

        desktop.lock().unwrap().refuse_parking = None;
        switch("2").unwrap();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
        assert!(frame_in(&desktop, 1).x >= 999);
        assert!(frame_in(&desktop, 2).x >= 999);
        assert!(snapshot(&manager)["workspaceFallbackReason"].is_null());

        switch("1").unwrap();
        assert_eq!([frame_in(&desktop, 1), frame_in(&desktop, 2)], original);
    }

    #[test]
    fn isolated_floats_handle_hotplug_permission_loss_protected_windows_crash_replay_and_bring_all_back()
     {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let rider_ext = crate::tiling::Rect {
            x: 180,
            y: 110,
            width: 420,
            height: 300,
        };
        let rider_int = crate::tiling::Rect {
            x: 1120,
            y: 80,
            width: 360,
            height: 240,
        };
        let minimised_frame = crate::tiling::Rect {
            x: 200,
            y: 200,
            width: 300,
            height: 200,
        };
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
                observed_win(2, "com.jetbrains.rider", "Rider", 180, 110, 420, 300),
                observed_win(3, "com.jetbrains.rider", "Rider", 1120, 80, 360, 240),
                observed_win(4, "com.jetbrains.rider", "Rider", 200, 200, 300, 200),
            ],
            hidden_or_protected: [4].into(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs.clone(), journal.clone());
        let mut config = rider_config(true);
        let float_on = || Ok(rider_config(true));
        manager.tile(&mut config, float_on);

        desktop.lock().unwrap().stale.insert(2);
        desktop.lock().unwrap().written.clear();
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(
            desktop.lock().unwrap().written.iter().all(|m| m.id != 2),
            "must not move a window whose app gave no fresh reading"
        );
        assert_eq!(snapshot(&manager)["deskMode"], "isolated");
        desktop.lock().unwrap().stale.clear();
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        manager.tile(&mut config, float_on);

        desktop.lock().unwrap().unavailable.insert(2);
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        manager.tile(&mut config, float_on);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
        assert!(frame_in(&desktop, 1).x >= 999);
        assert_eq!(frame_in(&desktop, 2), rider_ext);
        let status = snapshot(&manager);
        assert_eq!(status["workspaceMode"], "isolated");
        assert!(
            status["workspaceFallbackReason"]
                .as_str()
                .unwrap()
                .contains("Rider tracked window 2")
        );
        desktop.lock().unwrap().unavailable.clear();

        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("7"), false)
            .unwrap();
        assert!(frame_in(&desktop, 1).x >= 999);
        assert!(frame_in(&desktop, 2).x >= 999);
        assert!(frame_in(&desktop, 3).x >= 1799);
        assert_eq!(frame_in(&desktop, 4), minimised_frame);

        let ext_only_displays = json!([isolated_displays()[0]]);
        let ext_only_topology = vec![isolated_topology()[0]];
        obs.lock().unwrap().displays = ext_only_displays;
        desktop.lock().unwrap().topology = ext_only_topology;
        manager.refresh();
        manager.tile(&mut config, float_on);
        assert!(frame_in(&desktop, 2).x >= 999);
        assert!(frame_in(&desktop, 3).x >= 999);
        manager
            .desk_command(DeskVerb::Switch, Some("6"), false)
            .unwrap();
        let recovered_3 = frame_in(&desktop, 3);
        assert!(recovered_3.x >= 0 && recovered_3.x + recovered_3.width <= 1000);
        assert_eq!((recovered_3.width, recovered_3.height), (360, 240));
        assert_eq!(frame_in(&desktop, 4), minimised_frame);
        assert_eq!(
            manager
                .state
                .lock()
                .unwrap()
                .desks
                .view(&crate::tiling::screens(&json!([isolated_displays()[0]])))
                .members[&3],
            "6"
        );

        obs.lock().unwrap().displays = isolated_displays();
        desktop.lock().unwrap().topology = isolated_topology();
        manager.refresh();
        manager.tile(&mut config, float_on);
        assert!(frame_in(&desktop, 3).x >= 1000);
        assert_eq!(
            (frame_in(&desktop, 3).width, frame_in(&desktop, 3).height),
            (360, 240)
        );

        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        let rider_parked = frame_in(&desktop, 2);
        assert!(frame_in(&desktop, 1).x >= 999);
        assert!(rider_parked.x >= 999);

        desktop.lock().unwrap().hidden_or_protected.insert(2);
        desktop.lock().unwrap().written.clear();
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert!(
            desktop.lock().unwrap().written.iter().all(|m| m.id != 2),
            "must not speculatively move a minimised parked float"
        );
        assert_eq!(frame_in(&desktop, 2), rider_parked);
        assert_eq!(snapshot(&manager)["deskMode"], "isolated");

        desktop.lock().unwrap().written.clear();
        assert!(manager.recover(true).is_err());
        assert!(frame_in(&desktop, 1).x < 999);
        assert!(
            desktop.lock().unwrap().written.iter().all(|m| m.id != 2),
            "recovery must not move a minimised parked float"
        );
        assert_eq!(frame_in(&desktop, 2), rider_parked);
        assert_eq!(snapshot(&manager)["deskMode"], "recoveryPending");

        desktop.lock().unwrap().hidden_or_protected.remove(&2);
        manager.recover(true).unwrap();
        assert_eq!(frame_in(&desktop, 2), rider_ext);
        assert_eq!(snapshot(&manager)["deskMode"], "focus");

        manager.update(|state| {
            state.requested = true;
            state.isolation.reset_gate();
            true
        });
        manager.refresh();
        manager.tile(&mut config, float_on);
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(frame_in(&desktop, 1).x >= 999);
        assert!(frame_in(&desktop, 2).x >= 999);

        obs.lock().unwrap().permission = false;
        desktop.lock().unwrap().permission_lost = true;
        desktop.lock().unwrap().written.clear();
        manager.refresh();
        assert_eq!(snapshot(&manager)["deskMode"], "recoveryPending");
        assert!(desktop.lock().unwrap().written.is_empty());
        assert!(frame_in(&desktop, 2).x >= 999);

        obs.lock().unwrap().permission = true;
        desktop.lock().unwrap().permission_lost = false;
        desktop.lock().unwrap().unavailable.insert(2);
        let restarted = isolated_manager(desktop.clone(), obs.clone(), journal);
        assert!(frame_in(&desktop, 1).x < 999);
        assert!(frame_in(&desktop, 2).x >= 999);
        assert_eq!(snapshot(&restarted)["deskMode"], "isolated");
        assert_eq!(frame_in(&desktop, 4), minimised_frame);

        desktop.lock().unwrap().unavailable.clear();
        restarted.recover(true).unwrap();
        assert_eq!(frame_in(&desktop, 2), rider_ext);
        assert_eq!(frame_in(&desktop, 4), minimised_frame);
        assert_eq!(snapshot(&restarted)["deskMode"], "focus");
        assert!(snapshot(&restarted)["recoveryError"].is_null());
        assert_eq!(
            frame_in(&desktop, 3),
            rider_int.with_size_check(frame_in(&desktop, 3))
        );
    }

    trait RectCheck {
        fn with_size_check(self, actual: crate::tiling::Rect) -> crate::tiling::Rect;
    }
    impl RectCheck for crate::tiling::Rect {
        fn with_size_check(self, actual: crate::tiling::Rect) -> crate::tiling::Rect {
            assert_eq!((actual.width, actual.height), (self.width, self.height));
            actual
        }
    }
    #[test]
    fn no_wrap_at_boundary_is_a_silent_no_op_for_focus_history_monitors_and_hooks() {
        use crate::tiling::{Desktop, Move, Observed, Rect, WindowId};

        struct SpyDesktop {
            focused: Arc<Mutex<WindowId>>,
            focus_calls: Arc<Mutex<Vec<WindowId>>>,
            raise_calls: Arc<Mutex<Vec<WindowId>>>,
            moves: Arc<Mutex<Vec<Move>>>,
        }

        impl Desktop for SpyDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok([(1, 10), (2, 1020)]
                    .into_iter()
                    .map(|(id, x)| Observed {
                        app_ids: Vec::new(),
                        id,
                        bundle_id: Some("test.editor".into()),
                        app_name: "Editor".into(),
                        traits: Default::default(),
                        frame: Rect {
                            x,
                            y: 20,
                            width: 100,
                            height: 100,
                        },
                    })
                    .collect())
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(*self.focused.lock().unwrap())
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                self.focus_calls.lock().unwrap().push(id);
                *self.focused.lock().unwrap() = id;
                Ok(())
            }
            fn raise(&self, id: WindowId) -> Result<(), String> {
                self.raise_calls.lock().unwrap().push(id);
                Ok(())
            }
            fn apply(&mut self, moves: &[Move]) {
                self.moves.lock().unwrap().extend_from_slice(moves);
            }
        }

        let desks_config = desks::Config::parse(Some(&json!({
            "named": [
                {"name": "Code", "display": "ext"},
                {"name": "Docs", "display": "ext"},
                {"name": "Notes", "display": "int"}
            ],
            "overlay": ""
        })))
        .unwrap();
        let focused = Arc::new(Mutex::new(1));
        let focus_calls = Arc::new(Mutex::new(Vec::new()));
        let raise_calls = Arc::new(Mutex::new(Vec::new()));
        let moves = Arc::new(Mutex::new(Vec::new()));
        let manager = Manager::with_config(
            || Observation {
                displays: two_displays(),
                focused: Some("test.editor".into()),
                ..observation()
            },
            move || Ok(desks_config.clone()),
            Box::new(SpyDesktop {
                focused: focused.clone(),
                focus_calls: focus_calls.clone(),
                raise_calls: raise_calls.clone(),
                moves: moves.clone(),
            }),
        );
        let (tx, events) = std::sync::mpsc::channel();
        manager.events.set(tx).ok().unwrap();
        manager.refresh();
        manager.update(|state| {
            state.requested = true;
            state.paused = true;
            true
        });
        manager.tile(&mut Default::default(), || Ok(Default::default()));

        manager.desk_command(DeskVerb::Next, None, true).unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Wake)));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "Docs");
        manager
            .desk_command(DeskVerb::Previous, None, true)
            .unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Wake)));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "Code");

        focus_calls.lock().unwrap().clear();
        raise_calls.lock().unwrap().clear();
        moves.lock().unwrap().clear();
        let before_snap = snapshot(&manager);
        let before_hook = manager.hook_focus().focused().unwrap();

        assert_eq!(manager.desk_command(DeskVerb::Previous, None, true), Ok(()));
        assert!(events.try_recv().is_err(), "no-op must not wake hooks");
        assert!(focus_calls.lock().unwrap().is_empty());
        assert!(raise_calls.lock().unwrap().is_empty());
        assert!(moves.lock().unwrap().is_empty());
        assert_eq!(snapshot(&manager), before_snap);
        assert_eq!(manager.hook_focus().focused().unwrap(), before_hook);
        assert_eq!(
            manager
                .tile(&mut Default::default(), || Ok(Default::default()))
                .focused()
                .unwrap(),
            before_hook
        );

        manager.desk_command(DeskVerb::Back, None, false).unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Wake)));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "Docs");

        manager.desk_command(DeskVerb::Next, None, true).unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Wake)));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "Notes");
        focus_calls.lock().unwrap().clear();
        raise_calls.lock().unwrap().clear();
        moves.lock().unwrap().clear();
        let end_snap = snapshot(&manager);
        let end_hook = manager.hook_focus().focused().unwrap();

        assert_eq!(manager.desk_command(DeskVerb::Next, None, true), Ok(()));
        assert!(events.try_recv().is_err(), "no-op must not wake hooks");
        assert!(focus_calls.lock().unwrap().is_empty());
        assert!(raise_calls.lock().unwrap().is_empty());
        assert!(moves.lock().unwrap().is_empty());
        assert_eq!(snapshot(&manager), end_snap);
        assert_eq!(manager.hook_focus().focused().unwrap(), end_hook);

        manager.desk_command(DeskVerb::Next, None, false).unwrap();
        assert!(matches!(events.try_recv(), Ok(Event::Wake)));
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "Code");
    }

    struct EditorSetup {
        _dirs: [tempfile::TempDir; 4],
        runtime: Arc<crate::runtime::RuntimeState>,
        manager: Manager,
        desktop: Arc<Mutex<IsolatedDesktopState>>,
        journal: std::path::PathBuf,
    }

    impl EditorSetup {
        fn new(tiling: &str, windows: Vec<crate::tiling::Observed>) -> Self {
            Self::with_settings(tiling, "version = 1\n", windows)
        }

        fn with_settings(
            tiling: &str,
            settings: &str,
            windows: Vec<crate::tiling::Observed>,
        ) -> Self {
            let dirs = [(); 4].map(|()| tempfile::tempdir().unwrap());
            let [config, app_config, app_data, local] = &dirs;
            std::fs::write(config.path().join("tiling.toml"), tiling).unwrap();
            std::fs::write(config.path().join("settings.toml"), settings).unwrap();
            let runtime = Arc::new(crate::runtime::RuntimeState::open_in(
                app_config.path().into(),
                app_data.path().into(),
                local.path().into(),
                config.path(),
            ));
            let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
                minimised: None,
                focused: windows.first().map(|window| window.id),
                windows,
                hidden_or_protected: Default::default(),
                raised: Vec::new(),
                closed: Vec::new(),
                topology: isolated_topology(),
                stale: Default::default(),
                unavailable: Default::default(),
                permission_lost: false,
                fresh_snapshot: true,
                refuse_parking: None,
                written: Vec::new(),
                scans: 0,
                away: false,
                motion: Motion::default(),
            }));
            let reader = runtime.clone();
            let manager = Manager::with_config(
                || Observation {
                    displays: isolated_displays(),
                    ..observation()
                },
                move || {
                    let store = reader.store();
                    read_workspaces(&reader, &store, || {
                        let settings = store.read_namespace("settings").ok().flatten();
                        crate::runtime::known_displays::SavedDisplays::of(settings.as_ref())
                    })
                },
                Box::new(IsolatedFake(desktop.clone())),
            );
            let journal = local.path().join("desk-recovery.json");
            manager.update(|state| {
                state.requested = true;
                state.isolation = Isolation::open(Ok(journal.clone()));
                true
            });
            manager.refresh();
            Self {
                _dirs: dirs,
                runtime,
                manager,
                desktop,
                journal,
            }
        }

        fn settle(&self) {
            for _ in 0..3 {
                std::thread::sleep(std::time::Duration::from_millis(520));
                self.manager.refresh();
                self.manager
                    .tile(&mut rider_config(false), || Ok(rider_config(false)));
            }
        }

        fn edit(&self, edit: editor::Edit) -> Result<String, String> {
            let store = self.runtime.store();
            editor::commit(
                Some(&self.manager),
                &self.runtime,
                &store.folder().display().to_string(),
                &store.current_revision().unwrap(),
                &edit,
            )
        }

        fn tiling(&self) -> String {
            std::fs::read_to_string(self.runtime.store().file("tiling")).unwrap()
        }

        fn names(&self) -> Vec<String> {
            let state = self.manager.state.lock().unwrap();
            state
                .desks
                .config
                .named
                .iter()
                .map(|desk| desk.name.clone())
                .collect()
        }

        fn parked(&self, id: crate::tiling::WindowId) -> bool {
            frame_in(&self.desktop, id).x >= 999
        }
    }

    const ISOLATED_TILING: &str = "version = 1\n[workspaces]\nmode = \"isolated\"\nnamed = [{ name = 'Code', display = 'HISENSE' }, { name = 'Chat', display = 'HISENSE' }]\n";

    fn two_windows() -> Vec<crate::tiling::Observed> {
        vec![
            observed_win(1, "com.mitchellh.ghostty", "Ghostty", 10, 40, 300, 300),
            observed_win(2, "com.apple.Safari", "Safari", 400, 40, 300, 300),
        ]
    }

    fn three_workspaces_with_a_window_hidden_on_the_last() -> EditorSetup {
        let setup = EditorSetup::new(
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code', display = 'HISENSE' }, \
             { name = 'Chat', display = 'HISENSE' }, { name = 'Mail', display = 'HISENSE' }]\n",
            two_windows(),
        );
        setup.settle();
        setup.desktop.lock().unwrap().focused = Some(2);
        setup.settle();
        setup
            .manager
            .desk_command(DeskVerb::Send, Some("Mail"), false)
            .unwrap();
        setup.settle();
        assert!(!setup.parked(1) && setup.parked(2));
        setup
    }

    fn rewrite_workspaces(setup: &EditorSetup, named: &str) {
        let text = format!("version = 1\n[workspaces]\nnamed = [{named}]\n");
        std::fs::write(setup.runtime.store().file("tiling"), text).unwrap();
        setup.settle();
    }

    fn members(setup: &EditorSetup) -> BTreeMap<crate::tiling::WindowId, String> {
        let screens = crate::tiling::screens(&isolated_displays());
        let state = setup.manager.state.lock().unwrap();
        (*state.desks.view(&screens).members).clone()
    }

    /// Code, Chat and Mail on the main display with windows 1 and 3 on Code,
    /// Side and Media on the built-in one with window 2 on Side.
    fn workspaces_on_two_displays() -> EditorSetup {
        let mut setup = EditorSetup::with_settings(
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }, { name = 'Chat' }, \
             { name = 'Mail' }, { name = 'Side' }, { name = 'Media' }]\n",
            "version = 1\n[deskDisplays]\nside = 'Retina'\nmedia = 'Retina'\n",
            vec![
                observed_win(1, "com.example.Terminal", "Terminal", 10, 40, 300, 300),
                observed_win(2, "com.example.Browser", "Browser", 1100, 40, 300, 300),
                observed_win(3, "com.example.Notes", "Notes", 500, 40, 300, 300),
            ],
        );
        let runtime = setup.runtime.clone();
        setup.manager.edit_workspace = Some(Box::new(move |manager, edit| {
            let store = runtime.store();
            let folder = store.folder().display().to_string();
            let revision = store.current_revision().unwrap();
            drop(store);
            editor::commit(Some(manager), &runtime, &folder, &revision, edit).map(|_| ())
        }));
        setup.settle();
        assert_eq!(
            members(&setup),
            [(1, "Code".into()), (2, "Side".into()), (3, "Code".into())].into()
        );
        setup
    }

    fn run_desk(setup: &EditorSetup, command: &str) -> Result<(), String> {
        let desk = crate::tiling::actions::DeskCommand::parse(command).unwrap();
        setup
            .manager
            .desk_command(desk.command, desk.desk.as_deref(), false)
    }

    /// The windows Nimble hides now.
    fn hidden_windows(setup: &EditorSetup) -> Vec<crate::tiling::WindowId> {
        let state = setup.manager.state.lock().unwrap();
        state.isolation.parked_ids().into_iter().collect()
    }

    fn prefer_display(setup: &EditorSetup, name: &str, display: &str) {
        setup
            .edit(editor::Edit::Displays {
                name: name.into(),
                displays: [display.to_owned()].into_iter().collect(),
            })
            .unwrap();
        setup.settle();
    }

    #[test]
    fn a_window_sent_to_a_hidden_workspace_on_another_display_hides_again_after_a_pause() {
        let setup = workspaces_on_two_displays();
        setup.desktop.lock().unwrap().focused = Some(3);
        setup.settle();
        run_desk(&setup, "workspace-send Media").unwrap();
        setup.settle();
        assert_eq!(hidden_windows(&setup), [3]);

        setup.manager.pause(true);
        setup.settle();
        assert!(hidden_windows(&setup).is_empty());
        assert!(frame_in(&setup.desktop, 3).x < 1000);

        setup.manager.pause(false);
        setup.settle();
        assert_eq!(hidden_windows(&setup), [3]);
        assert_eq!(setup.manager.state.lock().unwrap().isolation_reason, None);

        run_desk(&setup, "workspace-switch Media").unwrap();
        setup.settle();
        assert_eq!(hidden_windows(&setup), [2]);
        assert!(frame_in(&setup.desktop, 3).x >= 1000);
    }

    #[test]
    fn a_showing_workspace_joins_the_other_display_hidden_when_its_displays_change() {
        let setup = workspaces_on_two_displays();
        prefer_display(&setup, "Side", "HISENSE");
        assert_eq!(hidden_windows(&setup), [2]);
        assert_eq!(setup.manager.state.lock().unwrap().desks.focus().0, "Code");

        run_desk(&setup, "workspace-switch Side").unwrap();
        setup.settle();
        assert_eq!(hidden_windows(&setup), [1, 3]);
        assert!(frame_in(&setup.desktop, 2).x < 1000);
    }

    #[test]
    fn the_display_a_workspace_leaves_shows_its_next_workspaces_windows() {
        let setup = workspaces_on_two_displays();
        run_desk(&setup, "workspace-switch Chat").unwrap();
        setup.settle();
        assert_eq!(hidden_windows(&setup), [1, 3]);
        run_desk(&setup, "workspace-move-to-display right").unwrap();
        setup.settle();
        assert_eq!(hidden_windows(&setup), [2]);
        assert_eq!(setup.manager.state.lock().unwrap().desks.focus().0, "Chat");

        let setup = workspaces_on_two_displays();
        run_desk(&setup, "workspace-switch Chat").unwrap();
        setup.settle();
        prefer_display(&setup, "Chat", "Retina");
        assert_eq!(hidden_windows(&setup), [2]);
        assert_eq!(setup.manager.state.lock().unwrap().desks.focus().0, "Chat");
    }

    #[test]
    fn back_goes_to_the_workspace_before_a_swap_of_displays() {
        let setup = workspaces_on_two_displays();
        run_desk(&setup, "workspace-switch Chat").unwrap();
        run_desk(&setup, "workspace-switch Code").unwrap();
        run_desk(&setup, "workspace-swap-displays right").unwrap();
        let now = || {
            let state = setup.manager.state.lock().unwrap();
            (
                state.desks.focus().0.to_owned(),
                state.desks.previous().to_owned(),
            )
        };
        assert_eq!(now(), ("Code".into(), "Chat".into()));

        run_desk(&setup, "workspace-move-to-display here Mail").unwrap();
        assert_eq!(now(), ("Mail".into(), "Code".into()));
    }

    #[test]
    fn a_workspace_renamed_in_the_file_keeps_its_windows() {
        let setup = three_workspaces_with_a_window_hidden_on_the_last();
        rewrite_workspaces(
            &setup,
            "{ id = 'code', name = 'Code', display = 'HISENSE' }, \
             { id = 'mail', name = 'Post', display = 'HISENSE' }",
        );
        assert!(!setup.parked(1) && setup.parked(2));
        assert_eq!(
            members(&setup),
            [(1, "Code".into()), (2, "Post".into())].into()
        );

        rewrite_workspaces(
            &setup,
            "{ id = 'code', name = 'Post', display = 'HISENSE' }, \
             { id = 'mail', name = 'Code', display = 'HISENSE' }",
        );
        assert!(!setup.parked(1) && setup.parked(2));
        assert_eq!(
            members(&setup),
            [(1, "Post".into()), (2, "Code".into())].into()
        );
        assert_eq!(setup.manager.state.lock().unwrap().desks.focus().0, "Post");
    }

    #[test]
    fn reordering_workspaces_without_ids_is_not_a_rename() {
        let config = |names: [&str; 2]| {
            desks::Config::parse(Some(
                &json!({"named": names.map(|name| json!({"name": name}))}),
            ))
            .unwrap()
        };
        assert!(
            config(["\u{1f600}", "\u{1f680}"])
                .renames(&config(["\u{1f680}", "\u{1f600}"]))
                .is_empty()
        );
        assert_eq!(
            config(["Dev tools", "Mail"]).renames(&config(["Dev Tools", "Mail"])),
            [("Dev tools".into(), "Dev Tools".into())]
        );
    }

    #[test]
    fn a_mistake_in_the_configuration_file_keeps_hiding_the_other_workspaces() {
        let setup = three_workspaces_with_a_window_hidden_on_the_last();
        let good = setup.tiling();
        let write = |text: &str| {
            std::fs::write(setup.runtime.store().file("tiling"), text).unwrap();
            setup.settle();
        };
        write(&format!("{good}broken = [\n"));
        assert!(!snapshot(&setup.manager)["workspaceError"].is_null());
        assert!(!setup.parked(1) && setup.parked(2));

        let switch = |name| {
            setup
                .manager
                .desk_command(DeskVerb::Switch, Some(name), false)
                .unwrap();
            setup.settle();
        };
        switch("Mail");
        assert!(setup.parked(1) && !setup.parked(2));
        switch("Code");
        assert!(!setup.parked(1) && setup.parked(2));

        write(&good);
        assert!(snapshot(&setup.manager)["workspaceError"].is_null());
        assert!(!setup.parked(1) && setup.parked(2));

        write(&good.replace("'Chat'", "'Talk'"));
        assert_eq!(setup.names(), ["Code", "Talk", "Mail"]);
        assert!(
            !setup.parked(1) && setup.parked(2),
            "a changed Workspace leaves the others hidden"
        );
    }

    #[test]
    fn removing_a_workspace_leaves_the_other_ones_windows_hidden() {
        for removed in ["Chat", "Code"] {
            let setup = three_workspaces_with_a_window_hidden_on_the_last();
            setup
                .edit(editor::Edit::Remove {
                    name: removed.into(),
                    target: Some(if removed == "Chat" { "Code" } else { "Chat" }.into()),
                })
                .unwrap();
            setup.settle();
            assert!(!setup.parked(1), "{removed}");
            assert!(setup.parked(2), "{removed}");
            assert_eq!(setup.desktop.lock().unwrap().focused, Some(1), "{removed}");
        }
    }

    #[test]
    fn a_swap_whose_second_edit_fails_puts_the_first_back() {
        let mut setup = EditorSetup::new(ISOLATED_TILING, two_windows());
        let runtime = setup.runtime.clone();
        let edits = Arc::new(Mutex::new(0));
        let counted = edits.clone();
        setup.manager.edit_workspace = Some(Box::new(move |manager, edit| {
            let mut count = counted.lock().unwrap();
            *count += 1;
            if *count == 3 {
                return Err("The disk is full.".into());
            }
            drop(count);
            let store = runtime.store();
            let folder = store.folder().display().to_string();
            let revision = store.current_revision().unwrap();
            drop(store);
            editor::commit(Some(manager), &runtime, &folder, &revision, edit).map(|_| ())
        }));
        let mut config = crate::tiling::TilingConfig::default();
        setup.manager.tile(&mut config, || Ok(Default::default()));
        let screens = crate::tiling::screens(&isolated_displays());
        let displays = || {
            setup
                .manager
                .state
                .lock()
                .unwrap()
                .desks
                .view(&screens)
                .displays
        };
        setup
            .manager
            .desk_command(DeskVerb::MoveToDisplay, Some("right"), false)
            .unwrap();
        let before = displays();
        assert_eq!(before["Code"], "int");
        assert_eq!(
            setup
                .manager
                .desk_command(DeskVerb::SwapDisplays, Some("left"), false),
            Err("The disk is full.".into())
        );
        assert_eq!(displays(), before, "the first edit was put back");
        assert_eq!(*edits.lock().unwrap(), 4);
    }

    #[test]
    fn workspace_keys_move_bring_and_swap_workspaces_between_displays() {
        let mut setup = EditorSetup::new(ISOLATED_TILING, two_windows());
        let runtime = setup.runtime.clone();
        setup.manager.edit_workspace = Some(Box::new(move |manager, edit| {
            let store = runtime.store();
            let folder = store.folder().display().to_string();
            let revision = store.current_revision().unwrap();
            drop(store);
            editor::commit(Some(manager), &runtime, &folder, &revision, edit).map(|_| ())
        }));
        let mut config = crate::tiling::TilingConfig::default();
        setup.manager.tile(&mut config, || Ok(Default::default()));
        let run = |command: &str| {
            let desk = crate::tiling::actions::DeskCommand::parse(command).unwrap();
            setup
                .manager
                .desk_command(desk.command, desk.desk.as_deref(), false)
        };
        let shown = || {
            let state = setup.manager.state.lock().unwrap();
            let screens = crate::tiling::screens(&isolated_displays());
            let view = state.desks.view(&screens);
            (
                view.displays,
                view.selected,
                state.desks.focus().0.to_owned(),
            )
        };
        let pairs = |items: &[(&str, &str)]| {
            items
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect::<std::collections::BTreeMap<_, _>>()
        };

        run("workspace-move-to-display right").unwrap();
        let (displays, selected, focused) = shown();
        assert_eq!(displays, pairs(&[("Code", "int"), ("Chat", "ext")]));
        assert_eq!(selected, pairs(&[("int", "Code"), ("ext", "Chat")]));
        assert_eq!(focused, "Code", "the moved Workspace keeps focus");
        assert!(
            std::fs::read_to_string(setup.runtime.store().file("settings"))
                .unwrap()
                .contains("built-in")
        );

        // The focused window went with Code to the right display.
        run("workspace-swap-displays left").unwrap();
        let (displays, selected, focused) = shown();
        assert_eq!(displays, pairs(&[("Code", "ext"), ("Chat", "int")]));
        assert_eq!(selected, pairs(&[("ext", "Code"), ("int", "Chat")]));
        assert_eq!(focused, "Code", "focus stays with the Workspace it was on");

        let preferred = |name: &str| {
            let state = setup.manager.state.lock().unwrap();
            state.desks.preferred_displays(name).as_slice().len()
        };
        assert_eq!(preferred("Code"), 2, "each move keeps the earlier display");

        run("workspace-move-to-display here Chat").unwrap();
        let (displays, selected, focused) = shown();
        assert_eq!(displays["Chat"], displays["Code"]);
        assert_eq!(selected[&displays["Chat"]], "Chat");
        assert_eq!(focused, "Chat");

        assert_eq!(
            run("workspace-move-to-display up"),
            Err("There is no display above.".into())
        );
    }

    #[test]
    fn workspace_edits_remap_live_state_and_recover_parked_windows_before_removal() {
        let setup = EditorSetup::new(ISOLATED_TILING, two_windows());
        let mut config = crate::tiling::TilingConfig::default();
        setup.manager.tile(&mut config, || Ok(Default::default()));
        setup
            .manager
            .desk_command(DeskVerb::Switch, Some("Chat"), false)
            .unwrap();
        assert!(setup.parked(1) && setup.parked(2));

        setup
            .edit(editor::Edit::Rename {
                name: "Code".into(),
                target: "Review".into(),
            })
            .unwrap();
        assert!(
            setup.tiling().contains("name = \"Review\""),
            "{}",
            setup.tiling()
        );
        assert_eq!(setup.names(), ["Review", "Chat"]);
        {
            let state = setup.manager.state.lock().unwrap();
            assert_eq!(state.isolation.count_for("Review"), 2);
            assert_eq!(state.isolation.count_for("Code"), 0);
            let screens = crate::tiling::screens(&isolated_displays());
            assert_eq!(state.desks.view(&screens).members[&1], "Review");
        }
        assert!(
            std::fs::read_to_string(&setup.journal)
                .unwrap()
                .contains("\"Review\"")
        );

        let before = setup.tiling();
        setup.manager.update(|state| {
            state.observation.permission = false;
            true
        });
        let remove = || editor::Edit::Remove {
            name: "Review".into(),
            target: Some("Chat".into()),
        };
        assert!(setup.edit(remove()).unwrap_err().contains("Accessibility"));
        assert_eq!(setup.tiling(), before);
        assert!(setup.parked(1) && setup.parked(2));

        setup.manager.update(|state| {
            state.observation.permission = true;
            true
        });
        setup.edit(remove()).unwrap();
        assert!(
            !setup.parked(1) && !setup.parked(2),
            "windows came back first"
        );
        assert!(!setup.tiling().contains("Review"));
        assert_eq!(setup.names(), ["Chat"]);
        let state = setup.manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(state.desks.view(&screens).members[&1], "Chat");
        assert!(!state.isolation.has_entries());
    }

    #[test]
    fn a_pending_workspace_edit_never_blocks_bringing_windows_back() {
        let setup = EditorSetup::new(ISOLATED_TILING, two_windows());
        let mut config = crate::tiling::TilingConfig::default();
        setup.manager.tile(&mut config, || Ok(Default::default()));
        setup
            .manager
            .desk_command(DeskVerb::Switch, Some("Chat"), false)
            .unwrap();
        assert!(setup.parked(1) && setup.parked(2));
        let before = setup.tiling();

        crate::runtime::config::fail_durable_writes(Some((2, usize::MAX)));
        assert!(
            setup
                .edit(editor::Edit::Rename {
                    name: "Code".into(),
                    target: "Review".into(),
                })
                .is_err()
        );
        {
            let state = setup.manager.state.lock().unwrap();
            assert!(state.workspace_edit_pending);
            assert!(!state.tiling());
        }
        assert!(
            setup
                .manager
                .desk_command(DeskVerb::Switch, Some("Chat"), false)
                .unwrap_err()
                .contains("couldn't finish or undo")
        );

        setup.manager.recover(true).unwrap();
        assert!(!setup.parked(1) && !setup.parked(2));

        crate::runtime::config::fail_durable_writes(None);
        setup.manager.refresh();
        assert!(!setup.manager.state.lock().unwrap().workspace_edit_pending);
        assert_eq!(setup.tiling(), before);
        assert!(!setup.runtime.store().has_workspace_edit());
    }

    #[test]
    fn management_tiles_each_display_as_one_group_without_workspaces() {
        let setup = EditorSetup::new(
            "version = 1\n[workspaces]\nnamed = [{ name = 'Solo' }]\n",
            two_windows(),
        );
        let mut config = crate::tiling::TilingConfig::default();
        setup.manager.tile(&mut config, || Ok(Default::default()));
        assert_eq!(snapshot(&setup.manager)["tiledWindows"], 2);

        setup
            .edit(editor::Edit::Remove {
                name: "Solo".into(),
                target: None,
            })
            .unwrap();
        assert!(setup.names().is_empty());
        assert!(setup.tiling().contains("named = []"));
        setup.desktop.lock().unwrap().written.clear();
        setup.manager.refresh();
        setup.manager.tile(&mut config, || Ok(Default::default()));
        let status = snapshot(&setup.manager);
        assert_eq!(status["ownership"], "manager");
        assert_eq!(status["tiledWindows"], 2);
        assert_eq!(status["tilingError"], Value::Null);
        assert_eq!(status["workspaces"], json!([]));
        let left = frame_in(&setup.desktop, 1);
        let right = frame_in(&setup.desktop, 2);
        assert!(
            left.x + left.width <= right.x,
            "both share HISENSE side by side"
        );
        assert!(right.x + right.width <= 1000);

        let empty = EditorSetup::new("version = 1\n[workspaces]\nnamed = []\n", two_windows());
        empty.manager.tile(&mut config, || Ok(Default::default()));
        assert_eq!(snapshot(&empty.manager)["tiledWindows"], 2);
        assert_eq!(snapshot(&empty.manager)["workspaces"], json!([]));
    }

    #[test]
    fn saving_a_rename_or_removal_carries_or_drops_workspace_actions_in_memory() {
        use super::desk_config::{ActionTrigger, WorkspaceAction};
        let setup = EditorSetup::new(
            "version = 1\n[workspaces]\nnamed = [\
             { name = 'Code', display = 'HISENSE', enter = [{ command = 'echo in' }], \
             leave = [{ url = 'https://example.com' }] }, \
             { name = 'Chat', display = 'HISENSE' }]\n",
            two_windows(),
        );
        setup
            .manager
            .tile(&mut Default::default(), || Ok(Default::default()));
        let actions = |name: &str| {
            let state = setup.manager.state.lock().unwrap();
            let desk = state.desks.config.named.iter().find(|d| d.name == name)?;
            Some((desk.enter.clone(), desk.leave.clone()))
        };
        let (enter, leave) = actions("Code").unwrap();
        assert_eq!(
            enter,
            [WorkspaceAction::Command {
                command: "echo in".into()
            }]
        );
        setup.manager.action_results.record(
            "Code",
            ActionTrigger::Enter,
            0,
            enter[0].clone(),
            actions::ActionResult {
                ok: true,
                message: "Ran · exit 0".into(),
                at_ms: 1,
            },
        );
        let results = || {
            let state = setup.manager.state.lock().unwrap();
            setup
                .manager
                .action_results
                .snapshot_for(&state.desks.config.named)
        };

        setup
            .edit(editor::Edit::Rename {
                name: "Code".into(),
                target: "Review".into(),
            })
            .unwrap();
        assert_eq!(actions("Review"), Some((enter.clone(), leave.clone())));
        assert_eq!(actions("Code"), None);
        assert_eq!(results()["Review"]["enter"][0]["ok"], true);
        assert!(results().get("Code").is_none());
        setup
            .manager
            .tile(&mut Default::default(), || Ok(Default::default()));
        assert!(setup.manager.action_settle_at().is_none());

        setup
            .edit(editor::Edit::Remove {
                name: "Review".into(),
                target: Some("Chat".into()),
            })
            .unwrap();
        assert_eq!(setup.names(), ["Chat"]);
        assert_eq!(actions("Chat"), Some((Vec::new(), Vec::new())));
        assert_eq!(results(), json!({}));
        assert!(!setup.tiling().contains("echo in"));
        assert!(!setup.tiling().contains("example.com"));
        setup
            .manager
            .tile(&mut Default::default(), || Ok(Default::default()));
        assert!(setup.manager.action_settle_at().is_none());
    }

    #[derive(Clone)]
    struct SnapDesktop(Arc<Mutex<crate::tiling::Rect>>, i32, Arc<AtomicBool>);

    impl crate::tiling::Desktop for SnapDesktop {
        fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
            Ok(vec![crate::tiling::Observed {
                app_ids: Vec::new(),
                id: 1,
                bundle_id: Some("test.app".into()),
                app_name: "App".into(),
                frame: *self.0.lock().unwrap(),
                traits: Default::default(),
            }])
        }
        fn focused(&self) -> Result<crate::tiling::WindowId, String> {
            Ok(1)
        }
        fn live_frame(&self, _: crate::tiling::WindowId) -> Result<crate::tiling::Rect, String> {
            Ok(*self.0.lock().unwrap())
        }
        fn place(&mut self, moves: &[crate::tiling::Move]) -> Result<(), String> {
            if self.2.load(Ordering::SeqCst) {
                return Err("The window did not move.".into());
            }
            self.apply(moves);
            Ok(())
        }
        fn apply(&mut self, moves: &[crate::tiling::Move]) {
            for change in moves {
                *self.0.lock().unwrap() = crate::tiling::Rect {
                    width: change.frame.width.max(self.1),
                    ..change.frame
                };
            }
        }
    }

    fn snap_manager(permission: bool) -> (Manager, SnapDesktop, crate::tiling::Rect) {
        snap_manager_with(permission, 0)
    }

    fn snap_manager_with(
        permission: bool,
        least: i32,
    ) -> (Manager, SnapDesktop, crate::tiling::Rect) {
        let start = crate::tiling::Rect {
            x: 40,
            y: 40,
            width: 300.max(least),
            height: 200,
        };
        let desktop = SnapDesktop(Arc::new(Mutex::new(start)), least, Arc::default());
        let manager = Manager::with_config(
            move || Observation {
                displays: two_displays(),
                permission,
                ..observation()
            },
            || Ok(Default::default()),
            Box::new(desktop.clone()),
        );
        (manager, desktop, start)
    }

    #[test]
    fn snap_fits_and_restores_a_window_with_window_management_off() {
        let (manager, desktop, start) = snap_manager(true);
        let screens: Vec<Screen> = crate::tiling::screens(&two_displays());
        let area = crate::tiling::screen_for(&screens, start).work_area;
        let frame = || *desktop.0.lock().unwrap();
        manager.snap(Snap::parse("left").unwrap()).unwrap();
        assert_eq!((frame().x, frame().y), (area.x, area.y));
        assert_eq!(frame().width, area.width / 2);
        assert_eq!(frame().height, area.height);
        manager.snap(Snap::parse("maximise").unwrap()).unwrap();
        assert_eq!(frame(), area);
        manager.snap(Snap::Restore).unwrap();
        assert_eq!(frame(), start);
        assert!(manager.snap(Snap::Restore).is_err());
        manager.snap(Snap::NextDisplay).unwrap();
        assert!(!area.contains(frame().centre().0, frame().centre().1));
        assert!(!manager.state.lock().unwrap().tiling());
    }

    #[test]
    fn a_failed_snap_restore_can_be_tried_again() {
        let (manager, desktop, start) = snap_manager(true);
        manager.snap(Snap::parse("left").unwrap()).unwrap();
        desktop.2.store(true, Ordering::SeqCst);
        assert_eq!(
            manager.snap(Snap::Restore).unwrap_err(),
            "The window did not move."
        );
        desktop.2.store(false, Ordering::SeqCst);
        manager.snap(Snap::Restore).unwrap();
        assert_eq!(*desktop.0.lock().unwrap(), start);
    }

    #[test]
    fn snap_restore_keeps_a_window_on_a_connected_display_after_its_own_is_unplugged() {
        let start = crate::tiling::Rect {
            x: 1100,
            y: 40,
            width: 300,
            height: 200,
        };
        let desktop = SnapDesktop(Arc::new(Mutex::new(start)), 0, Arc::default());
        let unplugged = Arc::new(AtomicBool::new(false));
        let gone = unplugged.clone();
        let manager = Manager::with_config(
            move || {
                let mut displays = two_displays();
                if gone.load(Ordering::SeqCst) {
                    displays.as_array_mut().unwrap().pop();
                }
                Observation {
                    displays,
                    permission: true,
                    ..observation()
                }
            },
            || Ok(Default::default()),
            Box::new(desktop.clone()),
        );
        manager.snap(Snap::parse("left").unwrap()).unwrap();
        unplugged.store(true, Ordering::SeqCst);
        desktop.0.lock().unwrap().x = 100;
        manager.snap(Snap::Restore).unwrap();
        let restored = *desktop.0.lock().unwrap();
        assert_eq!((restored.width, restored.height), (300, 200));
        assert!(
            restored.x >= 0 && restored.x + restored.width <= 1000,
            "{restored:?}"
        );
    }

    #[test]
    fn snap_restores_a_window_that_refuses_the_size_to_where_it_started() {
        let (manager, desktop, start) = snap_manager_with(true, 450);
        for snap in ["left-third", "right-third", "left"] {
            manager.snap(Snap::parse(snap).unwrap()).unwrap();
        }
        manager.snap(Snap::Restore).unwrap();
        assert_eq!(*desktop.0.lock().unwrap(), start);
    }

    #[test]
    fn a_window_that_refuses_a_narrow_snap_stays_on_its_display() {
        let (manager, desktop, _) = snap_manager_with(true, 600);
        let across = |snap: &str| {
            manager.snap(Snap::parse(snap).unwrap()).unwrap();
            let frame = *desktop.0.lock().unwrap();
            (frame.x, frame.width)
        };
        assert_eq!(across("right"), (400, 600));
        assert_eq!(across("right-third"), (400, 600));
        assert_eq!(across("middle-third"), (199, 600));
        assert_eq!(across("left-third"), (0, 600));
        assert_eq!(across("next-display"), (1000, 600));
        assert_eq!(across("right"), (1200, 600));
    }

    #[test]
    fn a_snap_whose_correction_fails_can_still_be_restored() {
        struct RefusesTheSecondMove(SnapDesktop, usize);
        impl crate::tiling::Desktop for RefusesTheSecondMove {
            fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
                self.0.windows()
            }
            fn focused(&self) -> Result<crate::tiling::WindowId, String> {
                self.0.focused()
            }
            fn live_frame(
                &self,
                id: crate::tiling::WindowId,
            ) -> Result<crate::tiling::Rect, String> {
                self.0.live_frame(id)
            }
            fn place(&mut self, moves: &[crate::tiling::Move]) -> Result<(), String> {
                self.1 += 1;
                if self.1 == 2 {
                    return Err("The window did not move.".into());
                }
                self.0.place(moves)
            }
            fn apply(&mut self, moves: &[crate::tiling::Move]) {
                self.0.apply(moves);
            }
        }
        let (_, desktop, start) = snap_manager_with(true, 600);
        let manager = Manager::with_config(
            || Observation {
                displays: two_displays(),
                permission: true,
                ..observation()
            },
            || Ok(Default::default()),
            Box::new(RefusesTheSecondMove(desktop.clone(), 0)),
        );
        assert_eq!(
            manager.snap(Snap::RightHalf).unwrap_err(),
            "The window did not move."
        );
        manager.snap(Snap::Restore).unwrap();
        assert_eq!(*desktop.0.lock().unwrap(), start);
    }

    #[test]
    fn make_smaller_leaves_a_window_at_its_smallest_size_where_it_is() {
        let (manager, desktop, start) = snap_manager_with(true, 450);
        for _ in 0..6 {
            manager.snap(Snap::Shrink).unwrap();
            let frame = *desktop.0.lock().unwrap();
            assert_eq!((frame.x, frame.width), (start.x, 450));
        }
        manager.snap(Snap::Restore).unwrap();
        assert_eq!(*desktop.0.lock().unwrap(), start);
    }

    fn on_the_second_display(setup: &EditorSetup, id: crate::tiling::WindowId) -> bool {
        frame_in(&setup.desktop, id).centre().0 >= 1000
    }

    #[test]
    fn display_commands_go_to_the_other_display_s_workspace() {
        let setup = EditorSetup::with_settings(
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }, { name = 'Chat' }]\n",
            "version = 1\n[deskDisplays]\nchat = 'Retina'\n",
            vec![
                observed_win(1, "com.example.one", "One", 10, 40, 300, 300),
                observed_win(2, "com.example.two", "Two", 400, 40, 300, 300),
                observed_win(3, "com.example.three", "Three", 1050, 40, 300, 300),
            ],
        );
        let tile = || {
            setup
                .manager
                .tile(&mut Default::default(), || Ok(Default::default()))
        };
        tile();
        assert!(on_the_second_display(&setup, 3));

        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(3));
        setup.manager.display_action(Toward::Left, false).unwrap();
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));
        assert!(setup.manager.display_action(Toward::Left, false).is_err());

        setup.manager.display_action(Toward::Right, true).unwrap();
        tile();
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));
        assert_eq!(setup.manager.hook_focus().focused().unwrap().desk, "Chat");
        assert!(on_the_second_display(&setup, 1) && on_the_second_display(&setup, 3));
        assert!(!on_the_second_display(&setup, 2));
    }

    fn two_display_setup() -> EditorSetup {
        EditorSetup::with_settings(
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }, { name = 'Chat' }, \
             { name = 'Side' }, { name = 'Media' }]\n",
            "version = 1\n[deskDisplays]\nside = 'Retina'\nmedia = 'Retina'\n",
            vec![
                observed_win(1, "com.example.one", "One", 10, 40, 300, 300),
                observed_win(2, "com.example.two", "Two", 1050, 40, 300, 300),
                observed_win(3, "com.example.three", "Three", 400, 40, 300, 300),
            ],
        )
    }

    fn settle_with(setup: &EditorSetup, config: &crate::tiling::TilingConfig) {
        let mut held = config.clone();
        for _ in 0..5 {
            setup.manager.tile(&mut held, || Ok(config.clone()));
        }
    }

    fn members_of(setup: &EditorSetup) -> std::collections::BTreeMap<u64, String> {
        let state = setup.manager.state.lock().unwrap();
        let view = state
            .desks
            .view(&crate::tiling::screens(&isolated_displays()));
        view.members
            .iter()
            .map(|(id, desk)| (*id, desk.clone()))
            .collect()
    }

    fn current_desk(setup: &EditorSetup) -> (String, Option<crate::tiling::WindowId>) {
        let state = setup.manager.state.lock().unwrap();
        let (desk, window) = state.desks.focus();
        (desk.to_owned(), window)
    }

    #[test]
    fn a_floating_window_a_rule_sends_to_a_workspace_showing_elsewhere_opens_there() {
        for (manage, side_floats) in [("float", false), ("tile", true)] {
            for takes_focus in [false, true] {
                let setup = two_display_setup();
                let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
                    "inner": 0, "outer": 0,
                    "rules": [{"bundleId": "test.chat", "manage": manage, "workspace": "side"}],
                })))
                .unwrap();
                settle_with(&setup, &config);
                if side_floats {
                    setup
                        .manager
                        .tiler
                        .lock()
                        .unwrap()
                        .set_workspace_mode("Side", crate::tiling::tree::Mode::Float)
                        .unwrap();
                }
                {
                    let mut desktop = setup.desktop.lock().unwrap();
                    desktop
                        .windows
                        .push(observed_win(7, "test.chat", "Chat", 100, 60, 300, 200));
                    if takes_focus {
                        desktop.focused = Some(7);
                    }
                }
                settle_with(&setup, &config);
                assert_eq!(members_of(&setup)[&7], "Side");
                assert!(
                    on_the_second_display(&setup, 7),
                    "{manage}, {takes_focus}: {:?}",
                    frame_in(&setup.desktop, 7)
                );
                setup
                    .manager
                    .desk_command(DeskVerb::Switch, Some("Media"), false)
                    .unwrap();
                settle_with(&setup, &config);
                let state = setup.manager.state.lock().unwrap();
                assert!(state.isolation.parked_frame(7).is_some());
            }
        }
    }

    #[test]
    fn a_window_sent_from_scrolling_to_a_float_workspace_on_another_display_goes_there() {
        for verb in [DeskVerb::Send, DeskVerb::SendAndFollow] {
            for (id, target, second) in [(2, "Code", false), (1, "Side", true)] {
                let setup = two_display_setup();
                let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
                    "inner": 0, "outer": 0, "layout": "scrolling",
                })))
                .unwrap();
                settle_with(&setup, &config);
                setup
                    .manager
                    .tiler
                    .lock()
                    .unwrap()
                    .set_workspace_mode(target, crate::tiling::tree::Mode::Float)
                    .unwrap();
                setup.desktop.lock().unwrap().focused = Some(id);
                settle_with(&setup, &config);
                setup
                    .manager
                    .desk_command(verb, Some(target), false)
                    .unwrap();
                settle_with(&setup, &config);
                assert_eq!(members_of(&setup)[&id], target, "{verb:?}");
                assert_eq!(on_the_second_display(&setup, id), second, "{verb:?}");
            }
        }
    }

    #[test]
    fn a_focused_window_that_crosses_displays_makes_the_workspace_it_joins_current() {
        let config = plain_config();
        for floats in [false, true] {
            let setup = two_display_setup();
            setup.desktop.lock().unwrap().focused = Some(3);
            settle_with(&setup, &config);
            if floats {
                setup.manager.window_action(Action::Float, &config).unwrap();
                settle_with(&setup, &config);
            }
            assert_eq!(current_desk(&setup), ("Code".into(), Some(3)));
            let frame = frame_in(&setup.desktop, 3);
            setup
                .desktop
                .lock()
                .unwrap()
                .windows
                .iter_mut()
                .find(|window| window.id == 3)
                .unwrap()
                .frame
                .x = 1100;
            assert_ne!(frame.x, 1100);
            settle_with(&setup, &config);
            assert_eq!(members_of(&setup)[&3], "Side", "floats: {floats}");
            assert_eq!(current_desk(&setup), ("Side".into(), Some(3)));

            for desk in ["Media", "Side"] {
                setup
                    .manager
                    .desk_command(DeskVerb::Switch, Some(desk), false)
                    .unwrap();
            }
            assert_eq!(setup.desktop.lock().unwrap().focused, Some(3));
        }

        let setup = two_display_setup();
        setup.desktop.lock().unwrap().focused = Some(3);
        settle_with(&setup, &config);
        let right = Action::Move(crate::tiling::actions::Direction::Right);
        setup.manager.window_action(right, &config).unwrap();
        if members_of(&setup)[&3] == "Code" {
            setup.manager.window_action(right, &config).unwrap();
        }
        assert_eq!(members_of(&setup)[&3], "Side");
        assert_eq!(current_desk(&setup), ("Side".into(), Some(3)));
    }

    #[test]
    fn keys_act_on_the_display_of_an_empty_workspace_switched_to() {
        let setup = two_display_setup();
        settle_with(&setup, &plain_config());
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));
        assert_eq!(setup.manager.key_display(), None);
        let switch = |desk| {
            setup
                .manager
                .desk_command(DeskVerb::Switch, Some(desk), false)
                .unwrap();
        };
        switch("Media");
        settle_with(&setup, &plain_config());
        assert_eq!(current_desk(&setup).0, "Media");
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));
        assert_eq!(setup.manager.key_display().as_deref(), Some("int"));

        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(current_desk(&setup).0, "Code");
        assert_eq!(setup.manager.key_display(), None);

        switch("Media");
        switch("Side");
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(2));
        assert_eq!(setup.manager.key_display(), None);

        switch("Chat");
        switch("Media");
        setup.desktop.lock().unwrap().focused = None;
        settle_with(&setup, &plain_config());
        assert_eq!(setup.manager.key_display().as_deref(), Some("int"));
    }

    #[test]
    fn an_app_opens_on_the_empty_workspace_switched_to_on_another_display() {
        for takes_focus in [true, false] {
            let setup = two_display_setup();
            settle_with(&setup, &plain_config());
            setup
                .manager
                .desk_command(DeskVerb::Switch, Some("Media"), false)
                .unwrap();
            settle_with(&setup, &plain_config());
            {
                let mut desktop = setup.desktop.lock().unwrap();
                desktop.windows.push(observed_win(
                    4,
                    "com.example.four",
                    "Four",
                    20,
                    40,
                    300,
                    300,
                ));
                if takes_focus {
                    desktop.focused = Some(4);
                }
            }
            settle_with(&setup, &plain_config());
            assert_eq!(
                members_of(&setup)[&4],
                "Media",
                "takes focus: {takes_focus}"
            );
            assert_eq!(current_desk(&setup).0, "Media");
        }
    }

    #[test]
    fn display_commands_work_on_a_display_without_a_workspace() {
        let setup = EditorSetup::new(
            "version = 1\n[workspaces]\nnamed = [{ name = '1' }, { name = '2' }, { name = '3' }, { name = '4' }]\n",
            two_windows(),
        );
        let tile = || {
            setup
                .manager
                .tile(&mut Default::default(), || Ok(Default::default()))
        };
        tile();
        let before = snapshot(&setup.manager)["tiledWindows"].clone();
        assert_eq!(before, 2);
        // The second display has no windows: the key steps onto it, and
        // the next press comes back.
        let focused = setup.desktop.lock().unwrap().focused;
        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(
            setup.manager.tiler.lock().unwrap().key_display(),
            Some("int")
        );
        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(setup.manager.tiler.lock().unwrap().key_display(), None);
        assert_eq!(setup.desktop.lock().unwrap().focused, focused);

        setup.desktop.lock().unwrap().focused = Some(1);
        setup.manager.display_action(Toward::Next, true).unwrap();
        for _ in 0..3 {
            tile();
            assert!(on_the_second_display(&setup, 1));
            assert!(!on_the_second_display(&setup, 2));
        }
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));

        setup.desktop.lock().unwrap().focused = Some(2);
        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));

        setup.manager.display_action(Toward::Next, true).unwrap();
        tile();
        assert!(!on_the_second_display(&setup, 1));
        assert_eq!(snapshot(&setup.manager)["tiledWindows"], 2);
    }

    #[test]
    fn focusing_a_display_reaches_its_windows_while_their_workspace_has_a_window_elsewhere() {
        let setup = EditorSetup::new(
            "version = 1\n[workspaces]\nnamed = [{ name = '1' }, { name = '2' }]\n",
            two_windows(),
        );
        let tile = || {
            setup
                .manager
                .tile(&mut Default::default(), || Ok(Default::default()))
        };
        tile();
        setup.desktop.lock().unwrap().focused = Some(1);
        setup.manager.display_action(Toward::Next, true).unwrap();
        for _ in 0..3 {
            tile();
        }
        assert!(on_the_second_display(&setup, 1) && !on_the_second_display(&setup, 2));
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));

        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(2));
        tile();
        setup.manager.display_action(Toward::Next, false).unwrap();
        assert_eq!(setup.desktop.lock().unwrap().focused, Some(1));
    }

    #[test]
    fn snap_says_when_nimble_may_not_move_windows() {
        let (manager, desktop, start) = snap_manager(false);
        let error = manager.snap(Snap::parse("left").unwrap()).unwrap_err();
        assert!(error.contains("permission"), "{error}");
        assert_eq!(*desktop.0.lock().unwrap(), start);
    }

    struct ActionDesktop {
        focused: Arc<Mutex<crate::tiling::WindowId>>,
    }

    impl crate::tiling::Desktop for ActionDesktop {
        fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
            Ok([(1, 10), (2, 1020)]
                .into_iter()
                .map(|(id, x)| crate::tiling::Observed {
                    app_ids: Vec::new(),
                    id,
                    bundle_id: Some("test.app".into()),
                    app_name: "App".into(),
                    traits: Default::default(),
                    frame: crate::tiling::Rect {
                        x,
                        y: 20,
                        width: 100,
                        height: 100,
                    },
                })
                .collect())
        }
        fn focused(&self) -> Result<crate::tiling::WindowId, String> {
            Ok(*self.focused.lock().unwrap())
        }
        fn focus(&self, id: crate::tiling::WindowId) -> Result<(), String> {
            *self.focused.lock().unwrap() = id;
            Ok(())
        }
        fn raise(&self, _: crate::tiling::WindowId) -> Result<(), String> {
            Ok(())
        }
        fn apply(&mut self, _: &[crate::tiling::Move]) {}
    }

    fn action_manager(named: Value) -> Arc<Manager> {
        let config = desks::Config::parse(Some(&named)).unwrap();
        let mut manager = Manager::with_config(
            || Observation {
                displays: two_displays(),
                focused: Some("test.app".into()),
                ..observation()
            },
            move || Ok(config.clone()),
            Box::new(ActionDesktop {
                focused: Arc::new(Mutex::new(1)),
            }),
        );
        manager.action_debounce = std::time::Duration::from_millis(300);
        let manager = Arc::new(manager);
        manager.management(true).unwrap();
        manager.tile(&mut Default::default(), || Ok(Default::default()));
        manager
    }

    fn wait_for_actions(manager: &Manager) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !manager.action_runner.get().unwrap().is_idle() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn settle_switch(manager: &Manager, name: &str) {
        manager
            .desk_command(DeskVerb::Switch, Some(name), false)
            .unwrap();
        let settle = manager.action_settle_at().unwrap();
        manager.poll_actions(settle);
    }

    fn logged_executors(
        log: std::sync::mpsc::Sender<String>,
        command: impl Fn(&str) + Send + Sync + 'static,
    ) -> impl FnOnce(
        actions::TargetRunner,
        actions::ResultCallback,
        actions::ResultCallback,
    ) -> actions::ActionExecutors {
        move |bench, on_result, on_idle| {
            let log = Arc::new(Mutex::new(log));
            let (app_log, url_log, cmd_log) = (log.clone(), log.clone(), log);
            actions::ActionExecutors {
                command: Arc::new(move |spec| {
                    let crate::runtime::action::CommandMode::Shell { script } = &spec.mode else {
                        unreachable!();
                    };
                    cmd_log
                        .lock()
                        .unwrap()
                        .send(format!("cmd:{script}"))
                        .unwrap();
                    command(script);
                    Ok(crate::runtime::executor::RunOutcome::Exited {
                        code: Some(0),
                        stdout: String::new(),
                        stderr: String::new(),
                        truncated: false,
                    })
                }),
                bench,
                open_app: Arc::new(move |app, _| {
                    app_log.lock().unwrap().send(format!("app:{app}")).unwrap();
                    Ok(actions::AppOpened::Opened)
                }),
                open_url: Arc::new(move |url| {
                    url_log.lock().unwrap().send(format!("url:{url}")).unwrap();
                    Ok(())
                }),
                on_result,
                on_idle,
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn workspace_actions_debounce_order_pause_failing_command_and_bench_no_reentry() {
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let tmp = tempfile::tempdir().unwrap();
        let log_file = tmp.path().join("order.log");
        let log_path = log_file.display().to_string();

        let named = json!({
            "named": [
                {
                    "name": "Code",
                    "display": "ext",
                    "enter": [{"command": format!("printf 'enter:Code\\n' >> '{log_path}'")}],
                    "leave": [{"command": format!("printf 'leave:Code\\n' >> '{log_path}'")}]
                },
                {
                    "name": "Transient",
                    "display": "ext",
                    "enter": [{"command": format!("printf 'enter:Transient\\n' >> '{log_path}'")}],
                    "leave": [{"command": format!("printf 'leave:Transient\\n' >> '{log_path}'")}]
                },
                {
                    "name": "Mail",
                    "display": "ext",
                    "enter": [
                        {"command": "echo 'boom stderr' >&2; exit 42"},
                        {"bench": "Inbox zero"},
                        {"command": format!("printf 'enter:Mail:%s:%s\\n' \"$NIMBLE_PREVIOUS_WORKSPACE\" \"$NIMBLE_FOCUSED_WORKSPACE\" >> '{log_path}'")}
                    ],
                    "leave": [{"command": format!("printf 'leave:Mail\\n' >> '{log_path}'")}]
                },
                {
                    "name": "Notes",
                    "display": "int",
                    "enter": [{"command": format!("printf 'enter:Notes\\n' >> '{log_path}'")}],
                    "leave": [{"command": format!("printf 'leave:Notes\\n' >> '{log_path}'")}]
                }
            ],
            "overlay": ""
        });
        let manager = action_manager(named);

        let (bench_tx, bench_rx) = mpsc::channel::<String>();
        let bench_tx = Mutex::new(bench_tx);
        let bench_mgr = Arc::downgrade(&manager);
        manager.init_action_runner(move |name: &str, done| {
            bench_tx.lock().unwrap().send(name.to_owned()).unwrap();
            let manager = bench_mgr.upgrade().unwrap();
            manager.desk_action(DeskVerb::Switch, Some("Notes"), true, |_| Ok(None))?;
            done();
            Ok(())
        });
        let wait_idle = |manager: &Arc<Manager>| wait_for_actions(manager);

        assert!(manager.action_settle_at().is_none());
        manager.poll_actions(Instant::now() + Duration::from_secs(1));
        wait_idle(&manager);
        assert!(!log_file.exists());

        manager.pause(true);
        manager
            .desk_command(DeskVerb::Switch, Some("Transient"), false)
            .unwrap();
        assert!(manager.action_settle_at().is_none());
        manager.poll_actions(Instant::now() + Duration::from_secs(1));
        wait_idle(&manager);
        assert!(!log_file.exists());

        manager.pause(false);
        manager.tile(&mut Default::default(), || Ok(Default::default()));
        assert!(manager.action_settle_at().is_none());

        manager
            .desk_command(DeskVerb::Switch, Some("Code"), false)
            .unwrap();
        let settle = manager.action_settle_at().unwrap();
        manager.poll_actions(settle - Duration::from_millis(1));
        wait_idle(&manager);
        assert!(!log_file.exists());
        manager.poll_actions(settle);
        wait_idle(&manager);
        assert_eq!(
            std::fs::read_to_string(&log_file).unwrap(),
            "leave:Transient\nenter:Code\n"
        );
        std::fs::remove_file(&log_file).unwrap();

        manager
            .desk_command(DeskVerb::Switch, Some("Transient"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("Mail"), false)
            .unwrap();
        let settle = manager.action_settle_at().unwrap();
        manager.poll_actions(settle);
        assert_eq!(
            bench_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            "Inbox zero"
        );
        wait_idle(&manager);

        manager.tile(&mut Default::default(), || Ok(Default::default()));
        assert!(manager.action_settle_at().is_none());
        manager.poll_actions(Instant::now() + Duration::from_secs(1));
        wait_idle(&manager);

        assert_eq!(
            std::fs::read_to_string(&log_file).unwrap(),
            "leave:Code\nenter:Mail:Code:Mail\n"
        );

        let results = {
            let state = manager.state.lock().unwrap();
            manager
                .action_results
                .snapshot_for(&state.desks.config.named)
        };
        assert_eq!(results["Code"]["leave"][0]["ok"], true);
        assert_eq!(results["Mail"]["enter"][0]["ok"], false);
        assert_eq!(
            results["Mail"]["enter"][0]["message"],
            "Exit 42 · boom stderr"
        );
        assert_eq!(results["Mail"]["enter"][1]["ok"], true);
        assert_eq!(results["Mail"]["enter"][1]["message"], "Switched");
        assert_eq!(results["Mail"]["enter"][2]["ok"], true);

        std::fs::remove_file(&log_file).unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("Code"), false)
            .unwrap();
        let settle = manager.action_settle_at().unwrap();
        manager.poll_actions(settle);
        wait_idle(&manager);
        assert_eq!(
            std::fs::read_to_string(&log_file).unwrap(),
            "leave:Notes\nenter:Code\n"
        );
    }

    #[test]
    fn workspace_switches_run_actions_only_where_automation_is_supported() {
        for support in [
            Support::ALL,
            Support {
                automation: false,
                ..Support::ALL
            },
        ] {
            let manager = action_manager(json!({
                "named": [
                    {"name": "Code", "display": "ext", "leave": [{"command": "left"}]},
                    {"name": "Mail", "display": "ext", "enter": [
                        {"command": "entered"},
                        {"app": "com.spotify.client"},
                        {"url": "https://mail.example.com"},
                        {"bench": "Inbox zero"},
                    ]},
                ],
                "overlay": "",
            }));
            manager.state.lock().unwrap().support = support;
            let (log_tx, log) = std::sync::mpsc::channel();
            let bench_log = Mutex::new(log_tx.clone());
            manager.init_action_runner_with(
                move |name: &str, done| {
                    bench_log
                        .lock()
                        .unwrap()
                        .send(format!("bench:{name}"))
                        .unwrap();
                    done();
                    Ok(())
                },
                logged_executors(log_tx, |_| {}),
            );
            manager
                .desk_command(DeskVerb::Switch, Some("Mail"), false)
                .unwrap();
            assert_eq!(manager.state.lock().unwrap().desks.focus().0, "Mail");
            manager.poll_actions(std::time::Instant::now() + Duration::from_secs(1));
            wait_for_actions(&manager);
            let expected: &[&str] = if support.automation {
                &[
                    "cmd:left",
                    "cmd:entered",
                    "app:com.spotify.client",
                    "url:https://mail.example.com",
                    "bench:Inbox zero",
                ]
            } else {
                &[]
            };
            assert_eq!(log.try_iter().collect::<Vec<_>>(), expected);
        }
    }

    #[test]
    fn window_commands_are_refused_where_layouts_are_unsupported() {
        let manager = Manager::new(observation);
        manager.management(true).unwrap();
        manager.state.lock().unwrap().support.layout = false;
        assert_eq!(
            manager.window_action(Action::Float, &Default::default()),
            Err("Layouts aren’t available on this system.".into())
        );
    }

    #[test]
    fn pausing_during_a_slow_action_stops_the_rest_of_the_batch() {
        use std::sync::mpsc;
        use std::time::Duration;

        let manager = action_manager(json!({
            "named": [
                {"name": "Code", "display": "ext"},
                {"name": "Mail", "display": "ext", "enter": [
                    {"command": "slow"},
                    {"app": "com.spotify.client"},
                    {"url": "https://mail.example.com"},
                    {"bench": "Inbox zero"},
                ]},
            ],
            "overlay": "",
        }));
        let (log_tx, log) = mpsc::channel();
        let (release_tx, release) = mpsc::channel::<()>();
        let release = Mutex::new(release);
        let bench_log = Mutex::new(log_tx.clone());
        manager.init_action_runner_with(
            move |name: &str, done| {
                bench_log
                    .lock()
                    .unwrap()
                    .send(format!("bench:{name}"))
                    .unwrap();
                done();
                Ok(())
            },
            logged_executors(log_tx, move |script| {
                if script == "slow" {
                    release.lock().unwrap().recv().unwrap();
                }
            }),
        );

        settle_switch(&manager, "Mail");
        assert_eq!(
            log.recv_timeout(Duration::from_secs(5)).unwrap(),
            "cmd:slow"
        );
        manager.pause(true);
        release_tx.send(()).unwrap();
        wait_for_actions(&manager);
        assert_eq!(log.try_iter().collect::<Vec<_>>(), Vec::<String>::new());
        let results = {
            let state = manager.state.lock().unwrap();
            manager
                .action_results
                .snapshot_for(&state.desks.config.named)
        };
        assert_eq!(results["Mail"]["enter"][0]["ok"], true);
        assert_eq!(results["Mail"]["enter"][1], Value::Null);
        assert_eq!(results["Mail"]["enter"][2], Value::Null);
        assert_eq!(results["Mail"]["enter"][3], Value::Null);

        manager.pause(false);
        manager.tile(&mut Default::default(), || Ok(Default::default()));
        settle_switch(&manager, "Code");
        settle_switch(&manager, "Mail");
        assert_eq!(
            log.recv_timeout(Duration::from_secs(5)).unwrap(),
            "cmd:slow"
        );
        manager.management(false).unwrap();
        release_tx.send(()).unwrap();
        wait_for_actions(&manager);
        assert!(log.try_recv().is_err());
    }

    #[test]
    fn actions_ignore_switches_they_cause_until_a_timed_out_bench_finishes() {
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let manager = action_manager(json!({
            "named": [
                {"name": "Start", "display": "ext"},
                {"name": "Code", "display": "ext", "enter": [{"command": "switch Mail"}]},
                {"name": "Mail", "display": "ext", "enter": [{"command": "enter Mail"}]},
                {"name": "Inbox", "display": "ext", "enter": [{"bench": "Inbox zero"}]},
                {"name": "Notes", "display": "int", "enter": [{"command": "enter Notes"}]},
            ],
            "overlay": "",
        }));
        let (log_tx, log) = mpsc::channel();
        let pending_done = Arc::new(Mutex::new(None));
        let bench_done = pending_done.clone();
        let bench_manager = Arc::downgrade(&manager);
        let switch_manager = Arc::downgrade(&manager);
        manager.init_action_runner_with(
            move |_: &str, done| {
                let manager = bench_manager.upgrade().unwrap();
                manager.desk_action(DeskVerb::Switch, Some("Notes"), true, |_| Ok(None))?;
                *bench_done.lock().unwrap() = Some(done);
                Err("The Bench switch did not finish within 60 seconds.".into())
            },
            logged_executors(log_tx, move |script| {
                if let Some(target) = script.strip_prefix("switch ") {
                    let manager = switch_manager.upgrade().unwrap();
                    manager
                        .desk_command(DeskVerb::Switch, Some(target), false)
                        .unwrap();
                }
            }),
        );
        let quiet_poll = |manager: &Manager| {
            manager.tile(&mut Default::default(), || Ok(Default::default()));
            assert!(manager.action_settle_at().is_none());
            manager.poll_actions(Instant::now() + Duration::from_secs(1));
            wait_for_actions(manager);
        };

        settle_switch(&manager, "Code");
        wait_for_actions(&manager);
        quiet_poll(&manager);
        assert_eq!(manager.hook_focus().focused().unwrap().desk, "Mail");
        assert_eq!(log.try_iter().collect::<Vec<_>>(), ["cmd:switch Mail"]);

        settle_switch(&manager, "Inbox");
        wait_for_actions(&manager);
        quiet_poll(&manager);
        manager
            .desk_command(DeskVerb::Switch, Some("Mail"), false)
            .unwrap();
        quiet_poll(&manager);
        assert!(log.try_recv().is_err());
        let results = {
            let state = manager.state.lock().unwrap();
            manager
                .action_results
                .snapshot_for(&state.desks.config.named)
        };
        assert_eq!(results["Inbox"]["enter"][0]["ok"], false);
        (pending_done.lock().unwrap().take().unwrap())();
        quiet_poll(&manager);
        assert!(log.try_recv().is_err());

        settle_switch(&manager, "Notes");
        wait_for_actions(&manager);
        assert_eq!(log.try_iter().collect::<Vec<_>>(), ["cmd:enter Notes"]);
    }

    #[test]
    fn a_broken_tiling_file_at_startup_uses_the_last_good_rules_or_places_nothing() {
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 40, 40, 400, 400),
                observed_win(2, "com.grabit.app", "Grab-it", 180, 120, 360, 260),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let last_good: Arc<Mutex<Result<crate::tiling::TilingConfig, String>>> =
            Arc::new(Mutex::new(Err("tiling.toml has a mistake.".into())));
        let reader = last_good.clone();
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                displays: isolated_displays(),
                focused: Some("com.mitchellh.ghostty".into()),
            },
            || Ok(desks::Config::legacy()),
            Box::new(IsolatedFake(desktop.clone())),
        )
        .with_tiling(|| Err("tiling.toml has a mistake.".into()))
        .with_last_good_tiling(move || reader.lock().unwrap().clone());
        manager.update(|state| {
            state.requested = true;
            state.tiling_unread = true;
            true
        });
        let broken = || Err("tiling.toml has a mistake.".to_string());
        let mut config = crate::tiling::TilingConfig::default();

        manager.tile(&mut config, broken);
        assert!(desktop.lock().unwrap().written.is_empty());
        let status = snapshot(&manager);
        assert!(
            status["tilingError"]
                .as_str()
                .unwrap()
                .contains("won't place windows until the configuration is fixed")
        );
        assert!(!manager.state.lock().unwrap().tiling());
        assert_eq!(
            manager.desk_command(DeskVerb::Switch, Some("2"), false),
            Err(TILING_UNREAD.into())
        );
        assert_eq!(
            manager.bench_frame(|_| Ok(1), || Ok(())),
            Err(TILING_UNREAD.into())
        );
        assert!(desktop.lock().unwrap().written.is_empty());

        *last_good.lock().unwrap() = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "exclude": [{"bundleId": "com.grabit.app"}]
        })));
        manager.tile(&mut config, broken);
        assert!(
            snapshot(&manager)["tilingError"]
                .as_str()
                .unwrap()
                .contains("last good copy")
        );
        assert!(manager.state.lock().unwrap().tiling());
        let written = desktop.lock().unwrap().written.clone();
        assert!(written.iter().any(|m| m.id == 1), "Ghostty tiles");
        assert!(written.iter().all(|m| m.id != 2), "Grab-it never moves");
        assert_eq!(frame_in(&desktop, 2).x, 180);
    }

    #[test]
    fn a_tiling_file_that_breaks_later_keeps_the_newer_rules_over_the_last_good_copy() {
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![observed_win(
                1,
                "com.mitchellh.ghostty",
                "Ghostty",
                40,
                40,
                400,
                400,
            )],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let rules = |value: Value| crate::tiling::TilingConfig::from_namespace(Some(&value));
        let older = rules(json!({"inner": 0, "outer": 0}));
        let newer = rules(json!({
            "inner": 0,
            "outer": 0,
            "exclude": [{"bundleId": "com.grabit.app"}]
        }));
        let broken: Result<crate::tiling::TilingConfig, String> =
            Err("tiling.toml has a mistake.".into());
        let file = Arc::new(Mutex::new(older.clone()));
        let reader = file.clone();
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                displays: isolated_displays(),
                focused: Some("com.mitchellh.ghostty".into()),
            },
            || Ok(desks::Config::legacy()),
            Box::new(IsolatedFake(desktop.clone())),
        )
        .with_tiling(move || reader.lock().unwrap().clone())
        .with_last_good_tiling(move || older.clone());
        manager.update(|state| {
            state.requested = true;
            state.tiling_unread = true;
            true
        });
        let mut config = crate::tiling::TilingConfig::default();
        let read = || file.lock().unwrap().clone();

        manager.tile(&mut config, read);
        *file.lock().unwrap() = newer;
        manager.tile(&mut config, read);

        *file.lock().unwrap() = broken;
        desktop.lock().unwrap().windows.push(observed_win(
            2,
            "com.grabit.app",
            "Grab-it",
            180,
            120,
            360,
            260,
        ));
        desktop.lock().unwrap().written.clear();
        manager.tile(&mut config, read);
        let error = snapshot(&manager)["tilingError"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(error.contains("tiling.toml has a mistake."));
        assert!(!error.contains("last good copy"));
        assert_eq!(config.exclude.len(), 1);
        assert!(manager.reread_tiling(&mut manager.state.lock().unwrap()));
        assert_eq!(manager.state.lock().unwrap().tiling_config.exclude.len(), 1);
        manager.tile(&mut config, read);
        assert!(
            desktop.lock().unwrap().written.iter().all(|m| m.id != 2),
            "Grab-it never moves"
        );
        assert_eq!(frame_in(&desktop, 2).x, 180);
    }

    #[derive(Default)]
    struct FakeRegistrar {
        refuse: std::cell::Cell<bool>,
        refuse_only: std::cell::Cell<Option<tauri_plugin_global_shortcut::Shortcut>>,
    }

    impl shortcuts::Registrar for FakeRegistrar {
        fn register(
            &self,
            shortcut: tauri_plugin_global_shortcut::Shortcut,
            _: &std::sync::mpsc::Sender<Event>,
        ) -> Result<(), String> {
            if self.refuse.get() || self.refuse_only.get() == Some(shortcut) {
                Err("Already held.".into())
            } else {
                Ok(())
            }
        }

        fn unregister(&self, _: tauri_plugin_global_shortcut::Shortcut) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn command_outcomes_and_key_registration_keep_separate_status() {
        let manager = Manager::with_config(
            || Observation {
                displays: isolated_displays(),
                ..observation()
            },
            || Ok(desks::Config::legacy()),
            Box::new(Fake(Arc::new(Mutex::new(Vec::new())))),
        );
        manager.update(|s| {
            s.requested = true;
            true
        });
        let (tx, _rx) = std::sync::mpsc::channel();
        let registrar = FakeRegistrar::default();
        registrar.refuse.set(true);
        let mut keys = KeyLoop {
            registrar: &registrar,
            tx: &tx,
            keys: shortcuts::Shortcuts::default(),
            service_error: None,
            service_checked: None,
        };
        let mut config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "shortcuts": { "direct": { "Alt+1": "workspace-switch 1" }, "service": { "J": "next" } }
        })))
        .unwrap();
        keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
        let clash = snapshot(&manager)["shortcutError"].clone();
        assert!(clash.as_str().unwrap().starts_with("Cannot register "));
        let bad_desk =
            crate::tiling::actions::DeskCommand::parse("workspace-switch Missing").unwrap();
        manager.complete_desk_key(&bad_desk);
        assert_eq!(snapshot(&manager)["keyActionError"], "Unknown Workspace.");

        for result in [Ok(()), Err("A CLI command failed.".into())] {
            let (reply, reader) = std::sync::mpsc::channel();
            manager.complete_command(result.clone(), Some(reply));
            assert_eq!(reader.recv().unwrap(), result);
            assert_eq!(snapshot(&manager)["keyActionError"], "Unknown Workspace.");
            assert_eq!(snapshot(&manager)["shortcutError"], clash);
        }
        manager.complete_command(Ok(()), None);
        assert_eq!(snapshot(&manager)["keyActionError"], Value::Null);
        assert_eq!(snapshot(&manager)["shortcutError"], clash);

        let mut bad = config.clone();
        bad.shortcuts.direct.insert(
            "J".into(),
            crate::tiling::rules::ShortcutValue::Command("next".into()),
        );
        for (action, error) in [
            (Action::Reload, "Direct shortcut J needs a modifier."),
            (Action::Service, "Cannot register "),
        ] {
            for from_cli in [true, false] {
                let result = keys.window_binding(&manager, action, &mut config, || Ok(bad.clone()));
                let reason = result.as_ref().unwrap_err().clone();
                assert!(reason.starts_with(error), "{reason}");
                if from_cli {
                    let (reply, reader) = std::sync::mpsc::channel();
                    manager.complete_command(result, Some(reply));
                    assert_eq!(reader.recv().unwrap(), Err(reason.clone()));
                    assert_eq!(snapshot(&manager)["keyActionError"], Value::Null);
                } else {
                    manager.complete_command(result, None);
                    assert_eq!(snapshot(&manager)["keyActionError"], reason);
                }
                assert_eq!(snapshot(&manager)["shortcutError"], reason);
                manager.complete_command(Ok(()), None);
                assert_eq!(snapshot(&manager)["shortcutError"], reason);
                if action == Action::Reload {
                    assert_eq!(
                        keys.sync(&manager, &config, shortcuts::Scope::All),
                        Err(reason.clone())
                    );
                    assert_eq!(snapshot(&manager)["shortcutError"], reason);
                    config.shortcuts.direct.remove("J");
                    keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
                    assert_eq!(snapshot(&manager)["shortcutError"], clash);
                } else {
                    keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
                    let status = snapshot(&manager);
                    let warning = status["shortcutError"].as_str().unwrap();
                    assert!(warning.starts_with(clash.as_str().unwrap()), "{warning}");
                    assert!(warning.contains(&reason), "{warning}");
                }
            }
        }
        registrar.refuse.set(false);
        keys.window_binding(&manager, Action::Service, &mut config, || unreachable!())
            .unwrap();
        keys.keys.cancel();
        keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
        assert_eq!(snapshot(&manager)["shortcutError"], Value::Null);
        assert_eq!(snapshot(&manager)["keyActionError"], Value::Null);
    }

    #[test]
    fn a_service_key_error_goes_once_the_file_is_fixed() {
        let manager = Manager::with_config(
            || Observation {
                displays: isolated_displays(),
                ..observation()
            },
            || Ok(desks::Config::legacy()),
            Box::new(Fake(Arc::new(Mutex::new(Vec::new())))),
        );
        manager.update(|s| {
            s.requested = true;
            true
        });
        let (tx, _rx) = std::sync::mpsc::channel();
        let registrar = FakeRegistrar::default();
        let mut keys = KeyLoop {
            registrar: &registrar,
            tx: &tx,
            keys: shortcuts::Shortcuts::default(),
            service_error: None,
            service_checked: None,
        };
        let shortcuts = |service: &str| {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({ "shortcuts": {
                "direct": { "Alt+1": "focus left" }, "service": { "J": service }
            } })))
            .unwrap()
        };
        let mut config = shortcuts("nonsense");
        keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
        let pressed =
            keys.window_binding(&manager, Action::Service, &mut config, || unreachable!());
        manager.complete_window_command(Action::Service, pressed, None, false);
        assert_eq!(
            snapshot(&manager)["keyActionError"],
            "Unknown window command: nonsense"
        );
        let _ = keys.sync(&manager, &shortcuts("focus left"), shortcuts::Scope::All);
        assert_eq!(snapshot(&manager)["keyActionError"], Value::Null);
    }

    #[test]
    fn a_service_key_mistake_is_reported_on_reload_and_goes_once_fixed() {
        let manager = Manager::with_config(
            || Observation {
                displays: isolated_displays(),
                ..observation()
            },
            || Ok(desks::Config::legacy()),
            Box::new(Fake(Arc::new(Mutex::new(Vec::new())))),
        );
        manager.update(|s| {
            s.requested = true;
            true
        });
        let (tx, _rx) = std::sync::mpsc::channel();
        let registrar = FakeRegistrar::default();
        registrar
            .refuse_only
            .set(Some(crate::leader::shortcut::parse("Alt+2").unwrap()));
        let mut keys = KeyLoop {
            registrar: &registrar,
            tx: &tx,
            keys: shortcuts::Shortcuts::default(),
            service_error: None,
            service_checked: None,
        };
        let shortcuts = |service: &str| {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({ "shortcuts": {
                "direct": { "Alt+1": "focus left", "Alt+2": "focus right" },
                "service": { "J": service }
            } })))
            .unwrap()
        };
        let mut config = shortcuts("focus left");
        keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
        let held = snapshot(&manager)["shortcutError"].clone();
        assert!(held.as_str().unwrap().starts_with("Cannot register "));
        assert_eq!(snapshot(&manager)["serviceKeyError"], Value::Null);

        let mistake = "Unknown window command: nonsense";
        for action in [Action::Reload, Action::Service] {
            let next = shortcuts("nonsense");
            let result = keys.window_binding(&manager, action, &mut config, || Ok(next));
            assert_eq!(result, Err(mistake.to_owned()));
            manager.complete_window_command(action, result, None, false);
            keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
            let status = snapshot(&manager);
            assert_eq!(status["serviceKeyError"], mistake);
            assert_eq!(status["keyActionError"], mistake);
            assert_eq!(status["shortcutError"], held);
            let direct = crate::leader::shortcut::parse("Alt+1").unwrap().id();
            assert!(
                keys.keys
                    .key(direct, true, std::time::Instant::now())
                    .is_some()
            );
            keys.keys.key(direct, false, std::time::Instant::now());
        }

        let next = shortcuts("focus left");
        keys.window_binding(&manager, Action::Reload, &mut config, || Ok(next))
            .unwrap();
        let status = snapshot(&manager);
        assert_eq!(status["serviceKeyError"], Value::Null);
        assert_eq!(status["keyActionError"], Value::Null);
        assert_eq!(status["shortcutError"], held);
        keys.window_binding(&manager, Action::Service, &mut config, || unreachable!())
            .unwrap();
        assert!(keys.keys.in_service());
    }

    #[test]
    fn diagnostics_follow_key_registration_health_and_log_completed_keys() {
        let folder = tempfile::tempdir().unwrap();
        let mut manager = Manager::with_config(
            || Observation {
                displays: isolated_displays(),
                ..observation()
            },
            || Ok(desks::Config::legacy()),
            Box::new(Fake(Arc::new(Mutex::new(Vec::new())))),
        );
        manager.command_log = Some(command_log::Log::new(folder.path().into(), "0.4.0".into()));
        manager.update(|s| {
            s.requested = true;
            true
        });

        let (tx, _rx) = std::sync::mpsc::channel();
        let registrar = FakeRegistrar::default();
        let mut keys = KeyLoop {
            registrar: &registrar,
            tx: &tx,
            keys: shortcuts::Shortcuts::default(),
            service_error: None,
            service_checked: None,
        };
        let mut config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "shortcuts": {
                "direct": { "Alt+1": "workspace-switch Private" },
                "service": { "J": "next" }
            }
        })))
        .unwrap();
        let log = folder.path().join("commands.jsonl");
        keys.sync(&manager, &config, shortcuts::Scope::Off).unwrap();
        assert!(!log.exists());

        registrar.refuse.set(true);
        for _ in 0..2 {
            keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
            assert!(snapshot(&manager)["shortcutError"].is_string());
        }

        registrar.refuse.set(false);
        registrar
            .refuse_only
            .set(Some(crate::leader::shortcut::parse("Alt+2").unwrap()));
        config.shortcuts.direct.insert(
            "Alt+2".into(),
            crate::tiling::rules::ShortcutValue::Command("next".into()),
        );
        keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
        assert!(snapshot(&manager)["shortcutError"].is_string());
        config.shortcuts.direct.remove("Alt+2");
        keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
        assert_eq!(snapshot(&manager)["shortcutError"], Value::Null);

        let desk = crate::leader::shortcut::parse("Alt+1").unwrap();
        let Some(shortcuts::Binding::Desk(desk)) =
            keys.keys.key(desk.id(), true, std::time::Instant::now())
        else {
            panic!("expected the Workspace key binding");
        };
        manager.complete_desk_key(&desk);
        assert_eq!(snapshot(&manager)["keyActionError"], "Unknown Workspace.");
        let next = config.clone();
        let result = keys.window_binding(&manager, Action::Reload, &mut config, || Ok(next));
        assert!(result.is_ok());
        manager.complete_window_command(Action::Reload, result, None, false);
        assert_eq!(snapshot(&manager)["keyActionError"], Value::Null);

        registrar.refuse.set(true);
        let result = keys.window_binding(&manager, Action::Service, &mut config, || unreachable!());
        let error = result.as_ref().unwrap_err().clone();
        manager.complete_window_command(Action::Service, result, None, false);
        assert_eq!(snapshot(&manager)["shortcutError"], error);
        registrar.refuse.set(false);
        for _ in 0..2 {
            keys.sync(&manager, &config, shortcuts::Scope::All).unwrap();
            assert_eq!(snapshot(&manager)["shortcutError"], error);
        }

        let result = keys.window_binding(&manager, Action::Service, &mut config, || unreachable!());
        assert!(result.is_ok());
        manager.complete_window_command(Action::Service, result, None, false);
        assert_eq!(snapshot(&manager)["shortcutError"], Value::Null);
        assert_eq!(snapshot(&manager)["keyActionError"], Value::Null);
        for _ in 0..2 {
            keys.sync(&manager, &config, shortcuts::Scope::Off).unwrap();
        }

        let contents = std::fs::read_to_string(log).unwrap();
        let entries: Vec<_> = contents
            .lines()
            .map(|line| {
                let data: Value = serde_json::from_str(line).unwrap();
                json!([data["source"], data["verb"], data["result"]])
            })
            .collect();
        assert_eq!(
            entries,
            [
                json!(["manager", "key-registration", "failed"]),
                json!(["manager", "key-registration", "partial"]),
                json!(["manager", "key-registration", "registered"]),
                json!(["keyboard", "workspace-switch", "refused"]),
                json!(["keyboard", "reload", "ok"]),
                json!(["manager", "key-registration", "failed"]),
                json!(["keyboard", "service", "refused"]),
                json!(["manager", "key-registration", "partial"]),
                json!(["manager", "key-registration", "registered"]),
                json!(["keyboard", "service", "ok"]),
                json!(["manager", "key-registration", "idle"]),
            ]
        );
        assert!(!contents.contains("Unknown Workspace"));
        assert!(!contents.contains("Private"));
    }

    #[test]
    fn a_new_focused_window_opens_in_the_previous_focus_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "test.editor", "Editor", 180, 120, 360, 260),
                observed_win(2, "test.mail", "Mail", 1100, 120, 360, 260),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, dir.path().join("desk-recovery.json"));
        let read = || Ok(rider_config(false));
        let mut config = Default::default();
        manager.tile(&mut config, read);
        let other_tile = frame_in(&desktop, 2);
        {
            let mut state = desktop.lock().unwrap();
            state.windows.push(observed_win(
                3,
                "test.editor",
                "Editor",
                1100,
                120,
                360,
                260,
            ));
            state.focused = Some(3);
        }
        manager.tile(&mut config, read);
        manager.tile(&mut config, read);

        let state = manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        let view = state.desks.view(&screens);
        assert_eq!(view.members[&3], "1");
        assert_eq!(state.desks.focus(), ("1", Some(3)));
        assert!(
            screens[0]
                .work_area
                .contains(frame_in(&desktop, 3).x, frame_in(&desktop, 3).y)
        );
        assert_eq!(frame_in(&desktop, 2), other_tile);
    }

    fn chat_rule_config() -> crate::tiling::TilingConfig {
        crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "rules": [{"bundleId": "test.chat", "manage": "tile", "workspace": "2"}]
        })))
        .unwrap()
    }

    struct ChatJourney {
        desktop: Arc<Mutex<IsolatedDesktopState>>,
        manager: Manager,
        notices: Arc<Mutex<Vec<crate::tiling::LayoutChange>>>,
        _dir: tempfile::TempDir,
    }

    fn chat_journey() -> ChatJourney {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![observed_win(1, "test.editor", "Editor", 180, 120, 360, 260)],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let mut manager =
            isolated_manager(desktop.clone(), obs, dir.path().join("desk-recovery.json"));
        let notices = Arc::new(Mutex::new(Vec::new()));
        let seen = notices.clone();
        manager.layout_announcer = Box::new(move |change| seen.lock().unwrap().push(change));
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        ChatJourney {
            desktop,
            manager,
            notices,
            _dir: dir,
        }
    }

    fn plain_config() -> crate::tiling::TilingConfig {
        crate::tiling::TilingConfig::from_namespace(Some(&json!({"inner": 0, "outer": 0}))).unwrap()
    }

    /// Opens a chat window, sends it to Workspace 2 and closes it there.
    fn chat_closed_on_workspace_2() -> ChatJourney {
        let journey = chat_journey();
        let mut config = Default::default();
        {
            let mut state = journey.desktop.lock().unwrap();
            state
                .windows
                .push(observed_win(3, "test.chat", "Chat", 300, 120, 360, 260));
            state.focused = Some(3);
        }
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        journey.manager.tile(&mut config, || Ok(plain_config()));
        {
            let mut state = journey.desktop.lock().unwrap();
            state.windows.retain(|window| window.id != 3);
            state.focused = Some(1);
        }
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey
    }

    fn open_chat(journey: &ChatJourney, id: crate::tiling::WindowId) {
        journey.desktop.lock().unwrap().windows.push(observed_win(
            id,
            "test.chat",
            "Chat",
            300,
            120,
            360,
            260,
        ));
    }

    #[test]
    fn a_reopened_app_returns_to_its_workspace_through_the_manager() {
        let journey = chat_closed_on_workspace_2();
        let mut config = Default::default();
        open_chat(&journey, 4);
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey.manager.tile(&mut config, || Ok(plain_config()));
        let state = journey.manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(state.desks.view(&screens).members[&4], "2");
        assert!(state.isolation.parked_frame(4).is_some());
    }

    fn floating_chat_config() -> crate::tiling::TilingConfig {
        crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "rules": [{"bundleId": "test.chat", "manage": "float"}]
        })))
        .unwrap()
    }

    fn chat_frame(journey: &ChatJourney, id: crate::tiling::WindowId) -> crate::tiling::Rect {
        let state = journey.desktop.lock().unwrap();
        state.windows.iter().find(|w| w.id == id).unwrap().frame
    }

    #[cfg(target_os = "linux")]
    fn writer_opens_before_gnome_shows_it(
        rules: Value,
    ) -> (
        Arc<crate::wayland::fake::Fake>,
        Manager,
        impl FnMut(&Manager),
        tempfile::TempDir,
    ) {
        use crate::wayland::fake::{desktop, display, frame, window};
        let dir = tempfile::tempdir().unwrap();
        let (fake, gnome) = desktop(vec![window(1, 40, "editor"), window(2, 41, "writer")]);
        *fake.displays.lock().unwrap() = vec![
            display(0, frame(0, 0, 1000, 800)),
            display(1, frame(1000, 0, 800, 500)),
        ];
        *fake.focused.lock().unwrap() = 1;
        let observation = Observation {
            displays: isolated_displays(),
            ..observation()
        };
        let manager = Manager::with_config(
            move || observation.clone(),
            || Ok(desks::Config::legacy()),
            Box::new(gnome),
        );
        let journal = dir.path().join("recovery.json");
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal));
            true
        });
        manager.refresh();
        let ruled = rules != json!([]);
        let mut config = Default::default();
        let mut tick = move |manager: &Manager| {
            let next = crate::tiling::TilingConfig::from_namespace(Some(
                &json!({"inner": 0, "outer": 0, "rules": rules}),
            ));
            for _ in 0..3 {
                manager.tile(&mut config, || Ok(next.clone().unwrap()));
            }
        };
        tick(&manager);
        if !ruled {
            *fake.focused.lock().unwrap() = 2;
            tick(&manager);
            manager
                .desk_command(DeskVerb::Send, Some("2"), false)
                .unwrap();
            tick(&manager);
        }
        fake.windows.lock().unwrap().retain(|window| window.id != 2);
        *fake.focused.lock().unwrap() = 1;
        tick(&manager);
        let mut opening = window(3, 41, "writer");
        opening.shown = Some(false);
        opening.frame = frame(0, 0, 0, 0);
        fake.windows.lock().unwrap().push(opening);
        tick(&manager);
        (fake, manager, tick, dir)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn nimble_follows_a_reopened_app_to_its_workspace_once_gnome_shows_it() {
        let (fake, manager, mut tick, _dir) = writer_opens_before_gnome_shows_it(json!([]));
        assert!(!fake.windows.lock().unwrap()[1].minimised);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");
        {
            let mut windows = fake.windows.lock().unwrap();
            windows[1].shown = Some(true);
            windows[1].frame = crate::wayland::fake::frame(200, 100, 640, 480);
        }
        *fake.focused.lock().unwrap() = 3;
        tick(&manager);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
        let windows = fake.windows.lock().unwrap();
        assert!(windows[0].minimised && !windows[1].minimised);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_rule_hides_a_window_before_gnome_shows_it() {
        let rules = json!([{"desktopId": "writer", "manage": "tile", "workspace": "2"}]);
        let (fake, manager, _, _dir) = writer_opens_before_gnome_shows_it(rules);
        assert!(fake.windows.lock().unwrap()[1].minimised);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");
    }

    #[test]
    fn a_reopened_floating_window_opens_where_its_closed_window_was() {
        let journey = chat_journey();
        let mut config = Default::default();
        let tick = |config: &mut _| {
            for _ in 0..3 {
                journey.manager.tile(config, || Ok(floating_chat_config()));
            }
        };
        tick(&mut config);
        open_chat(&journey, 3);
        journey.desktop.lock().unwrap().focused = Some(3);
        tick(&mut config);
        let corner = crate::tiling::Rect {
            x: 0,
            y: 20,
            width: 300,
            height: 200,
        };
        {
            let mut state = journey.desktop.lock().unwrap();
            state.windows.iter_mut().find(|w| w.id == 3).unwrap().frame = corner;
        }
        tick(&mut config);
        assert_eq!(chat_frame(&journey, 3), corner);
        {
            let mut state = journey.desktop.lock().unwrap();
            state.windows.retain(|window| window.id != 3);
            state.focused = Some(1);
        }
        tick(&mut config);
        open_chat(&journey, 4);
        journey.desktop.lock().unwrap().focused = Some(4);
        tick(&mut config);
        assert_eq!(chat_frame(&journey, 4), corner);
    }

    #[test]
    fn a_floating_window_closed_on_a_hidden_workspace_reopens_there_where_it_was() {
        let journey = chat_journey();
        let mut config = Default::default();
        let tick = |config: &mut _| {
            for _ in 0..3 {
                journey.manager.tile(config, || Ok(floating_chat_config()));
            }
        };
        tick(&mut config);
        open_chat(&journey, 3);
        journey.desktop.lock().unwrap().focused = Some(3);
        tick(&mut config);
        let corner = crate::tiling::Rect {
            x: 0,
            y: 20,
            width: 300,
            height: 200,
        };
        {
            let mut state = journey.desktop.lock().unwrap();
            state.windows.iter_mut().find(|w| w.id == 3).unwrap().frame = corner;
        }
        tick(&mut config);
        journey
            .manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        tick(&mut config);
        {
            let mut state = journey.desktop.lock().unwrap();
            state.windows.retain(|window| window.id != 3);
            state.focused = Some(1);
        }
        tick(&mut config);
        open_chat(&journey, 4);
        tick(&mut config);
        {
            let state = journey.manager.state.lock().unwrap();
            let screens = crate::tiling::screens(&isolated_displays());
            assert_eq!(state.desks.view(&screens).members[&4], "2");
        }
        journey
            .manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        tick(&mut config);
        assert_eq!(chat_frame(&journey, 4), corner);
    }

    #[test]
    fn an_app_opened_while_management_is_off_stays_where_it_is_when_it_comes_back() {
        let journey = chat_closed_on_workspace_2();
        let mut config = Default::default();
        journey.manager.management(false).unwrap();
        journey.manager.tile(&mut config, || Ok(plain_config()));
        open_chat(&journey, 4);
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey.manager.management(true).unwrap();
        journey.manager.tile(&mut config, || Ok(plain_config()));
        journey.manager.tile(&mut config, || Ok(plain_config()));
        let state = journey.manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(state.desks.view(&screens).members[&4], "1");
        assert!(state.isolation.parked_frame(4).is_none());
    }

    #[test]
    fn a_rule_sends_a_new_window_that_opens_without_focus_and_the_bar_names_where() {
        let ChatJourney {
            desktop,
            manager,
            notices,
            _dir,
        } = chat_journey();
        desktop.lock().unwrap().windows.push(observed_win(
            3,
            "test.chat",
            "Chat",
            300,
            120,
            360,
            260,
        ));
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        manager.tile(&mut config, || Ok(chat_rule_config()));
        assert_sent_and_hidden(&desktop, &manager, "2");

        let state = manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        let view = state.desks.view(&screens);
        assert_eq!(view.members[&3], "2");
        assert_eq!(view.members[&1], "1");
        assert_eq!(state.desks.focus(), ("1", Some(1)));
        assert_eq!(frame_in(&desktop, 1), screens[0].work_area);
        let sent: Vec<_> = notices
            .lock()
            .unwrap()
            .iter()
            .filter_map(|change| change.sent.clone())
            .collect();
        assert_eq!(
            sent,
            [crate::tiling::SentWindow {
                window: 3,
                app: "Chat".into(),
                workspace: "2".into(),
            }]
        );
    }

    #[test]
    fn a_window_a_rule_cannot_hide_yet_holds_back_no_other_window() {
        for (stale, x) in [(true, 1100), (false, 300)] {
            let ChatJourney {
                desktop,
                manager,
                notices: _,
                _dir,
            } = chat_journey();
            let mut config = Default::default();
            manager.tile(&mut config, || Ok(chat_rule_config()));
            {
                let mut desktop = desktop.lock().unwrap();
                for (id, x) in [(3, x), (4, 340)] {
                    desktop
                        .windows
                        .push(observed_win(id, "test.chat", "Chat", x, 120, 360, 260));
                }
                if stale {
                    desktop.stale.insert(3);
                } else {
                    desktop.unavailable.insert(3);
                }
            }
            let parked = |id| {
                let state = manager.state.lock().unwrap();
                state.isolation.parked_frame(id).is_some()
            };
            for _ in 0..2 {
                manager.tile(&mut config, || Ok(chat_rule_config()));
                if stale {
                    let mut desktop = desktop.lock().unwrap();
                    let window = desktop.windows.iter_mut().find(|w| w.id == 3).unwrap();
                    window.frame.x = x;
                }
            }
            assert!(parked(4) && !parked(3), "stale: {stale}");
            assert_eq!(snapshot(&manager)["deskMode"], "isolated");
            if stale {
                desktop.lock().unwrap().stale.clear();
                for _ in 0..2 {
                    manager.tile(&mut config, || Ok(chat_rule_config()));
                }
                assert!(parked(3) && parked(4));
            }
        }
    }

    #[test]
    fn a_hidden_workspace_refuses_keys_and_commands_but_opens_for_an_app_cut() {
        let ChatJourney {
            desktop,
            manager,
            notices,
            _dir,
        } = chat_journey();
        let saved = crate::runtime::known_displays::SavedDisplays::of(Some(&json!({
            "deskDisplays": {"top": "Studio Display"},
            "workspacesOnlyWhenConnected": ["top"],
        })));
        let config = desks::Config::parse(Some(&json!({"named": [
            {"name": "1"}, {"name": "Top", "label": "T"}, {"name": "3"}
        ]})))
        .unwrap()
        .with_saved(&saved);
        let screens = crate::tiling::screens(&isolated_displays());
        manager.update(|state| {
            state.desks.replace_config(config, &screens);
            true
        });
        let mut tiling = Default::default();
        manager.tile(&mut tiling, || Ok(plain_config()));
        let workspace = || manager.state.lock().unwrap().desks.focus().0.to_owned();
        assert_eq!(workspace(), "1");

        for verb in [DeskVerb::Switch, DeskVerb::Send, DeskVerb::SendAndFollow] {
            assert_eq!(
                manager.desk_command(verb, Some("top"), false),
                Err("T needs Studio Display.".into())
            );
        }
        assert_eq!(workspace(), "1");
        assert_eq!(desktop.lock().unwrap().focused, Some(1));
        let refused: Vec<_> = notices
            .lock()
            .unwrap()
            .iter()
            .filter_map(|change| Some((change.display.clone(), change.refused.clone()?)))
            .collect();
        assert_eq!(
            refused,
            vec![("ext".to_owned(), "T needs Studio Display".to_owned()); 3]
        );

        manager.desk_command(DeskVerb::Next, None, false).unwrap();
        assert_eq!(workspace(), "3");
        manager.switch_for_opens_on("top").unwrap();
        assert_eq!(workspace(), "Top");
        manager.tile(&mut tiling, || Ok(plain_config()));
        assert_eq!(workspace(), "Top");
        manager.desk_command(DeskVerb::Back, None, false).unwrap();
        assert_eq!(workspace(), "3");
        assert_eq!(
            manager.desk_command(DeskVerb::Back, None, false),
            Err("T needs Studio Display.".into())
        );
        manager
            .desk_command_toggled(DeskVerb::Switch, Some("3"), false, true)
            .unwrap();
        assert_eq!(workspace(), "3");
    }

    #[test]
    fn a_first_window_rule_sends_only_the_app_s_first_window_through_the_manager() {
        let ChatJourney {
            desktop,
            manager,
            _dir,
            ..
        } = chat_journey();
        let first = || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({
                "inner": 0,
                "outer": 0,
                "rules": [{
                    "bundleId": "test.chat", "manage": "tile", "workspace": "2", "windows": "first"
                }]
            })))
            .unwrap()
        };
        let open = |id| {
            desktop.lock().unwrap().windows.push(observed_win(
                id,
                "test.chat",
                "Chat",
                300,
                120,
                360,
                260,
            ));
        };
        let mut config = Default::default();
        open(3);
        manager.tile(&mut config, || Ok(first()));
        manager.tile(&mut config, || Ok(first()));
        open(4);
        manager.tile(&mut config, || Ok(first()));
        manager.tile(&mut config, || Ok(first()));

        let state = manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        let view = state.desks.view(&screens);
        assert_eq!(view.members[&3], "2");
        assert_eq!(view.members[&4], "1");
    }

    #[test]
    fn a_rule_sent_window_that_takes_focus_as_it_opens_shows_its_workspace() {
        let ChatJourney {
            desktop,
            manager,
            notices,
            _dir,
        } = chat_journey();
        {
            let mut state = desktop.lock().unwrap();
            state
                .windows
                .push(observed_win(3, "test.chat", "Chat", 300, 120, 360, 260));
            state.focused = Some(3);
        }
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        manager.tile(&mut config, || Ok(chat_rule_config()));

        let state = manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(state.desks.view(&screens).members[&3], "2");
        assert_eq!(state.desks.focus(), ("2", Some(3)));
        assert!(
            notices
                .lock()
                .unwrap()
                .iter()
                .all(|change| change.sent.is_none())
        );
    }

    #[test]
    fn a_new_window_that_shows_its_workspace_brings_that_whole_workspace_into_view() {
        let ChatJourney {
            desktop,
            manager,
            _dir,
            ..
        } = chat_journey();
        let mut config = Default::default();
        let mut tick = || {
            std::thread::sleep(std::time::Duration::from_millis(520));
            manager.tile(&mut config, || Ok(chat_rule_config()));
        };
        let open = |id, bundle: &str| {
            let mut state = desktop.lock().unwrap();
            state
                .windows
                .push(observed_win(id, bundle, bundle, 300, 120, 360, 260));
            state.focused = Some(id);
        };
        let parked = |id| {
            let state = manager.state.lock().unwrap();
            state.isolation.parked_frame(id).is_some()
        };
        open(5, "test.notes");
        tick();
        tick();
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        tick();
        assert!(!parked(1) && parked(5));

        open(3, "test.chat");
        tick();
        tick();
        assert_eq!(manager.state.lock().unwrap().desks.focus(), ("2", Some(3)));
        assert!(!parked(3));
        assert!(!parked(5), "the other window of Workspace 2 shows");
        assert!(parked(1), "Workspace 1 hides");
        assert_eq!(desktop.lock().unwrap().focused, Some(3));

        manager.desk_command(DeskVerb::Back, None, false).unwrap();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");
    }

    fn chat_rule_to(desk: &str) -> crate::tiling::TilingConfig {
        crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "rules": [{"bundleId": "test.chat", "manage": "tile", "workspace": desk}]
        })))
        .unwrap()
    }

    /// Opens a chat window without focus that a rule sends to `desk`, then chooses the
    /// bar's notice to bring it here.
    fn bring_back_a_window_sent_to(desk: &str) -> (Arc<Mutex<IsolatedDesktopState>>, Manager) {
        let ChatJourney {
            desktop, manager, ..
        } = chat_journey();
        desktop.lock().unwrap().windows.push(observed_win(
            3,
            "test.chat",
            "Chat",
            300,
            120,
            360,
            260,
        ));
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_to(desk)));
        manager.tile(&mut config, || Ok(chat_rule_to(desk)));
        assert_sent_and_hidden(&desktop, &manager, desk);
        manager.bring_window_here(3).unwrap();
        manager.tile(&mut config, || Ok(chat_rule_to(desk)));
        (desktop, manager)
    }

    /// The rule's tick put window 3 on `desk` and Workspace isolation hid it there, with
    /// nothing left showing on the Workspace you are on.
    fn assert_sent_and_hidden(
        desktop: &Arc<Mutex<IsolatedDesktopState>>,
        manager: &Manager,
        desk: &str,
    ) {
        let state = manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(state.desks.view(&screens).members[&3], desk);
        assert!(state.isolation.parked_frame(3).is_some());
        assert!(crate::tiling::isolation::hidden(
            frame_in(desktop, 3),
            &isolated_topology()
        ));
        assert_eq!(state.isolation_reason, None);
        assert_eq!(state.isolation_visibility, None);
    }

    fn assert_brought_here(desktop: &Arc<Mutex<IsolatedDesktopState>>, manager: &Manager) {
        let state = manager.state.lock().unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(state.desks.view(&screens).members[&3], "1");
        assert!(state.isolation.parked_frame(3).is_none());
        assert_eq!(state.desks.focus(), ("1", Some(3)));
        assert_eq!(desktop.lock().unwrap().focused, Some(3));
        assert!(frame_in(desktop, 3).x < 1000);
    }

    #[test]
    fn a_new_rule_from_this_window_reads_the_focused_window_and_the_rule_that_placed_it() {
        let ChatJourney {
            desktop, manager, ..
        } = chat_journey();
        {
            let mut state = desktop.lock().unwrap();
            state
                .windows
                .push(observed_win(3, "test.chat", "Chat", 300, 120, 360, 260));
            state.focused = Some(3);
        }
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        manager.tile(&mut config, || Ok(chat_rule_config()));
        let source = manager.rule_source().unwrap();
        assert_eq!(source.app_name, "Chat");
        assert_eq!(source.kind, crate::tiling::WindowKind::Normal);
        assert_eq!(
            source.placed_by,
            ["[[tiling.rules]] rule 1: tiles it, sends it to Workspace `2`"]
        );
    }

    #[test]
    fn a_new_rule_from_this_window_reads_a_dialog_or_fixed_size_window_nimble_does_not_list() {
        let ChatJourney {
            desktop, manager, ..
        } = chat_journey();
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        desktop.lock().unwrap().focused = Some(1);
        for (dialog, fixed_size, kind) in [
            (true, false, crate::tiling::WindowKind::Dialog),
            (false, true, crate::tiling::WindowKind::FixedSize),
        ] {
            let mut window = observed_win(0, "test.chat", "Chat", 300, 120, 360, 260);
            window.traits.title = "Settings".into();
            window.traits.dialog = dialog;
            window.traits.fixed_size = fixed_size;
            desktop.lock().unwrap().motion.unlisted = Some(window);
            let source = manager.rule_source().unwrap();
            assert_eq!(source.app_name, "Chat");
            assert_eq!(source.title, "Settings");
            assert_eq!(source.kind, kind);
        }
    }

    #[test]
    fn choosing_the_notice_brings_a_window_from_a_hidden_workspace_on_this_display() {
        let (desktop, manager) = bring_back_a_window_sent_to("2");
        assert_brought_here(&desktop, &manager);
    }

    #[test]
    fn choosing_the_notice_brings_a_window_from_a_hidden_workspace_on_another_display() {
        let (desktop, manager) = bring_back_a_window_sent_to("7");
        assert_brought_here(&desktop, &manager);
    }

    fn restart_in(desktop: &Arc<Mutex<IsolatedDesktopState>>, folder: &std::path::Path) -> Manager {
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, folder.join("desk-recovery.json"));
        manager.tiler.lock().unwrap().restart =
            crate::tiling::restart::Restart::open(folder.join("tiling-layout.json"));
        manager.refresh();
        manager
    }

    #[test]
    fn a_restart_keeps_the_window_in_the_middle_of_the_strip() {
        let dir = tempfile::tempdir().unwrap();
        let ChatJourney { desktop, .. } = chat_journey();
        desktop.lock().unwrap().windows = (1..=4)
            .map(|id| observed_win(id, "test.app", "App", 20, 50, 300, 300))
            .collect();
        desktop.lock().unwrap().focused = Some(2);
        let strip = || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({"layout": "scrolling"})))
                .unwrap()
        };
        let mut config = strip();
        let old = restart_in(&desktop, dir.path());
        for _ in 0..3 {
            old.tile(&mut config, || Ok(strip()));
        }
        let frames = || (1..=4).map(|id| frame_in(&desktop, id)).collect::<Vec<_>>();
        let before = frames();
        old.exit().unwrap();
        // Nothing is in front while Nimble starts.
        desktop.lock().unwrap().focused = None;

        let new = restart_in(&desktop, dir.path());
        for _ in 0..3 {
            new.tile(&mut config, || Ok(strip()));
        }
        assert_eq!(frames(), before);
    }

    #[test]
    fn reopening_nimble_shows_only_the_current_workspaces_windows() {
        let dir = tempfile::tempdir().unwrap();
        let ChatJourney { desktop, .. } = chat_journey();
        desktop.lock().unwrap().windows = (1..=2)
            .map(|id| observed_win(id, "test.app", "App", 20, 50, 300, 300))
            .collect();
        desktop.lock().unwrap().focused = Some(2);
        let mut config = rider_config(false);
        let old = restart_in(&desktop, dir.path());
        for _ in 0..2 {
            old.tile(&mut config, || Ok(rider_config(false)));
        }
        old.desk_command(DeskVerb::Send, Some("2"), false).unwrap();
        old.exit().unwrap();
        assert!(!crate::tiling::isolation::hidden(
            frame_in(&desktop, 2),
            &isolated_topology()
        ));

        let new = restart_in(&desktop, dir.path());
        new.update(|state| {
            state.requested = false;
            true
        });
        new.manage_at_launch(false, Ok(true), true);
        for _ in 0..4 {
            std::thread::sleep(std::time::Duration::from_millis(520));
            new.tile(&mut config, || Ok(rider_config(false)));
        }
        let state = new.state.lock().unwrap();
        assert_eq!(state.desks.focus().0, "1");
        assert_eq!(state.desks.previous(), "");
        assert_eq!(state.desks.member(2), Some("2"));
        assert!(state.isolation.parked_frame(1).is_none());
        assert!(state.isolation.parked_frame(2).is_some());
        assert_eq!(state.isolation_reason, None);
    }

    #[test]
    fn a_window_minimised_while_nimble_restarts_keeps_its_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let ChatJourney { desktop, .. } = chat_journey();
        desktop.lock().unwrap().windows = (1..=3)
            .map(|id| observed_win(id, "test.app", "App", 20, 50, 300, 300))
            .collect();
        let settle = |manager: &Manager| {
            for _ in 0..4 {
                std::thread::sleep(std::time::Duration::from_millis(520));
                manager.tile(&mut rider_config(false), || Ok(rider_config(false)));
            }
        };
        let minimise = |ids: &[crate::tiling::WindowId]| {
            desktop.lock().unwrap().hidden_or_protected = ids.iter().copied().collect();
        };
        let old = restart_in(&desktop, dir.path());
        settle(&old);
        for id in [2, 3] {
            desktop.lock().unwrap().focused = Some(id);
            settle(&old);
            old.desk_command(DeskVerb::Send, Some("2"), false).unwrap();
        }
        desktop.lock().unwrap().focused = Some(1);
        settle(&old);
        old.exit().unwrap();

        minimise(&[2, 3]);
        let second = restart_in(&desktop, dir.path());
        settle(&second);
        minimise(&[3]);
        settle(&second);
        assert_eq!(second.state.lock().unwrap().desks.member(2), Some("2"));
        assert_eq!(second.state.lock().unwrap().desks.focus().0, "1");
        second.exit().unwrap();

        let third = restart_in(&desktop, dir.path());
        settle(&third);
        minimise(&[]);
        settle(&third);
        let state = third.state.lock().unwrap();
        assert_eq!(state.desks.member(3), Some("2"));
    }

    #[test]
    fn windows_a_killed_nimble_gave_back_hide_when_another_workspace_shows() {
        let dir = tempfile::tempdir().unwrap();
        let ChatJourney { desktop, .. } = chat_journey();
        desktop.lock().unwrap().windows = (1..=2)
            .map(|id| observed_win(id, "test.app", "App", 20, 50, 300, 300))
            .collect();
        let mut config = rider_config(false);
        let old = restart_in(&desktop, dir.path());
        old.tile(&mut config, || Ok(rider_config(false)));
        old.desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        drop(old);

        let new = restart_in(&desktop, dir.path());
        for _ in 0..3 {
            new.tile(&mut config, || Ok(rider_config(false)));
        }
        new.desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        let state = new.state.lock().unwrap();
        for id in [1, 2] {
            assert!(state.isolation.parked_frame(id).is_some(), "window {id}");
        }
    }

    #[test]
    fn a_restart_keeps_the_workspace_a_user_moved_a_rule_sent_window_to() {
        let dir = tempfile::tempdir().unwrap();
        let layout = dir.path().join("tiling-layout.json");
        let journal = dir.path().join("desk-recovery.json");
        let ChatJourney {
            desktop,
            manager,
            _dir,
            ..
        } = chat_journey();
        manager.tiler.lock().unwrap().restart =
            crate::tiling::restart::Restart::open(layout.clone());
        {
            let mut state = desktop.lock().unwrap();
            state
                .windows
                .push(observed_win(3, "test.chat", "Chat", 300, 120, 360, 260));
            state.focused = Some(3);
        }
        let mut config = Default::default();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        manager.tile(&mut config, || Ok(chat_rule_config()));
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("1"), false)
            .unwrap();
        manager.tile(&mut config, || Ok(chat_rule_config()));
        let screens = crate::tiling::screens(&isolated_displays());
        {
            let state = manager.state.lock().unwrap();
            assert_eq!(state.desks.view(&screens).members[&3], "1");
            let mut tiler = manager.tiler.lock().unwrap();
            super::save_layout(&mut tiler, &state, &screens, "");
        }
        drop(manager);
        assert!(layout.exists());

        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let mut restarted = isolated_manager(desktop.clone(), obs, journal);
        let notices = Arc::new(Mutex::new(Vec::new()));
        let seen = notices.clone();
        restarted.layout_announcer = Box::new(move |change| seen.lock().unwrap().push(change));
        restarted.tiler.lock().unwrap().restart = crate::tiling::restart::Restart::open(layout);
        restarted.tile(&mut config, || Ok(chat_rule_config()));
        restarted.tile(&mut config, || Ok(chat_rule_config()));

        let state = restarted.state.lock().unwrap();
        assert_eq!(state.desks.view(&screens).members[&3], "1");
        assert!(
            notices
                .lock()
                .unwrap()
                .iter()
                .all(|change| change.sent.is_none())
        );
    }

    #[test]
    fn dragging_a_focused_excluded_window_joins_the_workspace_shown_on_the_destination() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![observed_win(
                2,
                "com.grabit.app",
                "Grab-it",
                180,
                120,
                360,
                260,
            )],
            hidden_or_protected: Default::default(),
            focused: Some(2),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            displays: isolated_displays(),
            ..observation()
        }));
        let manager = isolated_manager(desktop.clone(), obs, dir.path().join("desk-recovery.json"));
        let read = || {
            crate::tiling::TilingConfig::from_namespace(Some(&json!({
                "exclude": [{"bundleId":"com.grabit.app"}]
            })))
        };
        let mut config = Default::default();
        manager.tile(&mut config, read);
        manager
            .desk_command(DeskVerb::Switch, Some("7"), false)
            .unwrap();
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        let screens = crate::tiling::screens(&isolated_displays());
        assert_eq!(
            manager.state.lock().unwrap().desks.view(&screens).members[&2],
            "1"
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(2));

        let dragged = crate::tiling::Rect {
            x: 1130,
            ..frame_in(&desktop, 2)
        };
        desktop.lock().unwrap().windows[0].frame = dragged;
        manager.tile(&mut config, read);
        manager.tile(&mut config, read);

        let state = manager.state.lock().unwrap();
        let view = state.desks.view(&screens);
        assert_eq!(view.members[&2], "7");
        assert_eq!(view.selected["ext"], "1");
        assert_eq!(view.selected["int"], "7");
        assert_eq!(state.desks.focus(), ("7", Some(2)));
        assert_eq!(state.desks.snapshot(&screens)[6]["lastFocusedWindow"], 2);
        assert_eq!(
            state.desks.snapshot(&screens)[0]["lastFocusedWindow"],
            Value::Null
        );
        assert_eq!(frame_in(&desktop, 2), dragged);
        assert!(desktop.lock().unwrap().written.is_empty());
        drop(state);

        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        manager.tile(&mut config, read);
        let view = manager.state.lock().unwrap().desks.view(&screens);
        assert_eq!(view.members[&2], "2");
        assert_eq!(view.selected["ext"], "1");
    }

    #[test]
    fn excluded_windows_transfer_explicitly_and_release_safely_when_parked() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("desk-recovery.json");
        let grabit_initial = crate::tiling::Rect {
            x: 180,
            y: 120,
            width: 360,
            height: 260,
        };
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.mitchellh.ghostty", "Ghostty", 40, 40, 400, 400),
                observed_win(2, "com.grabit.app", "Grab-it", 180, 120, 360, 260),
                observed_win(3, "com.apple.Safari", "Safari", 560, 80, 400, 400),
            ],
            hidden_or_protected: Default::default(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: isolated_topology(),
            stale: Default::default(),
            unavailable: Default::default(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let obs = Arc::new(Mutex::new(Observation {
            supported: true,
            permission: true,
            displays: isolated_displays(),
            focused: Some("com.mitchellh.ghostty".into()),
        }));
        let tiling_state = Arc::new(Mutex::new(
            crate::tiling::TilingConfig::from_namespace(Some(&json!({
                "inner": 0,
                "outer": 0,
                "float": [{"bundleId": "com.grabit.app"}]
            })))
            .unwrap(),
        ));
        let obs_reader = obs.clone();
        let tiling_reader = tiling_state.clone();
        let manager = Manager::with_config(
            move || obs_reader.lock().unwrap().clone(),
            move || Ok(desks::Config::legacy()),
            Box::new(IsolatedFake(desktop.clone())),
        )
        .with_tiling(move || Ok(tiling_reader.lock().unwrap().clone()));
        manager.update(|state| {
            state.requested = true;
            state.isolation = Isolation::open(Ok(journal.clone()));
            true
        });
        manager.refresh();

        let mut config = tiling_state.lock().unwrap().clone();
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(frame_in(&desktop, 1).x >= 999);
        assert!(frame_in(&desktop, 2).x >= 999);

        desktop.lock().unwrap().hidden_or_protected.insert(2);
        desktop.lock().unwrap().written.clear();
        *tiling_state.lock().unwrap() = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "float": [{"bundleId": "com.grabit.app"}],
            "exclude": [{"bundleId": "com.grabit.app"}]
        })))
        .unwrap();
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        assert_eq!(snapshot(&manager)["deskMode"], "recoveryPending");
        assert!(desktop.lock().unwrap().written.iter().all(|m| m.id != 2));
        let pending = snapshot(&manager)["pendingExclusionReleases"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0]["bundleId"], "com.grabit.app");
        assert_eq!(pending[0]["workspace"], "1");
        assert!(frame_in(&desktop, 1).x >= 999);

        let attempts = desktop.lock().unwrap().written.len();
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        assert_eq!(desktop.lock().unwrap().written.len(), attempts);
        assert_eq!(snapshot(&manager)["deskMode"], "recoveryPending");

        desktop.lock().unwrap().hidden_or_protected.remove(&2);
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        assert!(
            frame_in(&desktop, 2).x >= 999,
            "still waiting for Try again"
        );
        manager.retry_exclusion_release().unwrap();
        assert!(frame_in(&desktop, 2).x < 999);
        assert_eq!(frame_in(&desktop, 2), grabit_initial);
        assert!(
            frame_in(&desktop, 1).x >= 999,
            "unrelated parked window must stay parked"
        );
        assert_eq!(
            snapshot(&manager)["pendingExclusionReleases"]
                .as_array()
                .unwrap()
                .len(),
            0
        );

        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        desktop.lock().unwrap().focused = Some(2);
        obs.lock().unwrap().focused = Some("com.grabit.app".into());
        manager.refresh();
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        let active_before = snapshot(&manager)["workspaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["focused"] == true)
            .unwrap()["name"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(active_before, "1");
        match manager.hook_focus() {
            hooks::Sample::Focused(focus) => {
                assert_eq!(focus.desk, "1");
                assert_eq!(focus.app, "Grab-it");
                assert_eq!(focus.bundle_id, "com.grabit.app");
            }
            _ => panic!("expected Focused hook sample for excluded app"),
        }

        desktop.lock().unwrap().written.clear();
        manager
            .desk_command(DeskVerb::Send, Some("2"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 2), grabit_initial);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");
        assert_ne!(desktop.lock().unwrap().focused, Some(2));
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(2));
        assert_eq!(frame_in(&desktop, 2), grabit_initial);
        manager
            .desk_command(DeskVerb::SendAndFollow, Some("1"), false)
            .unwrap();
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "1");
        assert_eq!(desktop.lock().unwrap().focused, Some(2));

        desktop.lock().unwrap().written.clear();
        let stale = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "float": [{"bundleId": "com.grabit.app"}]
        })))
        .unwrap();
        assert_eq!(
            manager.window_action(Action::Float, &stale),
            Err("Grab-it is excluded.".into())
        );
        assert!(desktop.lock().unwrap().written.is_empty());

        let placed = std::cell::Cell::new(false);
        let bench_err = manager
            .bench_frame(
                |_| Ok(2),
                || {
                    placed.set(true);
                    Ok(())
                },
            )
            .unwrap_err();
        assert_eq!(bench_err, "Excluded · not positioned");
        assert!(!placed.get());

        manager
            .desk_command(DeskVerb::MoveAllThenSwitch, Some("6"), false)
            .unwrap();
        assert_eq!(
            frame_in(&desktop, 2),
            crate::tiling::Rect {
                x: 1180,
                ..grabit_initial
            }
        );
        assert_eq!(desktop.lock().unwrap().focused, Some(2));
        let screens = crate::tiling::screens(&isolated_displays());
        let view = manager.state.lock().unwrap().desks.view(&screens);
        for id in [1, 2, 3] {
            assert_eq!(view.members[&id], "6");
        }
        desktop.lock().unwrap().written.clear();
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        assert!(desktop.lock().unwrap().written.iter().all(|m| m.id != 2));
        assert_eq!(frame_in(&desktop, 2).x, 1180);
        manager
            .desk_command(DeskVerb::MoveAllThenSwitch, Some("2"), false)
            .unwrap();
        assert_eq!(frame_in(&desktop, 2), grabit_initial);

        *tiling_state.lock().unwrap() = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "float": [{"bundleId": "com.grabit.app"}]
        })))
        .unwrap();
        manager.tile(&mut config, || Ok(tiling_state.lock().unwrap().clone()));
        manager
            .desk_command(DeskVerb::Switch, Some("1"), false)
            .unwrap();
        assert!(frame_in(&desktop, 2).x >= 999);
        *tiling_state.lock().unwrap() = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "inner": 0,
            "outer": 0,
            "exclude": [{"bundleId": "com.grabit.app"}]
        })))
        .unwrap();
        manager.recover(true).unwrap();
        assert!(frame_in(&desktop, 2).x < 999);
        assert_eq!(snapshot(&manager)["deskMode"], "focus");
    }

    #[test]
    fn run_loop_queue_runs_a_requested_tick_before_queued_input() {
        use std::time::Instant;

        let start = Instant::now();
        let mut queue = LoopQueue::new(start);
        assert!(matches!(queue.next_step(start, None, None), LoopStep::Tick));
        queue.finish_tick(start + std::time::Duration::from_secs(1));

        queue.push(Event::Key(7, true), start);
        queue.request_tick(start);
        assert!(matches!(queue.next_step(start, None, None), LoopStep::Tick));
        queue.finish_tick(start + std::time::Duration::from_secs(1));
        assert!(matches!(
            queue.next_step(start, None, None),
            LoopStep::Input(Event::Key(7, true))
        ));
    }

    #[test]
    fn run_loop_queue_prioritizes_inputs_coalesces_wakes_and_prevents_tick_starvation() {
        use std::sync::mpsc::channel;
        use std::time::{Duration, Instant};

        let start = Instant::now();
        let mut queue = LoopQueue::new(start);
        let (tx, rx) = channel();
        let (cmd_tx_1, _cmd_rx_1) = channel();
        let (cmd_tx_2, _cmd_rx_2) = channel();
        tx.send(Event::Wake).unwrap();
        tx.send(Event::Wake).unwrap();
        tx.send(Event::Key(1, true)).unwrap();
        tx.send(Event::Wake).unwrap();
        tx.send(Event::Command(Action::Layout, cmd_tx_1)).unwrap();
        tx.send(Event::Command(Action::Float, cmd_tx_2)).unwrap();
        assert!(queue.drain_ready(&rx, start));

        assert!(matches!(
            queue.next_step(start, None, None),
            LoopStep::Input(Event::Key(1, true))
        ));
        assert!(matches!(
            queue.next_step(start, None, None),
            LoopStep::Input(Event::Command(Action::Layout, _))
        ));
        assert!(matches!(
            queue.next_step(start, None, None),
            LoopStep::Input(Event::Command(Action::Float, _))
        ));
        assert!(matches!(queue.next_step(start, None, None), LoopStep::Tick));

        let next_tick = start + Duration::from_millis(250);
        queue.finish_tick(next_tick);
        assert!(matches!(
            queue.next_step(start + Duration::from_millis(10), None, None),
            LoopStep::Wait(until) if until == next_tick
        ));

        for id in 0..=MAX_INPUTS_BEFORE_DUE_TICK {
            queue.push(Event::Key(id as u32, true), next_tick);
        }
        for id in 0..MAX_INPUTS_BEFORE_DUE_TICK {
            assert!(matches!(
                queue.next_step(next_tick, None, None),
                LoopStep::Input(Event::Key(found, true)) if found == id as u32
            ));
        }
        assert!(matches!(
            queue.next_step(next_tick, None, None),
            LoopStep::Tick
        ));
        let deferred_start = next_tick + Duration::from_millis(500);
        queue.finish_tick(deferred_start);
        assert!(matches!(
            queue.next_step(next_tick, None, None),
            LoopStep::Input(Event::Key(found, true))
                if found == MAX_INPUTS_BEFORE_DUE_TICK as u32
        ));

        queue.push(Event::Key(99, true), deferred_start);
        queue.push(Event::Key(100, true), deferred_start);
        assert!(matches!(
            queue.next_step(deferred_start, None, None),
            LoopStep::Input(Event::Key(99, true))
        ));
        assert!(matches!(
            queue.next_step(deferred_start + MAX_TICK_DEFER, None, None),
            LoopStep::Tick
        ));
        assert!(matches!(
            queue.next_step(deferred_start + MAX_TICK_DEFER, None, None),
            LoopStep::Input(Event::Key(100, true))
        ));
    }

    #[test]
    fn active_tick_reads_tiling_and_checks_isolation_once_per_pass() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct CountingDesktop {
            isolation_calls: Arc<AtomicUsize>,
        }

        impl crate::tiling::Desktop for CountingDesktop {
            fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
                Ok(Vec::new())
            }

            fn apply(&mut self, _: &[crate::tiling::Move]) {}

            fn isolation_topology(&self) -> Result<Topology, String> {
                self.isolation_calls.fetch_add(1, Ordering::Relaxed);
                Ok(isolated_topology())
            }

            fn recovery_topology(&self) -> Result<Topology, String> {
                Ok(isolated_topology())
            }
        }

        let isolation_calls = Arc::new(AtomicUsize::new(0));
        let settings_calls = Arc::new(AtomicUsize::new(0));
        let tiling_reader_calls = Arc::new(AtomicUsize::new(0));
        let tiling_reader_count = tiling_reader_calls.clone();
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: isolated_displays(),
            },
            || Ok(desks::Config::legacy()),
            Box::new(CountingDesktop {
                isolation_calls: isolation_calls.clone(),
            }),
        )
        .with_tiling(move || {
            tiling_reader_count.fetch_add(1, Ordering::Relaxed);
            Ok(crate::tiling::TilingConfig::default())
        });
        manager.update(|state| {
            state.requested = true;
            true
        });

        let mut config = crate::tiling::TilingConfig::default();
        let count = settings_calls.clone();
        manager.tick(true, &mut config, move || {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(crate::tiling::TilingConfig::default())
        });

        assert_eq!(settings_calls.load(Ordering::Relaxed), 1);
        assert_eq!(tiling_reader_calls.load(Ordering::Relaxed), 0);
        assert_eq!(isolation_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_tick_reads_the_display_settings_once_for_the_names_and_the_workspaces() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let shared_reads = Arc::new(AtomicUsize::new(0));
        let desk_reads = Arc::new(AtomicUsize::new(0));
        let name_reads = Arc::new(AtomicUsize::new(0));
        let studio = crate::runtime::known_displays::KnownDisplay {
            id: "gone".into(),
            name: "Studio".into(),
            ..Default::default()
        };
        let workspaces = desks::Config::parse(Some(&json!({"named": [{"name": "Code"}]}))).unwrap();
        let (count_shared, count_desks, count_names) =
            (shared_reads.clone(), desk_reads.clone(), name_reads.clone());
        let (known, shared_workspaces) = (vec![studio.clone()], workspaces.clone());
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: isolated_displays(),
            },
            move || {
                count_desks.fetch_add(1, Ordering::Relaxed);
                Ok(desks::Config::legacy())
            },
            Box::new(TestDesktop),
        )
        .with_known_displays(move || {
            count_names.fetch_add(1, Ordering::Relaxed);
            Vec::new()
        })
        .with_tick_config(move |with_workspaces| {
            count_shared.fetch_add(1, Ordering::Relaxed);
            TickConfig {
                known: known.clone(),
                desks: with_workspaces.then(|| Ok(shared_workspaces.clone())),
            }
        });
        manager.update(|state| {
            state.requested = true;
            true
        });
        desk_reads.store(0, Ordering::Relaxed);
        let mut config = crate::tiling::TilingConfig::default();

        manager.tick(true, &mut config, || {
            Ok(crate::tiling::TilingConfig::default())
        });

        assert_eq!(shared_reads.load(Ordering::Relaxed), 1);
        assert_eq!(desk_reads.load(Ordering::Relaxed), 0);
        assert_eq!(name_reads.load(Ordering::Relaxed), 0);
        {
            let state = manager.state.lock().unwrap();
            assert_eq!(state.desks.config, workspaces);
            assert_eq!(state.known_displays.as_deref(), Some(&[studio][..]));
        }

        manager.tick(false, &mut config, || {
            Ok(crate::tiling::TilingConfig::default())
        });

        assert_eq!(shared_reads.load(Ordering::Relaxed), 2);
        assert_eq!(desk_reads.load(Ordering::Relaxed), 0);
        assert_eq!(name_reads.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_shortcut_uses_the_display_names_the_last_tick_read() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let (manager, focused, _) = focus_counting_manager(true);
        let name_reads = Arc::new(AtomicUsize::new(0));
        let count = name_reads.clone();
        let manager = manager.with_known_displays(move || {
            count.fetch_add(1, Ordering::Relaxed);
            vec![crate::runtime::known_displays::KnownDisplay {
                id: "gone".into(),
                name: "Studio".into(),
                ..Default::default()
            }]
        });
        let mut config = crate::tiling::TilingConfig::default();

        for workspace in ["2", "1"] {
            manager
                .desk_command(DeskVerb::Switch, Some(workspace), false)
                .unwrap();
        }
        assert_eq!(name_reads.swap(0, Ordering::Relaxed), 2);

        for _ in 0..2 {
            manager.tick(true, &mut config, || {
                Ok(crate::tiling::TilingConfig::default())
            });
        }
        assert_eq!(name_reads.swap(0, Ordering::Relaxed), 2);
        manager
            .window_action(
                Action::Focus(crate::tiling::actions::Direction::Right),
                &config,
            )
            .unwrap();
        assert_eq!(*focused.lock().unwrap(), Some(2));
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();

        assert_eq!(name_reads.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn active_tick_reports_a_changed_tiling_config() {
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: isolated_displays(),
            },
            || Ok(desks::Config::legacy()),
            Box::new(TestDesktop),
        );
        manager.update(|state| {
            state.requested = true;
            true
        });
        let revision = || manager.state.lock().unwrap().revision;
        let mut config = crate::tiling::TilingConfig::default();
        manager.tick(true, &mut config, || {
            Ok(crate::tiling::TilingConfig::default())
        });
        manager.tick(true, &mut config, || {
            Ok(crate::tiling::TilingConfig::default())
        });
        let steady = revision();

        let changed = crate::tiling::TilingConfig {
            accordion_padding: 41,
            ..Default::default()
        };
        let next = changed.clone();
        manager.tick(true, &mut config, move || Ok(next));

        assert!(revision() > steady);
        assert_eq!(manager.state.lock().unwrap().tiling_config, changed);
    }

    struct NoticeJourney {
        manager: Arc<Manager>,
        notices: Arc<Mutex<Vec<(crate::tiling::LayoutChange, bool)>>>,
        config: crate::tiling::TilingConfig,
    }

    impl NoticeJourney {
        fn start() -> Self {
            let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
                minimised: None,
                windows: vec![
                    observed_win(1, "com.example.Editor", "Editor", 20, 50, 300, 300),
                    observed_win(2, "com.example.Editor", "Editor", 320, 50, 300, 300),
                ],
                hidden_or_protected: Default::default(),
                focused: Some(1),
                raised: Vec::new(),
                closed: Vec::new(),
                topology: isolated_topology(),
                stale: Default::default(),
                unavailable: Default::default(),
                permission_lost: false,
                fresh_snapshot: true,
                refuse_parking: None,
                written: Vec::new(),
                scans: 0,
                away: false,
                motion: Motion::default(),
            }));
            let notices = Arc::new(Mutex::new(Vec::new()));
            let seen = notices.clone();
            let manager = Arc::new_cyclic(|weak: &std::sync::Weak<Manager>| {
                let weak = weak.clone();
                let mut manager = Manager::with_config(
                    || Observation {
                        displays: isolated_displays(),
                        ..observation()
                    },
                    || Ok(desks::Config::legacy()),
                    Box::new(IsolatedFake(desktop)),
                );
                manager.layout_announcer = Box::new(move |change| {
                    let unlocked = weak.upgrade().is_some_and(|manager| {
                        manager.state.try_lock().is_ok() && manager.tiler.try_lock().is_ok()
                    });
                    seen.lock().unwrap().push((change, unlocked));
                });
                manager
            });
            manager.update(|state| {
                state.requested = true;
                true
            });
            let mut journey = Self {
                manager,
                notices,
                config: Default::default(),
            };
            journey.check(false);
            journey.check(true);
            assert_eq!(journey.announced(), []);
            journey
        }

        fn check(&mut self, refresh: bool) {
            let settings = self.config.clone();
            self.manager
                .tick(refresh, &mut self.config, move || Ok(settings));
        }

        fn announced(&self) -> Vec<(crate::tiling::tree::Mode, crate::tiling::tree::Mode)> {
            let notices = std::mem::take(&mut *self.notices.lock().unwrap());
            assert!(
                notices.iter().all(|(_, unlocked)| *unlocked),
                "a notice went out while the manager held a lock"
            );
            notices
                .into_iter()
                .map(|(change, _)| (change.previous, change.layout))
                .collect()
        }
    }

    #[test]
    fn a_layout_shortcut_announces_the_change_once_without_holding_a_lock() {
        use crate::tiling::tree::Mode;

        let mut journey = NoticeJourney::start();
        journey
            .manager
            .window_action(Action::CycleLayout, &journey.config)
            .unwrap();
        assert_eq!(journey.announced(), [(Mode::Tiles, Mode::Accordion)]);
        journey
            .manager
            .window_action(Action::SetLayout(Mode::Tiles), &journey.config)
            .unwrap();
        assert_eq!(journey.announced(), [(Mode::Accordion, Mode::Tiles)]);
        journey
            .manager
            .window_action(Action::SetLayout(Mode::Tiles), &journey.config)
            .unwrap();
        journey.check(false);
        journey.check(true);
        assert_eq!(journey.announced(), []);
    }

    /// Pins which closing steps each manager command takes: whether it saves the
    /// layout, announces a layout change and wakes the manager loop.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn each_manager_command_keeps_its_own_closing_steps() {
        use crate::tiling::tree::Mode;

        let mut journey = NoticeJourney::start();
        let dir = tempfile::tempdir().unwrap();
        let layout = dir.path().join("layout.json");
        journey.manager.tiler.lock().unwrap().restart =
            crate::tiling::restart::Restart::open(layout.clone());
        let (tx, events) = std::sync::mpsc::channel();
        journey.manager.events.set(tx).ok().unwrap();
        let woke = || {
            let mut woke = false;
            while let Ok(event) = events.try_recv() {
                woke |= matches!(event, Event::Wake);
            }
            woke
        };
        let saved = || {
            let saved = layout.exists();
            let _ = std::fs::remove_file(&layout);
            saved
        };
        let manager = journey.manager.clone();
        let config = journey.config.clone();

        // window_action: a layout shortcut saves and announces; no shortcut wakes.
        manager.window_action(Action::CycleLayout, &config).unwrap();
        assert_eq!(
            (saved(), journey.announced(), woke()),
            (true, vec![(Mode::Tiles, Mode::Accordion)], false)
        );
        manager.window_action(Action::Next, &config).unwrap();
        assert_eq!(
            (saved(), journey.announced(), woke()),
            (false, vec![], false)
        );

        // set_bar_workspace_layout: always saves, announces and wakes.
        manager
            .set_bar_workspace_layout("1", Some(Mode::Tiles))
            .unwrap();
        assert_eq!(
            (saved(), journey.announced(), woke()),
            (true, vec![(Mode::Accordion, Mode::Tiles)], true)
        );

        // set_bench_layout: always saves and wakes, and never announces.
        manager.set_bench_layout("1", Mode::Accordion).unwrap();
        assert_eq!((saved(), journey.announced(), woke()), (true, vec![], true));

        // execute_desk_action: never saves or announces, and wakes unless a Bench asked.
        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(
            (saved(), journey.announced(), woke()),
            (false, vec![], true)
        );
        manager
            .desk_action(DeskVerb::Switch, Some("1"), true, |_| Ok(None))
            .unwrap();
        assert_eq!(
            (saved(), journey.announced(), woke()),
            (false, vec![], false)
        );

        // tile_state: announces a layout change it finds through tick(), and leaves
        // waking to the loop.
        let displays = crate::tiling::screens(&isolated_displays());
        manager
            .tiler
            .lock()
            .unwrap()
            .change_workspace_mode(&displays, &config, "1", Some(Mode::Tiles))
            .unwrap();
        journey.check(false);
        assert_eq!(
            (journey.announced(), woke()),
            (vec![(Mode::Accordion, Mode::Tiles)], false)
        );
    }

    #[test]
    fn a_layout_change_found_by_a_check_is_announced_once_without_holding_a_lock() {
        use crate::tiling::tree::Mode;

        let mut journey = NoticeJourney::start();
        let displays = crate::tiling::screens(&isolated_displays());
        for (refresh, previous, layout) in [
            (false, Mode::Tiles, Mode::Accordion),
            (true, Mode::Accordion, Mode::Tiles),
        ] {
            journey
                .manager
                .tiler
                .lock()
                .unwrap()
                .change_workspace_mode(&displays, &journey.config, "1", Some(layout))
                .unwrap();
            journey.check(refresh);
            assert_eq!(journey.announced(), [(previous, layout)]);
            journey.check(refresh);
            assert_eq!(journey.announced(), []);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn a_layout_chosen_in_the_bar_is_announced_once_without_holding_a_lock() {
        use crate::tiling::tree::Mode;

        let mut journey = NoticeJourney::start();
        journey
            .manager
            .set_bar_workspace_layout("1", Some(Mode::Accordion))
            .unwrap();
        assert_eq!(journey.announced(), [(Mode::Tiles, Mode::Accordion)]);
        journey.check(false);
        assert_eq!(journey.announced(), []);
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[test]
    fn the_bar_says_why_a_layout_cannot_change() {
        use crate::tiling::tree::Mode;

        let journey = NoticeJourney::start();
        let refusal = |change: fn(&mut State)| {
            journey.manager.update(|state| {
                state.requested = true;
                state.paused = false;
                state.workspace_edit_pending = true;
                change(state);
                true
            });
            journey
                .manager
                .set_bar_workspace_layout("1", Some(Mode::Accordion))
                .unwrap_err()
        };
        let off = "Turn on and resume window management first.";
        assert_eq!(refusal(|_| {}), EDIT_PENDING);
        assert_eq!(refusal(|state| state.paused = true), off);
        assert_eq!(refusal(|state| state.requested = false), off);
        assert_eq!(
            refusal(|state| {
                state.workspace_edit_pending = false;
                state.paused = true;
            }),
            off
        );
        assert_eq!(journey.announced(), []);
    }

    #[test]
    fn layout_change_finishes_after_manager_state_unlocks_on_workspace_switch() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        type EndHook = Arc<std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>>;

        struct GuardedDesktop {
            on_end: EndHook,
            windows: Vec<crate::tiling::Observed>,
            focused: crate::tiling::WindowId,
        }

        impl crate::tiling::Desktop for GuardedDesktop {
            fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
                Ok(self.windows.clone())
            }

            fn apply(&mut self, _: &[crate::tiling::Move]) {}

            fn focused(&self) -> Result<crate::tiling::WindowId, String> {
                Ok(self.focused)
            }

            fn focus(&self, _: crate::tiling::WindowId) -> Result<(), String> {
                Ok(())
            }

            fn layout_change(&self) -> Option<crate::highlight::LayoutChange> {
                let hook = self.on_end.lock().unwrap().take()?;
                Some(crate::highlight::test_layout_change(hook))
            }
        }

        let on_end: EndHook = Arc::new(std::sync::Mutex::new(None));
        let windows = vec![observed_win(
            1,
            "com.example.Alpha",
            "Alpha",
            0,
            0,
            800,
            600,
        )];
        let manager = Arc::new(Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: isolated_displays(),
            },
            || Ok(desks::Config::legacy()),
            Box::new(GuardedDesktop {
                on_end: on_end.clone(),
                windows,
                focused: 1,
            }),
        ));
        manager.update(|state| {
            state.requested = true;
            true
        });
        let unlocked = Arc::new(AtomicBool::new(false));
        let desk_updated = Arc::new(AtomicBool::new(false));
        let probe_manager = manager.clone();
        let probe_unlocked = unlocked.clone();
        let probe_desk = desk_updated.clone();
        *on_end.lock().unwrap() = Some(Box::new(move || {
            if let Ok(state) = probe_manager.state.try_lock() {
                probe_unlocked.store(true, Ordering::SeqCst);
                probe_desk.store(state.desks.focus().0 == "2", Ordering::SeqCst);
            }
        }));

        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert!(unlocked.load(Ordering::SeqCst));
        assert!(desk_updated.load(Ordering::SeqCst));
    }

    #[test]
    fn crossing_displays_with_focus_updates_the_focused_workspace_at_once() {
        let screens = json!([
            {
                "id": "A",
                "name": "Left",
                "primary": true,
                "workArea": {"x": 0, "y": 0, "width": 900, "height": 600}
            },
            {
                "id": "B",
                "name": "Right",
                "primary": false,
                "workArea": {"x": 900, "y": 0, "width": 900, "height": 600}
            }
        ]);
        let desks_config = desks::Config::parse(Some(&json!({
            "named": [
                {"name": "Code", "display": "A"},
                {"name": "Web", "display": "B"}
            ]
        })))
        .unwrap();
        let desktop = Arc::new(Mutex::new(IsolatedDesktopState {
            minimised: None,
            windows: vec![
                observed_win(1, "com.example.Code", "Code", 20, 20, 400, 400),
                observed_win(2, "com.example.Web", "Web", 920, 20, 400, 400),
            ],
            hidden_or_protected: std::collections::BTreeSet::new(),
            focused: Some(1),
            raised: Vec::new(),
            closed: Vec::new(),
            topology: vec![
                (
                    1,
                    crate::tiling::Rect {
                        x: 0,
                        y: 0,
                        width: 900,
                        height: 600,
                    },
                ),
                (
                    2,
                    crate::tiling::Rect {
                        x: 900,
                        y: 0,
                        width: 900,
                        height: 600,
                    },
                ),
            ],
            stale: std::collections::BTreeSet::new(),
            unavailable: std::collections::BTreeSet::new(),
            permission_lost: false,
            fresh_snapshot: true,
            refuse_parking: None,
            written: Vec::new(),
            scans: 0,
            away: false,
            motion: Motion::default(),
        }));
        let manager = Manager::with_config(
            move || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: screens.clone(),
            },
            move || Ok(desks_config.clone()),
            Box::new(IsolatedFake(desktop.clone())),
        );
        manager.update(|state| {
            state.requested = true;
            true
        });
        let mut config = crate::tiling::TilingConfig::default();
        for _ in 0..3 {
            manager.tick(true, &mut config, || {
                Ok(crate::tiling::TilingConfig::default())
            });
        }
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "Code");
        manager
            .window_action(
                Action::Focus(crate::tiling::actions::Direction::Right),
                &config,
            )
            .unwrap();
        assert_eq!(desktop.lock().unwrap().focused, Some(2));
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "Web");
    }

    #[derive(Clone, Default)]
    struct FocusReads {
        focused: Arc<std::sync::atomic::AtomicUsize>,
        focused_app: Arc<std::sync::atomic::AtomicUsize>,
        focus_owner: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl FocusReads {
        fn take(&self) -> (usize, usize, usize) {
            use std::sync::atomic::Ordering;
            (
                self.focused.swap(0, Ordering::Relaxed),
                self.focused_app.swap(0, Ordering::Relaxed),
                self.focus_owner.swap(0, Ordering::Relaxed),
            )
        }
    }

    struct FocusCountingDesktop {
        windows: Vec<crate::tiling::Observed>,
        focused: Arc<Mutex<Option<crate::tiling::WindowId>>>,
        reads: FocusReads,
    }

    impl FocusCountingDesktop {
        fn owner(id: crate::tiling::WindowId) -> crate::tiling::FocusOwner {
            crate::tiling::FocusOwner {
                app: 100 + id as i32,
                window: Some(id),
            }
        }
    }

    impl crate::tiling::Desktop for FocusCountingDesktop {
        fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
            Ok(self.windows.clone())
        }

        fn apply(&mut self, _: &[crate::tiling::Move]) {}

        fn focused(&self) -> Result<crate::tiling::WindowId, String> {
            use std::sync::atomic::Ordering;
            self.reads.focused.fetch_add(1, Ordering::Relaxed);
            self.focused
                .lock()
                .unwrap()
                .ok_or_else(|| "No eligible focused window.".into())
        }

        fn focused_window_app(&self) -> Option<crate::tiling::FocusedWindowApp> {
            use std::sync::atomic::Ordering;
            self.reads.focused_app.fetch_add(1, Ordering::Relaxed);
            let id = (*self.focused.lock().unwrap())?;
            let window = self.windows.iter().find(|window| window.id == id)?;
            Some(crate::tiling::FocusedWindowApp {
                window: Some(id),
                name: Some(window.app_name.to_string()),
                bundle_id: window.bundle_id.as_deref().map(str::to_owned),
                app_ids: Vec::new(),
            })
        }

        fn focus_owner(&self) -> Option<crate::tiling::FocusOwner> {
            use std::sync::atomic::Ordering;
            self.reads.focus_owner.fetch_add(1, Ordering::Relaxed);
            (*self.focused.lock().unwrap()).map(Self::owner)
        }

        fn focus_owner_of(&self, id: crate::tiling::WindowId) -> Option<crate::tiling::FocusOwner> {
            Some(Self::owner(id))
        }

        fn focus(&self, id: crate::tiling::WindowId) -> Result<(), String> {
            *self.focused.lock().unwrap() = Some(id);
            Ok(())
        }
    }

    fn focus_counting_manager(
        requested: bool,
    ) -> (
        Manager,
        Arc<Mutex<Option<crate::tiling::WindowId>>>,
        FocusReads,
    ) {
        let focused = Arc::new(Mutex::new(Some(1)));
        let reads = FocusReads::default();
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: isolated_displays(),
            },
            || Ok(desks::Config::legacy()),
            Box::new(FocusCountingDesktop {
                windows: vec![
                    observed_win(1, "com.example.Alpha", "Alpha", 0, 20, 500, 760),
                    observed_win(2, "com.example.Beta", "Beta", 500, 20, 500, 760),
                ],
                focused: focused.clone(),
                reads: reads.clone(),
            }),
        );
        manager.update(|state| {
            state.requested = requested;
            true
        });
        (manager, focused, reads)
    }

    fn focus_seen_by(manager: &Manager) -> [Option<crate::tiling::WindowId>; 3] {
        let hook = match manager.hook_focus() {
            hooks::Sample::Focused(focus) => focus.window,
            _ => None,
        };
        let state = manager.state.lock().unwrap();
        [
            state.desks.focus().1,
            state.focused_window_app.as_ref().and_then(|app| app.window),
            hook,
        ]
    }

    #[test]
    fn an_active_tick_reads_the_focus_once() {
        let (manager, focused, reads) = focus_counting_manager(true);
        let mut config = crate::tiling::TilingConfig::default();
        let mut tick = || {
            manager.tick(true, &mut config, || {
                Ok(crate::tiling::TilingConfig::default())
            })
        };
        tick();
        reads.take();

        let sample = tick();

        assert_eq!(reads.take(), (1, 0, 0));
        assert!(
            matches!(&sample, hooks::Sample::Focused(focus) if focus.window == Some(1) && focus.app == "Alpha"),
        );
        assert_eq!(focus_seen_by(&manager), [Some(1); 3]);

        *focused.lock().unwrap() = Some(2);
        reads.take();
        let sample = tick();

        assert_eq!(reads.take(), (1, 0, 1));
        assert!(
            matches!(&sample, hooks::Sample::Focused(focus) if focus.window == Some(2) && focus.app == "Beta"),
        );
        let state = manager.state.lock().unwrap();
        assert_eq!(state.desks.focus().1, Some(2));
        assert_eq!(
            state
                .focused_window_app
                .as_ref()
                .and_then(|app| app.name.as_deref()),
            Some("Beta")
        );
    }

    #[test]
    fn a_tick_with_no_focused_window_still_reads_the_focused_app() {
        let (manager, focused, reads) = focus_counting_manager(true);
        let mut config = crate::tiling::TilingConfig::default();
        let mut tick = || {
            manager.tick(true, &mut config, || {
                Ok(crate::tiling::TilingConfig::default())
            })
        };
        tick();
        *focused.lock().unwrap() = None;
        reads.take();

        tick();

        assert_eq!(reads.take(), (1, 1, 1));
        assert!(manager.state.lock().unwrap().focused_window_app.is_none());
    }

    #[test]
    fn a_tick_that_leaves_windows_alone_reads_the_focused_app_from_the_desktop() {
        let (manager, _, reads) = focus_counting_manager(false);
        let mut config = crate::tiling::TilingConfig::default();

        manager.tick(true, &mut config, || {
            Ok(crate::tiling::TilingConfig::default())
        });

        let (_, focused_app, _) = reads.take();
        assert_eq!(focused_app, 1);
        assert_eq!(
            manager
                .state
                .lock()
                .unwrap()
                .focused_window_app
                .as_ref()
                .and_then(|app| app.window),
            Some(1)
        );
    }

    #[test]
    fn a_tick_that_reads_no_focus_does_not_reuse_the_focus_of_an_earlier_tick() {
        let (manager, focused, _) = focus_counting_manager(true);
        let mut config = crate::tiling::TilingConfig::default();
        let mut tick = || {
            manager.tick(true, &mut config, || {
                Ok(crate::tiling::TilingConfig::default())
            })
        };
        tick();
        assert_eq!(focus_seen_by(&manager), [Some(1); 3]);
        *focused.lock().unwrap() = Some(2);
        manager.update(|state| {
            state.requested = false;
            true
        });

        tick();

        assert_eq!(
            manager
                .state
                .lock()
                .unwrap()
                .focused_window_app
                .as_ref()
                .and_then(|app| app.window),
            Some(2)
        );
    }

    #[test]
    fn a_workspace_switch_reuses_the_confirmed_focus_without_extra_focus_reads() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct CountingDesktop {
            windows: Vec<crate::tiling::Observed>,
            focused: std::sync::Mutex<crate::tiling::WindowId>,
            focus_reads: Arc<AtomicUsize>,
            focused_app_reads: Arc<AtomicUsize>,
            focus_owner_reads: Arc<AtomicUsize>,
        }

        impl crate::tiling::Desktop for CountingDesktop {
            fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
                Ok(self.windows.clone())
            }

            fn apply(&mut self, _: &[crate::tiling::Move]) {}

            fn focused(&self) -> Result<crate::tiling::WindowId, String> {
                self.focus_reads.fetch_add(1, Ordering::Relaxed);
                Ok(*self.focused.lock().unwrap())
            }

            fn confirms_focus(&self) -> bool {
                true
            }

            fn focus(&self, id: crate::tiling::WindowId) -> Result<(), String> {
                *self.focused.lock().unwrap() = id;
                Ok(())
            }

            fn focused_window_app(&self) -> Option<crate::tiling::FocusedWindowApp> {
                self.focused_app_reads.fetch_add(1, Ordering::Relaxed);
                None
            }

            fn focus_owner(&self) -> Option<crate::tiling::FocusOwner> {
                self.focus_owner_reads.fetch_add(1, Ordering::Relaxed);
                None
            }

            fn focus_owner_of(
                &self,
                id: crate::tiling::WindowId,
            ) -> Option<crate::tiling::FocusOwner> {
                Some(crate::tiling::FocusOwner {
                    app: 100 + id as i32,
                    window: Some(id),
                })
            }
        }

        let focus_reads = Arc::new(AtomicUsize::new(0));
        let focused_app_reads = Arc::new(AtomicUsize::new(0));
        let focus_owner_reads = Arc::new(AtomicUsize::new(0));
        let windows = vec![
            observed_win(1, "com.example.Alpha", "Alpha", 0, 0, 800, 600),
            observed_win(2, "com.example.Beta", "Beta", 0, 0, 800, 600),
        ];
        let manager = Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: isolated_displays(),
            },
            || Ok(desks::Config::legacy()),
            Box::new(CountingDesktop {
                windows,
                focused: std::sync::Mutex::new(1),
                focus_reads: focus_reads.clone(),
                focused_app_reads: focused_app_reads.clone(),
                focus_owner_reads: focus_owner_reads.clone(),
            }),
        );
        manager.update(|state| {
            state.requested = true;
            state.desks.assign(1, "1");
            state.desks.assign(2, "2");
            true
        });
        focus_reads.store(0, Ordering::Relaxed);
        focused_app_reads.store(0, Ordering::Relaxed);
        focus_owner_reads.store(0, Ordering::Relaxed);

        manager
            .desk_command(DeskVerb::Switch, Some("2"), false)
            .unwrap();
        assert_eq!(focus_reads.load(Ordering::Relaxed), 1);
        assert_eq!(focused_app_reads.load(Ordering::Relaxed), 0);
        assert_eq!(focus_owner_reads.load(Ordering::Relaxed), 0);
        let state = manager.state.lock().unwrap();
        assert_eq!(state.desks.focus(), ("2", Some(2)));
        assert_eq!(
            state.focused_window_app.as_ref().and_then(|app| app.window),
            Some(2)
        );
    }
}
