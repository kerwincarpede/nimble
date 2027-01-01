pub mod action;
#[cfg(target_os = "windows")]
mod app_launch;
#[cfg(target_os = "windows")]
mod cmd_script;
pub mod code_editor;
pub mod config;
pub(crate) mod edits;
pub mod executor;
pub mod key_layout;
pub mod known_displays;
pub mod leaders_file;
pub mod permissions;
pub mod schemas;
pub mod settings;
pub mod watch;
mod workspace_names;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, FilePath};

use action::{Action, Platform, Target};
use config::{ConfigSnapshot, ConfigStore};
use executor::{Launcher, RunOutcome, SystemLauncher};
use permissions::Permission;

pub const CONFIG_CHANGED_EVENT: &str = "runtime://config-changed";

const RETIRED_TRUST_FILE: &str = "trusted-commands.json";

pub struct RuntimeState {
    default_folder: PathBuf,
    app_config: PathBuf,
    app_data: PathBuf,
    workspace_data: PathBuf,
    inner: Mutex<ConfigStore>,
    watch: Mutex<Option<watch::ConfigWatch>>,
    known_displays: Mutex<known_displays::Noted>,
    retry_pending: AtomicBool,
}

#[derive(Clone, Copy)]
enum UpgradeStep {
    Recover,
    Seed,
    Upgrade,
}

fn upgrade_reason(step: UpgradeStep, error: &config::ConfigError) -> String {
    use config::ConfigError;
    let cause = match (step, error) {
        (UpgradeStep::Recover, error) => {
            format!("An interrupted Workspace edit couldn't be finished or undone. {error}")
        }
        (UpgradeStep::Seed, error) => {
            format!("The earlier built-in Workspaces couldn't be saved to tiling.toml. {error}")
        }
        (_, ConfigError::Invalid(problem) | ConfigError::NotUpgraded(problem)) => problem.clone(),
        (_, ConfigError::Io(problem)) => format!(
            "The configuration folder couldn't be written: {problem}. Check that it and its files aren't read-only."
        ),
        (_, ConfigError::Conflict { .. }) => {
            "A configuration file changed while Nimble was upgrading it.".into()
        }
        (_, error) => error.to_string(),
    };
    format!(
        "Nimble couldn't upgrade your configuration to the current format, so it saves nothing until it can. {cause} Nimble tries again when the files change, when you reload and when it starts."
    )
}

fn upgrade_folder(
    store: &ConfigStore,
    workspace_data: &Path,
    default: &Path,
) -> Result<(), String> {
    let step = |step, result: Result<(), config::ConfigError>| {
        result.map_err(|error| upgrade_reason(step, &error))
    };
    step(
        UpgradeStep::Recover,
        store.recover_workspace_edit().map(drop),
    )?;
    if store.holds_earlier_version() {
        step(UpgradeStep::Upgrade, store.set_last_good_aside())?;
        let upgraded = upgrade_files(store, workspace_data);
        if upgraded.is_err() {
            store.put_last_good_back();
        }
        return upgraded;
    }
    if store.deleted() {
        if store.folder() != default || default.is_symlink() || !store.nothing_left() {
            return Err(store.missing_reason());
        }
        step(UpgradeStep::Upgrade, store.restore_last_good())?;
        config::note_restored(store.folder());
        return Ok(());
    }
    store.check_root_arrived().map_err(|e| e.to_string())?;
    upgrade_files(store, workspace_data)
}

fn upgrade_files(store: &ConfigStore, workspace_data: &Path) -> Result<(), String> {
    let step = |step, result: Result<(), config::ConfigError>| {
        result.map_err(|error| upgrade_reason(step, &error))
    };
    if !store.uses_includes() {
        step(
            UpgradeStep::Seed,
            crate::manager::editor::seed(store, workspace_data),
        )?;
    }
    step(UpgradeStep::Upgrade, store.upgrade_configuration())?;
    step(UpgradeStep::Upgrade, store.load().map(drop))?;
    store.forget_last_good_aside();
    Ok(())
}

fn finish_upgrade(store: &ConfigStore, app_config: &Path, workspace_data: &Path) {
    if let Err(error) = settings::absorb_computers(store, app_config, workspace_data) {
        eprintln!("Nimble could not move computers.toml into settings.toml: {error}");
    }
    if let Err(error) = crate::manager::editor::stamp_workspace_ids(store, workspace_data) {
        eprintln!("Nimble couldn't save Workspace IDs: {error}");
    }
}

fn queue_retry<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<RuntimeState>();
    if !state.claim_retry() {
        return;
    }
    let retry = app.clone();
    let spawned = std::thread::Builder::new()
        .name("nimble-config-upgrade".into())
        .spawn(move || {
            retry.state::<RuntimeState>().release_retry();
            retry_upgrade(&retry);
        });
    if spawned.is_err() {
        state.release_retry();
    }
}

pub fn retry_upgrade<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<RuntimeState>();
    let held = config::held_upgrade(state.store().folder()).is_some();
    match state.retry_upgrade() {
        Some(Ok(revision)) => configuration_replaced(app, &revision),
        Some(Err(_)) if !held || state.includes_unwatched() => start_watch(app),
        _ => {}
    }
}

pub fn touches_settings(file: Option<&str>) -> bool {
    file.is_none_or(|f| f == settings::SETTINGS)
}

pub fn reapply_settings<R: Runtime>(app: &AppHandle<R>) {
    crate::appearance::reapply(app);
    crate::main_window::reload(app);
    crate::leader::menu::reapply(app);
    crate::background::apply_start_at_login(app);
    crate::leader::hyper::reapply(app);
}

fn settings_changed<R: Runtime>(app: &AppHandle<R>, file: Option<&str>, revision: &str) {
    if touches_settings(file) {
        reapply_settings(app);
    }
    announce_change(app, revision);
}

pub fn announce_change<R: Runtime>(app: &AppHandle<R>, revision: &str) {
    let _ = app.emit(CONFIG_CHANGED_EVENT, json!({ "revision": revision }));
}

pub(crate) fn announce_snippet_change<R: Runtime>(
    app: &AppHandle<R>,
    revision: &str,
    snippet: &Value,
) {
    let _ = app.emit(
        CONFIG_CHANGED_EVENT,
        json!({ "revision": revision, "snippet": snippet }),
    );
}

pub fn start_watch<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<RuntimeState>();
    let store = state.store();
    let folder = store.folder().to_path_buf();
    if let Err(error) = schemas::write_schemas(&folder, &schemas::folder(state.workspace_data())) {
        eprintln!("Nimble could not write the configuration schemas: {error}");
    }
    let handle = app.clone();
    let started = watch::start(store, move |file, revision| {
        if config::held_upgrade(&folder).is_some() {
            queue_retry(&handle);
        }
        if touches_settings(file) {
            reapply_settings(&handle);
        }
        let _ = handle.emit(
            CONFIG_CHANGED_EVENT,
            json!({ "revision": revision, "file": file }),
        );
    });
    let mut slot = state.watch.lock().unwrap_or_else(|p| p.into_inner());
    match started {
        Ok(watch) => *slot = Some(watch),
        Err(error) => {
            *slot = None;
            eprintln!("Nimble is not watching the configuration folder: {error}");
        }
    }
}

fn users_folder() -> Option<PathBuf> {
    if cfg!(test) {
        panic!("A test must open its own settings folder with RuntimeState::open_in.");
    }
    config::home_folder().map(|home| config::default_folder(&home))
}

impl RuntimeState {
    pub fn open(app_config: PathBuf, app_data: PathBuf, workspace_data: PathBuf) -> Self {
        let default = users_folder().unwrap_or_else(|| app_config.clone());
        Self::open_in(app_config, app_data, workspace_data, &default)
    }

    pub(crate) fn open_in(
        app_config: PathBuf,
        app_data: PathBuf,
        workspace_data: PathBuf,
        default: &Path,
    ) -> Self {
        let folder = config::read_location(&app_config, default);
        let _ = std::fs::remove_file(app_data.join(RETIRED_TRUST_FILE));
        crate::bar::ai_usage::accounts::sweep_sign_ins(&app_data);
        let store = ConfigStore::new(folder).with_local(&workspace_data);
        let state = Self {
            default_folder: default.to_path_buf(),
            inner: Mutex::new(store.clone()),
            workspace_data,
            watch: Mutex::new(None),
            known_displays: Mutex::new(known_displays::Noted::default()),
            retry_pending: AtomicBool::new(false),
            app_config,
            app_data,
        };
        if let Err(error) = state.upgrade(&store) {
            eprintln!("{error}");
        }
        state
    }

    fn upgrade(&self, store: &ConfigStore) -> Result<String, String> {
        let upgraded = upgrade_folder(store, &self.workspace_data, &self.default_folder);
        config::hold_upgrade(store.folder(), upgraded.clone().err());
        upgraded?;
        finish_upgrade(store, &self.app_config, &self.workspace_data);
        store.current_revision().map_err(|e| e.to_string())
    }

    fn includes_unwatched(&self) -> bool {
        self.store().uses_includes()
            && self
                .watch
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|watch| !watch.follows_includes())
    }

    fn claim_retry(&self) -> bool {
        !self.retry_pending.swap(true, Ordering::AcqRel)
    }

    fn release_retry(&self) {
        self.retry_pending.store(false, Ordering::Release);
    }

    /// Upgrades or restores a configuration that can't be saved to yet: one
    /// whose upgrade failed, or one deleted or replaced by an earlier version's
    /// files while Nimble runs.
    pub(crate) fn retry_upgrade(&self) -> Option<Result<String, String>> {
        let current = self.lock();
        if !current.deleted() && !current.holds_earlier_version() {
            current.check_upgraded().err()?;
        }
        Some(self.upgrade(&current))
    }

    pub fn setting(&self, key: &str) -> Option<Value> {
        settings::resolve(&self.store(), key)
    }

    pub fn set_setting(&self, key: &str, value: Value) -> Result<String, String> {
        settings::save(&self.store(), key, value).map_err(|e| e.to_string())
    }

    pub fn data_folder(&self) -> &Path {
        &self.app_data
    }

    pub(crate) fn workspace_data(&self) -> &Path {
        &self.workspace_data
    }

    pub(crate) fn logs_folder(&self) -> PathBuf {
        self.workspace_data.join("logs")
    }

    pub(crate) fn desks(&self, store: &ConfigStore, desks: Option<Value>) -> Option<Value> {
        crate::manager::editor::with_implied(store, &self.workspace_data, desks)
    }

    pub(crate) fn note_displays(&self, displays: &Value) {
        let store = self.store();
        if store.check_upgraded().is_err() {
            return;
        }
        let mut noted = self
            .known_displays
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if let Err(error) = noted.note(&store, displays) {
            eprintln!("Nimble could not save the display names: {error}");
        }
    }

    pub(crate) fn workspace_displays(&self) -> known_displays::SavedDisplays {
        let settings = self
            .store()
            .read_namespace(settings::SETTINGS)
            .ok()
            .flatten();
        known_displays::SavedDisplays::of(settings.as_ref())
    }

    pub(crate) fn known_displays(&self) -> Vec<known_displays::KnownDisplay> {
        known_displays::Noted::list(&self.store())
    }

    pub(crate) fn adopt_displays(
        &self,
        earlier: &[known_displays::KnownDisplay],
    ) -> Result<bool, String> {
        let store = self.store();
        let mut noted = self
            .known_displays
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        noted.adopt(&store, earlier).map_err(|e| e.to_string())
    }

    pub(crate) fn forget_display(&self, id: &str) -> Result<bool, String> {
        let store = self.store();
        let mut noted = self
            .known_displays
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        noted.forget(&store, id).map_err(|e| e.to_string())
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, ConfigStore> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn store(&self) -> ConfigStore {
        self.lock().clone()
    }

    fn relocate(&self, to: &std::path::Path) -> Result<ConfigSnapshot, String> {
        let mut inner = self.lock();
        let target = ConfigStore::new(to);
        let copied_tiling = target.has_no_files()
            && (inner.uses_includes() || std::fs::symlink_metadata(inner.file("tiling")).is_ok());
        let moved = inner.relocate(to).map_err(|e| e.to_string())?;
        crate::manager::editor::relocated(&inner, &moved, &self.workspace_data, copied_tiling);
        upgrade_folder(&moved, &self.workspace_data, &self.default_folder)?;
        config::write_location(&self.app_config, to).map_err(|e| e.to_string())?;
        config::hold_upgrade(moved.folder(), None);
        finish_upgrade(&moved, &self.app_config, &self.workspace_data);
        *inner = moved;
        inner.load().map_err(|e| e.to_string())
    }
}

pub async fn run_stored(action: Action) -> Result<RunOutcome, String> {
    blocking(move || executor::run(&action, Platform::current(), &SystemLauncher))
        .await?
        .map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RuntimeRequest {
    Platform,
    BarSupport,
    Load,
    SaveNamespace {
        namespace: String,
        value: Value,
        based_on: String,
        #[serde(default)]
        check_leader_revision: bool,
    },
    Revision,
    ChooseFolder,
    Import {
        based_on: String,
    },
    ImportFolder {
        based_on: String,
    },
    Export,
    OpenFile {
        file: String,
    },
    Setting {
        key: String,
    },
    SetSetting {
        key: String,
        value: Value,
    },
    Vscode,
    OpenFolderInVsCode,
    StartAtLogin,
    SetStartAtLogin {
        enabled: bool,
    },
    OpenLoginItems,
    ResumeWindowManagementAtLogin,
    SetResumeWindowManagementAtLogin {
        enabled: bool,
    },
    Quit,
    Background,
    PickFolder,
    RevealFolder,
    RevealLogsFolder,
    FirstRun,
    Permissions,
    OpenPermission {
        which: Permission,
    },
    KeyLayout,
    PrepareRestart {
        #[serde(default)]
        before_setup: bool,
    },
    ShowWindow,
    SignOut,
    KeyboardHelper,
    SetKeyboardHelper {
        on: bool,
    },
}

fn to_value<T: serde::Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn runtime_request(app: AppHandle, request: RuntimeRequest) -> Result<Value, String> {
    handle(&app, request).await
}

/// Runs blocking work off the async runtime's workers. A task that could not
/// finish reports the runtime's error text.
pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

/// Asks for a file or folder, replaces the configuration with it off the async
/// runtime's workers, then hands the new snapshot to `replaced`. Cancelling the
/// dialog or failing leaves everything as it was and returns no snapshot.
async fn replace_configuration(
    pick: impl FnOnce() -> Option<FilePath> + Send + 'static,
    replace: impl FnOnce(PathBuf) -> Result<ConfigSnapshot, String> + Send + 'static,
    replaced: impl FnOnce(&ConfigSnapshot),
) -> Result<Value, String> {
    let Some(picked) = blocking(pick).await? else {
        return Ok(Value::Null);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let snapshot = blocking(move || replace(path)).await??;
    replaced(&snapshot);
    to_value(snapshot)
}

/// Watches the new configuration and tells every page its revision.
fn configuration_replaced<R: Runtime>(app: &AppHandle<R>, revision: &str) {
    start_watch(app);
    settings_changed(app, None, revision);
}

pub async fn handle<R: Runtime>(
    app: &AppHandle<R>,
    request: RuntimeRequest,
) -> Result<Value, String> {
    let state = app.state::<RuntimeState>();
    match request {
        RuntimeRequest::Platform => to_value(Platform::current()),
        RuntimeRequest::BarSupport => to_value(blocking(crate::bar::window::report).await?),
        RuntimeRequest::Load => {
            let handle = app.clone();
            blocking(move || retry_upgrade(&handle)).await?;
            let store = state.store();
            to_value(
                blocking(move || store.load())
                    .await?
                    .map_err(|e| e.to_string())?,
            )
        }
        RuntimeRequest::SaveNamespace {
            namespace,
            value,
            based_on,
            check_leader_revision,
        } => {
            let store = state.store();
            let tiling_keys = check_leader_revision && namespace == "tiling";
            let revision = blocking(move || {
                if tiling_keys {
                    store.save_tiling_with_leader_revision(value, &based_on)
                } else {
                    store.save_namespace(&namespace, value, &based_on)
                }
            })
            .await?
            .map_err(|e| e.to_string())?;
            if tiling_keys {
                announce_change(app, &revision);
            }
            Ok(json!({ "revision": revision }))
        }
        RuntimeRequest::Revision => {
            let store = state.store();
            to_value(
                blocking(move || store.current_revision())
                    .await?
                    .map_err(|e| e.to_string())?,
            )
        }
        RuntimeRequest::ChooseFolder => {
            let dialog = app.dialog().clone();
            let handle = app.clone();
            replace_configuration(
                move || {
                    dialog
                        .file()
                        .set_title("Choose a configuration folder")
                        .blocking_pick_folder()
                },
                move |folder| handle.state::<RuntimeState>().relocate(&folder),
                |snapshot| configuration_replaced(app, &snapshot.revision),
            )
            .await
        }
        RuntimeRequest::Import { based_on } => {
            let dialog = app.dialog().clone();
            let handle = app.clone();
            replace_configuration(
                move || {
                    dialog
                        .file()
                        .set_title("Import a configuration")
                        .add_filter("Nimble configuration", &["zip"])
                        .blocking_pick_file()
                },
                move |path| {
                    // The folder in use when the dialog closes.
                    let store = handle.state::<RuntimeState>().store();
                    store
                        .import(&path, &based_on)
                        .and_then(|_| store.load())
                        .map_err(|e| e.to_string())
                },
                |snapshot| configuration_replaced(app, &snapshot.revision),
            )
            .await
        }
        RuntimeRequest::ImportFolder { based_on } => {
            let dialog = app.dialog().clone();
            let handle = app.clone();
            replace_configuration(
                move || {
                    dialog
                        .file()
                        .set_title("Import a configuration folder")
                        .blocking_pick_folder()
                },
                move |path| {
                    // The folder in use when the dialog closes.
                    let store = handle.state::<RuntimeState>().store();
                    store
                        .import_folder(&path, &based_on)
                        .and_then(|_| store.load())
                        .map_err(|e| e.to_string())
                },
                |snapshot| configuration_replaced(app, &snapshot.revision),
            )
            .await
        }
        RuntimeRequest::Export => {
            let dialog = app.dialog().clone();
            let picked = blocking(move || {
                dialog
                    .file()
                    .set_title("Export the configuration")
                    .set_file_name("nimble-configuration.zip")
                    .add_filter("Nimble configuration", &["zip"])
                    .blocking_save_file()
            })
            .await?;
            let Some(picked) = picked else {
                return Ok(Value::Bool(false));
            };
            let path = picked.into_path().map_err(|e| e.to_string())?;
            let store = state.store();
            blocking(move || store.export(&path))
                .await?
                .map_err(|e| e.to_string())?;
            Ok(Value::Bool(true))
        }
        RuntimeRequest::Setting { key } => Ok(state.setting(&key).unwrap_or(Value::Null)),
        RuntimeRequest::SetSetting { key, value } => {
            let revision = state.set_setting(&key, value)?;
            settings_changed(app, Some(settings::SETTINGS), &revision);
            Ok(json!({ "revision": revision }))
        }
        RuntimeRequest::Vscode => Ok(Value::Bool(
            blocking(|| {
                code_editor::vscode(Platform::current(), &code_editor::Machine::here()).is_some()
            })
            .await?,
        )),
        RuntimeRequest::OpenFolderInVsCode => {
            let folder = state.store().folder().to_path_buf();
            blocking(move || {
                code_editor::open_folder(
                    &folder,
                    Platform::current(),
                    &SystemLauncher,
                    &code_editor::Machine::here(),
                )
            })
            .await??;
            Ok(Value::Null)
        }
        RuntimeRequest::OpenFile { file } => {
            let store = state.store();
            blocking(move || {
                open_file(
                    &store,
                    &file,
                    Platform::current(),
                    &SystemLauncher,
                    &code_editor::Machine::here(),
                )
            })
            .await??;
            Ok(Value::Null)
        }
        RuntimeRequest::StartAtLogin => to_value(crate::background::start_at_login(app)?),
        RuntimeRequest::SetStartAtLogin { enabled } => {
            to_value(crate::background::set_start_at_login(app, enabled)?)
        }
        RuntimeRequest::OpenLoginItems => {
            blocking(crate::background::open_login_items).await??;
            Ok(Value::Null)
        }
        RuntimeRequest::ResumeWindowManagementAtLogin => {
            let folder = state.data_folder().to_path_buf();
            to_value(
                blocking(move || crate::background::resume_window_management_at_login(&folder))
                    .await?,
            )
        }
        RuntimeRequest::SetResumeWindowManagementAtLogin { enabled } => {
            let folder = state.data_folder().to_path_buf();
            to_value(
                blocking(move || {
                    crate::background::set_resume_window_management_at_login(&folder, enabled)
                })
                .await??,
            )
        }
        RuntimeRequest::Quit => {
            crate::background::quit(app);
            Ok(Value::Null)
        }
        RuntimeRequest::Background => to_value(crate::background::status(app).await),
        RuntimeRequest::PickFolder => {
            let dialog = app.dialog().clone();
            let Some(picked) = blocking(move || dialog.file().blocking_pick_folder()).await? else {
                return Ok(Value::Null);
            };
            let folder = picked.into_path().map_err(|e| e.to_string())?;
            Ok(Value::String(folder.to_string_lossy().into_owned()))
        }
        RuntimeRequest::RevealFolder => {
            let folder = state.store().folder().to_path_buf();
            blocking(move || reveal(&folder, Platform::current(), &SystemLauncher)).await??;
            Ok(Value::Null)
        }
        RuntimeRequest::RevealLogsFolder => {
            let folder = state.logs_folder();
            blocking(move || reveal(&folder, Platform::current(), &SystemLauncher)).await??;
            Ok(Value::Null)
        }
        RuntimeRequest::FirstRun => {
            let store = state.store();
            Ok(Value::Bool(blocking(move || store.is_new()).await?))
        }
        RuntimeRequest::Permissions => to_value(blocking(permissions::current).await?),
        RuntimeRequest::OpenPermission { which } => {
            blocking(move || permissions::request(which)).await??;
            Ok(Value::Null)
        }
        RuntimeRequest::KeyLayout => {
            let (sent, read) = std::sync::mpsc::channel();
            app.run_on_main_thread(move || {
                let _ = sent.send(key_layout::current());
            })
            .map_err(|error| error.to_string())?;
            to_value(
                blocking(move || read.recv())
                    .await?
                    .map_err(|error| error.to_string())?,
            )
        }
        RuntimeRequest::PrepareRestart { before_setup } => {
            if before_setup {
                crate::manager::stay_off_until_chosen(app)?;
            }
            crate::manager::prepare_for_restart().await;
            crate::statistics::close(app);
            Ok(Value::Null)
        }
        RuntimeRequest::ShowWindow => {
            let app = app.clone();
            blocking(move || crate::main_window::come_forward(&app)).await??;
            Ok(Value::Null)
        }
        RuntimeRequest::SignOut => {
            blocking(crate::gnome::sign_out).await??;
            Ok(Value::Null)
        }
        #[cfg(target_os = "linux")]
        RuntimeRequest::KeyboardHelper => to_value(blocking(crate::keyd::setup::state).await?),
        #[cfg(target_os = "linux")]
        RuntimeRequest::SetKeyboardHelper { on } => {
            blocking(move || crate::keyd::setup::request(on)).await??;
            to_value(blocking(crate::keyd::setup::state).await?)
        }
        #[cfg(not(target_os = "linux"))]
        RuntimeRequest::KeyboardHelper | RuntimeRequest::SetKeyboardHelper { .. } => Ok(
            serde_json::json!({ "state": "unavailable", "reason": "The keyboard helper is only for Linux." }),
        ),
    }
}

fn open_file(
    store: &ConfigStore,
    name: &str,
    platform: Platform,
    launcher: &dyn Launcher,
    machine: &code_editor::Machine,
) -> Result<(), String> {
    if !config::FILES.iter().any(|(file, _)| *file == name) {
        return Err(format!("There is no {name} configuration file."));
    }
    if store.uses_includes() {
        let path = store.included_editor_path(name);
        return code_editor::open_file(&path, platform, launcher, machine);
    }
    let path = store.file(name);
    if !path.exists() {
        store.check_upgraded().map_err(|e| e.to_string())?;
    }
    code_editor::open_file(&path, platform, launcher, machine)
}

pub(crate) fn reveal_folder(folder: &Path) -> Result<(), String> {
    reveal(folder, Platform::current(), &SystemLauncher)
}

fn reveal(folder: &Path, platform: Platform, launcher: &dyn Launcher) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("The folder could not be created. {e}"))?;
    let target = Target::Folder {
        path: folder.to_string_lossy().into_owned(),
    };
    let (program, args) =
        executor::opener(platform, &target).ok_or("The folder could not be opened here.")?;
    launcher
        .spawn_detached(&program, &args)
        .map_err(|e| format!("The folder could not be opened. {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_use_camel_case_kinds_and_fields() {
        let request: RuntimeRequest = serde_json::from_value(json!({
            "kind": "saveNamespace",
            "namespace": "leader",
            "value": {},
            "basedOn": "none",
        }))
        .unwrap();
        assert!(
            matches!(request, RuntimeRequest::SaveNamespace { based_on, .. } if based_on == "none")
        );
        let request: RuntimeRequest =
            serde_json::from_value(json!({ "kind": "setStartAtLogin", "enabled": true })).unwrap();
        assert!(matches!(
            request,
            RuntimeRequest::SetStartAtLogin { enabled: true }
        ));
    }

    #[test]
    fn new_requests_parse() {
        for kind in [
            "pickFolder",
            "revealFolder",
            "revealLogsFolder",
            "firstRun",
            "permissions",
            "openLoginItems",
        ] {
            assert!(serde_json::from_value::<RuntimeRequest>(json!({ "kind": kind })).is_ok());
        }
        let request: RuntimeRequest =
            serde_json::from_value(json!({ "kind": "openPermission", "which": "accessibility" }))
                .unwrap();
        assert!(matches!(
            request,
            RuntimeRequest::OpenPermission {
                which: Permission::Accessibility
            }
        ));
        assert!(
            serde_json::from_value::<RuntimeRequest>(
                json!({ "kind": "openPermission", "which": "camera" })
            )
            .is_err()
        );
    }

    fn replacing(
        pick: Option<FilePath>,
        replace: impl FnOnce(PathBuf) -> Result<ConfigSnapshot, String> + Send + 'static,
    ) -> (Result<Value, String>, Vec<String>) {
        let mut announced = Vec::new();
        let result = tauri::async_runtime::block_on(replace_configuration(
            move || pick,
            replace,
            |snapshot| announced.push(snapshot.revision.clone()),
        ));
        (result, announced)
    }

    #[test]
    fn a_cancelled_dialog_replaces_and_announces_nothing() {
        let (result, announced) = replacing(None, |_| panic!("nothing was picked"));
        assert_eq!(result, Ok(Value::Null));
        assert!(announced.is_empty());
    }

    #[test]
    fn a_failed_import_keeps_its_error_and_announces_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let missing = dir.path().join("missing.zip");
        let expected = store.import(&missing, "none").unwrap_err().to_string();
        let (result, announced) = replacing(Some(FilePath::Path(missing)), move |path| {
            store
                .import(&path, "none")
                .and_then(|_| store.load())
                .map_err(|e| e.to_string())
        });
        assert_eq!(result, Err(expected));
        assert!(announced.is_empty());
    }

    #[test]
    fn a_successful_import_announces_the_new_revision_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let picked = dir.path().to_path_buf();
        let (result, announced) = replacing(Some(FilePath::Path(picked.clone())), move |path| {
            assert_eq!(path, picked);
            store.load().map_err(|e| e.to_string())
        });
        let snapshot = result.unwrap();
        assert_eq!(announced, [snapshot["revision"].as_str().unwrap()]);
    }

    struct Recorder(Mutex<Vec<(String, Vec<String>)>>);

    impl Launcher for Recorder {
        fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .push((program.to_owned(), args.to_vec()));
            Ok(())
        }
    }

    #[test]
    fn revealing_hands_the_folder_to_the_file_manager() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("not yet saved");
        let launcher = Recorder(Mutex::new(Vec::new()));
        reveal(&folder, Platform::Linux, &launcher).unwrap();
        assert!(folder.is_dir());
        let path = folder.to_string_lossy().into_owned();
        assert_eq!(
            launcher.0.lock().unwrap().as_slice(),
            [("xdg-open".to_string(), vec![path])]
        );
    }

    fn no_editors() -> code_editor::Machine {
        code_editor::Machine {
            applications: Vec::new(),
            programs: Vec::new(),
            commands: Vec::new(),
        }
    }

    #[test]
    fn opening_a_file_hands_the_upgraded_root_to_the_editor() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        store.upgrade_configuration().unwrap();
        let launcher = Recorder(Mutex::new(Vec::new()));
        open_file(
            &store,
            "settings",
            Platform::Macos,
            &launcher,
            &no_editors(),
        )
        .unwrap();
        let path = store.file("settings");
        assert!(path.exists());
        assert_eq!(
            launcher.0.lock().unwrap().as_slice(),
            [(
                "open".to_string(),
                vec!["-t".to_string(), path.to_string_lossy().into_owned()]
            )]
        );
        assert!(open_file(&store, "nimble", Platform::Linux, &launcher, &no_editors()).is_err());
    }

    #[test]
    fn a_held_upgrade_opens_an_existing_file_but_creates_none() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        std::fs::write(store.file("tiling"), "version = 1\n[hooks\n").unwrap();
        config::hold_upgrade(store.folder(), Some("tiling.toml has a mistake.".into()));
        let launcher = Recorder(Mutex::new(Vec::new()));
        open_file(&store, "tiling", Platform::Linux, &launcher, &no_editors()).unwrap();
        let error =
            open_file(&store, "leaders", Platform::Linux, &launcher, &no_editors()).unwrap_err();
        assert_eq!(error, "tiling.toml has a mistake.");
        assert!(!store.file("leaders").exists());
        assert_eq!(launcher.0.lock().unwrap().len(), 1);
        config::hold_upgrade(store.folder(), None);
    }

    #[test]
    fn file_requests_parse() {
        for request in [
            json!({ "kind": "importFolder", "basedOn": "none" }),
            json!({ "kind": "openFile", "file": "settings" }),
            json!({ "kind": "vscode" }),
            json!({ "kind": "openFolderInVsCode" }),
        ] {
            assert!(serde_json::from_value::<RuntimeRequest>(request).is_ok());
        }
        for kind in [
            "readFile",
            "checkFile",
            "saveFile",
            "computer",
            "renameComputer",
            "setOverride",
        ] {
            assert!(serde_json::from_value::<RuntimeRequest>(json!({ "kind": kind })).is_err());
        }
    }

    #[test]
    fn only_settings_changes_reapply_settings() {
        assert!(touches_settings(None));
        assert!(touches_settings(Some("settings")));
        assert!(!touches_settings(Some("computers")));
        assert!(!touches_settings(Some("leaders")));
        assert!(!touches_settings(Some("tiling")));
    }

    #[test]
    fn unknown_requests_are_refused() {
        assert!(serde_json::from_value::<RuntimeRequest>(json!({ "kind": "runShell" })).is_err());
    }

    #[test]
    fn relocating_to_a_legacy_folder_carries_over_its_builtin_workspaces() {
        let home = tempfile::tempdir().unwrap();
        let state = RuntimeState::open_in(
            home.path().join("config"),
            home.path().join("data"),
            home.path().join("local"),
            &home.path().join("active"),
        );
        let legacy = home.path().join("legacy");
        std::fs::create_dir(&legacy).unwrap();
        std::fs::write(legacy.join("tiling.toml"), "version = 1\ninner = 8\n").unwrap();
        let moved = state.relocate(&legacy).unwrap();
        let workspaces = moved.document.namespaces["desks"]["named"]
            .as_array()
            .unwrap();
        assert!(!workspaces.is_empty());
        assert!(
            std::fs::read_to_string(legacy.join("settings.toml"))
                .unwrap()
                .contains("include =")
        );
    }

    struct Opened {
        home: tempfile::TempDir,
        folder: PathBuf,
    }

    impl Opened {
        fn new(files: &[(&str, &str)]) -> Self {
            let home = tempfile::tempdir().unwrap();
            let folder = home.path().join("active");
            std::fs::create_dir_all(&folder).unwrap();
            for (name, text) in files {
                std::fs::write(folder.join(config::file_name(name)), text).unwrap();
            }
            Self { home, folder }
        }

        fn local(&self) -> PathBuf {
            self.home.path().join("local")
        }

        fn legacy(&self) -> ConfigStore {
            ConfigStore::new(&self.folder).with_local(self.local())
        }

        fn open(&self) -> RuntimeState {
            RuntimeState::open_in(
                self.home.path().join("config"),
                self.home.path().join("data"),
                self.local(),
                &self.folder,
            )
        }

        fn write(&self, name: &str, text: &str) {
            std::fs::write(self.folder.join(config::file_name(name)), text).unwrap();
        }

        fn bytes(&self) -> Vec<(PathBuf, Vec<u8>)> {
            let mut files = std::fs::read_dir(&self.folder)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_file())
                .map(|entry| (entry.path(), std::fs::read(entry.path()).unwrap()))
                .collect::<Vec<_>>();
            files.sort();
            files
        }
    }

    const SETTINGS: &str = "version = 1\n# Mine\ntextScale = 120\n";
    const TILING: &str = "version = 1\ninner = 8\n[workspaces]\nnamed = [{ name = 'Code' }]\n";

    fn displays() -> Value {
        json!([{ "id": "DP-1", "name": "DELL U2720Q" }])
    }

    #[test]
    fn a_file_that_cannot_be_parsed_pauses_saving_and_a_fix_resumes_it() {
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        opened.legacy().load().unwrap();
        opened.write("tiling", "version = 1\n[hooks\n");
        let before = opened.bytes();
        let state = opened.open();

        let reason = config::held_upgrade(&opened.folder).unwrap();
        assert!(reason.contains("saves nothing until it can"), "{reason}");
        assert!(
            reason.contains("tiling.toml has a mistake on line 2"),
            "{reason}"
        );
        let snapshot = state.store().load().unwrap();
        assert_eq!(snapshot.upgrade_error.as_deref(), Some(reason.as_str()));
        assert!(snapshot.recovered_from.is_some());
        assert_eq!(state.setting("textScale"), Some(json!(120)));
        assert_eq!(
            state.store().problem_with(&["desks"]).unwrap(),
            Some(reason.clone())
        );

        assert_eq!(
            state.set_setting("textScale", json!(130)),
            Err(reason.clone())
        );
        state.note_displays(&displays());
        assert_eq!(
            state.adopt_displays(&[known_displays::KnownDisplay {
                id: "DP-2".into(),
                name: "Studio".into(),
                ..Default::default()
            }]),
            Err(reason.clone())
        );
        let source = tempfile::tempdir().unwrap();
        std::fs::write(source.path().join("tiling.toml"), "version = 1\n").unwrap();
        let store = state.store();
        let revision = store.current_revision().unwrap();
        assert_eq!(
            store.import_folder(source.path(), &revision),
            Err(config::ConfigError::NotUpgraded(reason.clone()))
        );
        assert_eq!(
            opened.bytes(),
            before,
            "nothing is written before the new root"
        );

        opened.write("tiling", TILING);
        let revision = state.retry_upgrade().unwrap().unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        assert!(state.store().uses_includes());
        assert_eq!(state.store().load().unwrap().upgrade_error, None);
        assert_eq!(state.store().problem_with(&["desks"]).unwrap(), None);
        assert!(state.retry_upgrade().is_none());
        let saved = state.set_setting("textScale", json!(130)).unwrap();
        assert_ne!(saved, revision);
        assert_eq!(state.setting("textScale"), Some(json!(130)));
        let root = std::fs::read_to_string(opened.folder.join("settings.toml")).unwrap();
        assert!(root.contains("# Mine"), "{root}");
        assert!(root.contains("include"), "{root}");
    }

    #[test]
    fn a_failed_retry_keeps_saving_paused_with_the_new_reason() {
        let opened = Opened::new(&[("tiling", "version = 1\n[hooks\n")]);
        let state = opened.open();
        let first = config::held_upgrade(&opened.folder).unwrap();
        opened.write("tiling", TILING);
        opened.write("leaders", "version = 1\n[leaders\n");
        assert!(state.retry_upgrade().unwrap().is_err());
        let second = config::held_upgrade(&opened.folder).unwrap();
        assert_ne!(first, second);
        assert!(second.contains("leaders.toml"), "{second}");
        assert!(state.set_setting("textScale", json!(130)).is_err());
        assert!(!opened.folder.join("settings.toml").exists());
    }

    #[test]
    fn computers_toml_and_workspace_ids_wait_for_the_upgrade() {
        let opened = Opened::new(&[(
            "tiling",
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }]\n[hooks\n",
        )]);
        let config_folder = opened.home.path().join("config");
        std::fs::create_dir_all(&config_folder).unwrap();
        std::fs::write(
            config_folder.join("computer.json"),
            r#"{"name": "Work laptop"}"#,
        )
        .unwrap();
        std::fs::write(
            opened.folder.join("computers.toml"),
            "version = 1\n[\"Work laptop\"]\ntextScale = 140\n",
        )
        .unwrap();
        let state = opened.open();
        assert!(config::held_upgrade(&opened.folder).is_some());
        assert_eq!(state.setting("textScale"), None);
        assert!(!opened.folder.join("settings.toml").exists());
        let tiling = std::fs::read_to_string(opened.folder.join("tiling.toml")).unwrap();
        assert!(!tiling.contains("id ="), "{tiling}");

        opened.write(
            "tiling",
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }]\n",
        );
        state.retry_upgrade().unwrap().unwrap();
        assert_eq!(state.setting("textScale"), Some(json!(140)));
        let tiling = std::fs::read_to_string(opened.folder.join("tiling.toml")).unwrap();
        assert!(tiling.contains("id = \"code\""), "{tiling}");
    }

    #[test]
    fn an_unfinished_workspace_edit_that_cannot_be_settled_pauses_saving() {
        let after_tiling = TILING.replace("inner = 8", "inner = 6");
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", &after_tiling)]);
        let local = opened.local();
        std::fs::create_dir_all(&local).unwrap();
        let edit = json!({
            "folder": opened.folder,
            "writes": [
                { "name": "tiling", "before": TILING.as_bytes(), "after": after_tiling.as_bytes() },
                {
                    "name": "settings",
                    "before": SETTINGS.as_bytes(),
                    "after": SETTINGS.replace("120", "110").as_bytes(),
                },
            ],
        });
        std::fs::write(
            local.join("workspace-edit.json"),
            serde_json::to_vec(&edit).unwrap(),
        )
        .unwrap();
        config::fail_durable_writes(Some((0, usize::MAX)));
        let state = opened.open();
        config::fail_durable_writes(None);
        let reason = config::held_upgrade(&opened.folder).unwrap();
        assert!(reason.contains("interrupted Workspace edit"), "{reason}");
        assert_eq!(
            state.store().check_upgraded(),
            Err(config::ConfigError::NotUpgraded(reason))
        );

        state.retry_upgrade().unwrap().unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        assert_eq!(state.setting("textScale"), Some(json!(110)));
        let tiling = state.store().read_namespace("tiling").unwrap().unwrap();
        assert_eq!(tiling["inner"], 6);
    }

    #[test]
    fn a_configuration_deleted_with_its_last_good_copy_is_made_again() {
        let opened = Opened::new(&[]);
        let state = opened.open();
        state.set_setting("theme", json!("dark")).unwrap();
        std::fs::remove_dir_all(&opened.folder).unwrap();
        std::fs::remove_dir_all(opened.local()).unwrap();
        assert!(state.set_setting("theme", json!("light")).is_err());

        state.retry_upgrade().unwrap().unwrap();
        assert!(state.store().uses_includes());
        state.set_setting("theme", json!("light")).unwrap();
        assert_eq!(state.setting("theme"), Some(json!("light")));
        assert!(state.retry_upgrade().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_written_pauses_saving_until_it_can() {
        use std::os::unix::fs::PermissionsExt;
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        let lock = |mode| {
            std::fs::set_permissions(&opened.folder, std::fs::Permissions::from_mode(mode))
                .unwrap();
        };
        lock(0o555);
        if std::fs::File::create(opened.folder.join("probe")).is_ok() {
            lock(0o755);
            return;
        }
        let state = opened.open();
        lock(0o755);
        let reason = config::held_upgrade(&opened.folder).unwrap();
        assert!(reason.contains("couldn't be written"), "{reason}");
        assert_eq!(state.setting("textScale"), Some(json!(120)));
        state.retry_upgrade().unwrap().unwrap();
        assert!(state.store().uses_includes());
    }

    #[test]
    fn a_retry_validates_a_root_written_before_the_failure() {
        let opened = Opened::new(&[("tiling", TILING)]);
        let state = opened.open();
        assert!(state.store().uses_includes());
        config::hold_upgrade(&opened.folder, Some("The last upgrade stopped.".into()));
        assert!(state.set_setting("theme", json!("dark")).is_err());
        state.retry_upgrade().unwrap().unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        state.set_setting("theme", json!("dark")).unwrap();
    }

    #[test]
    fn switching_from_a_paused_folder_to_an_upgraded_one_resumes_saving() {
        let opened = Opened::new(&[("tiling", "version = 1\n[hooks\n")]);
        let state = opened.open();
        assert!(config::held_upgrade(&opened.folder).is_some());
        let valid = opened.home.path().join("valid");
        ConfigStore::new(&valid).upgrade_configuration().unwrap();
        let moved = state.relocate(&valid).unwrap();
        assert_eq!(moved.upgrade_error, None);
        state.set_setting("theme", json!("dark")).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_be_upgraded_is_refused_and_the_current_one_kept() {
        let opened = Opened::new(&[("settings", SETTINGS)]);
        let state = opened.open();
        let broken = opened.home.path().join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("leaders.toml"), "version = 1\n[leaders\n").unwrap();
        let error = state.relocate(&broken).unwrap_err();
        assert!(error.contains("leaders.toml"), "{error}");
        assert_eq!(state.store().folder(), opened.folder);
        assert_eq!(
            config::read_location(&opened.home.path().join("config"), &opened.folder),
            opened.folder
        );
        state.set_setting("theme", json!("dark")).unwrap();
    }

    fn files_containing(folder: &Path, text: &str) -> usize {
        std::fs::read_dir(folder)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .map(|path| {
                if path.is_dir() {
                    files_containing(&path, text)
                } else {
                    usize::from(std::fs::read_to_string(&path).is_ok_and(|t| t.contains(text)))
                }
            })
            .sum()
    }

    #[test]
    fn both_bench_filenames_load_upgrade_save_and_move_keeping_values_and_comments() {
        let settings = "version = 1\n# Look\ntheme = \"dark\"\n\n[bar.theme]\nid = \"ember\" # chosen theme\n\n[github]\nrepositories = [\"kerwincarpede/nimble\"] # watched\nintervalMinutes = 10\n";
        let tiling = "version = 1\n\n# My Workspaces\n[[workspaces.named]]\nid = \"code\"\nname = \"Code\" # editor\n\n[[workspaces.named]]\nid = \"mail\"\nname = \"Mail\"\n";
        let benches = "version = 1\n\n# Daily\n[[profiles]]\nid = \"daily\"\nname = \"Daily\" # morning\nlandingWorkspace = \"code\"\nitems = []\n";
        for bench_file in [config::BENCHES, config::LEGACY_BENCHES] {
            let opened = Opened::new(&[
                ("settings", settings),
                ("tiling", tiling),
                (bench_file, benches),
            ]);
            let state = opened.open();
            assert_eq!(config::held_upgrade(&opened.folder), None, "{bench_file}");
            let store = state.store();
            assert!(store.uses_includes());
            let loaded = store.load().unwrap().document.namespaces;
            assert_eq!(loaded["desks"]["named"][0]["id"], "code");
            assert_eq!(loaded["desks"]["named"][1]["id"], "mail");
            assert_eq!(loaded["workspace"]["profiles"][0]["id"], "daily");
            assert_eq!(loaded["settings"]["theme"], "dark");
            assert_eq!(loaded["settings"]["bar"]["theme"]["id"], "ember");
            assert_eq!(
                loaded["settings"]["github"],
                json!({"repositories": ["kerwincarpede/nimble"], "intervalMinutes": 10})
            );
            let bench_path = opened.folder.join(config::file_name(bench_file));
            assert_eq!(std::fs::read_to_string(&bench_path).unwrap(), benches);
            assert_eq!(
                std::fs::read_to_string(opened.folder.join("tiling.toml")).unwrap(),
                tiling
            );
            let root = std::fs::read_to_string(opened.folder.join("settings.toml")).unwrap();
            assert!(root.contains("# Look"), "{root}");
            assert!(root.contains("# chosen theme"), "{root}");
            assert!(root.contains(&config::file_name(bench_file)), "{root}");

            state.set_setting("textScale", json!(120)).unwrap();
            let saved = state.store().load().unwrap().document.namespaces;
            assert_eq!(saved["settings"]["textScale"], 120);
            assert_eq!(saved["settings"]["github"], loaded["settings"]["github"]);
            assert_eq!(saved["settings"]["bar"], loaded["settings"]["bar"]);
            assert_eq!(saved["workspace"], loaded["workspace"]);
            assert_eq!(saved["desks"], loaded["desks"]);
            assert_eq!(std::fs::read_to_string(&bench_path).unwrap(), benches);
            let root = std::fs::read_to_string(opened.folder.join("settings.toml")).unwrap();
            assert!(root.contains("# watched"), "{root}");

            let elsewhere = opened.home.path().join("moved");
            let moved = state.relocate(&elsewhere).unwrap();
            assert_eq!(moved.document.namespaces, saved);
            assert_eq!(moved.upgrade_error, None);
            assert_eq!(files_containing(&elsewhere, "# My Workspaces"), 1);
            assert_eq!(files_containing(&elsewhere, "# morning"), 1);
            assert_eq!(files_containing(&elsewhere, "# chosen theme"), 1);
            state.set_setting("textScale", json!(130)).unwrap();
            assert_eq!(state.setting("textScale"), Some(json!(130)));
        }
    }

    #[test]
    fn a_failure_after_the_root_is_written_puts_it_back_and_a_retry_recovers() {
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        let before = opened.bytes();
        config::during_upgrade(config::UpgradeMoment::AfterWriting, || {
            Err(config::ConfigError::Io("simulated read failure".into()))
        });
        let state = opened.open();
        let reason = config::held_upgrade(&opened.folder).unwrap();
        assert!(reason.contains("simulated read failure"), "{reason}");
        assert_eq!(opened.bytes(), before, "the old root is back");
        assert!(!state.store().uses_includes());
        assert_eq!(state.setting("textScale"), Some(json!(120)));
        assert!(state.set_setting("textScale", json!(130)).is_err());

        state.retry_upgrade().unwrap().unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        assert!(state.store().uses_includes());
        state.set_setting("textScale", json!(130)).unwrap();
    }

    #[test]
    fn a_file_changed_during_the_upgrade_pauses_saving_until_a_retry() {
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        let settings = opened.folder.join("settings.toml");
        let changed = SETTINGS.replace("120", "125");
        let written = changed.clone();
        config::during_upgrade(config::UpgradeMoment::BeforeWriting, move || {
            std::fs::write(&settings, written).unwrap();
            Ok(())
        });
        let state = opened.open();
        let reason = config::held_upgrade(&opened.folder).unwrap();
        assert!(
            reason.contains("changed while Nimble was upgrading"),
            "{reason}"
        );
        assert_eq!(
            std::fs::read_to_string(opened.folder.join("settings.toml")).unwrap(),
            changed
        );
        assert!(state.set_setting("theme", json!("dark")).is_err());

        state.retry_upgrade().unwrap().unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        assert_eq!(state.setting("textScale"), Some(json!(125)));
        state.set_setting("theme", json!("dark")).unwrap();
    }

    #[test]
    fn an_upgrade_that_would_change_settings_pauses_saving_until_a_retry() {
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        let tiling = opened.folder.join("tiling.toml");
        config::during_upgrade(config::UpgradeMoment::BeforeReading, move || {
            std::fs::write(&tiling, TILING.replace("inner = 8", "inner = 9")).unwrap();
            Ok(())
        });
        let state = opened.open();
        let reason = config::held_upgrade(&opened.folder).unwrap();
        assert!(
            reason.contains("would change the section [tiling]"),
            "{reason}"
        );
        let root = std::fs::read_to_string(opened.folder.join("settings.toml")).unwrap();
        assert_eq!(root, SETTINGS);
        assert!(state.set_setting("theme", json!("dark")).is_err());

        state.retry_upgrade().unwrap().unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        let tiling = state.store().read_namespace("tiling").unwrap().unwrap();
        assert_eq!(tiling["inner"], 9);
        state.set_setting("theme", json!("dark")).unwrap();
    }

    #[test]
    fn a_burst_of_file_changes_queues_one_retry() {
        let opened = Opened::new(&[("tiling", "version = 1\n[hooks\n")]);
        let state = opened.open();
        assert!(state.claim_retry());
        assert!(!state.claim_retry());
        assert!(!state.claim_retry());
        state.release_retry();
        assert!(state.claim_retry());
    }

    #[test]
    fn each_cause_explains_itself_and_how_nimble_tries_again() {
        use config::ConfigError;
        let changed = upgrade_reason(
            UpgradeStep::Upgrade,
            &ConfigError::Conflict {
                on_disk: "r".into(),
            },
        );
        assert!(
            changed.contains("changed while Nimble was upgrading"),
            "{changed}"
        );
        assert!(changed.contains("tries again"), "{changed}");
        let unwritable = upgrade_reason(UpgradeStep::Upgrade, &ConfigError::Io("denied".into()));
        assert!(unwritable.contains("read-only"), "{unwritable}");
        let seeded = upgrade_reason(UpgradeStep::Seed, &ConfigError::Io("denied".into()));
        assert!(seeded.contains("earlier built-in Workspaces"), "{seeded}");
    }

    #[test]
    #[should_panic(expected = "RuntimeState::open_in")]
    fn tests_never_reach_the_users_own_settings() {
        users_folder();
    }

    #[test]
    fn the_stores_open_in_the_chosen_folder() {
        let config = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let retired = data.path().join(RETIRED_TRUST_FILE);
        std::fs::write(&retired, "[]").unwrap();
        let home = tempfile::tempdir().unwrap();
        let default = config::default_folder(home.path());
        let state = RuntimeState::open_in(
            config.path().into(),
            data.path().into(),
            data.path().into(),
            &default,
        );
        assert!(!retired.exists());
        assert_eq!(state.store().folder(), default);
        assert_eq!(state.data_folder(), data.path());
        let elsewhere = tempfile::tempdir().unwrap();
        state.relocate(elsewhere.path()).unwrap();
        let reopened = RuntimeState::open_in(
            config.path().into(),
            data.path().into(),
            data.path().into(),
            &default,
        );
        assert_eq!(reopened.store().folder(), elsewhere.path());
    }

    #[test]
    fn a_deleted_configuration_comes_back_from_its_last_good_copy_and_saves() {
        for while_running in [true, false] {
            let opened = Opened::new(&[]);
            let mut state = opened.open();
            state.set_setting("theme", json!("dark")).unwrap();
            state.set_setting("textScale", json!(120)).unwrap();
            std::fs::remove_dir_all(&opened.folder).unwrap();
            if while_running {
                state.retry_upgrade().unwrap().unwrap();
            } else {
                state = opened.open();
            }
            let snapshot = state.store().load().unwrap();
            assert_eq!(snapshot.recovered_from, None);
            assert_eq!(snapshot.upgrade_error, None);
            assert_eq!(state.setting("theme"), Some(json!("dark")));
            state.set_setting("theme", json!("light")).unwrap();
            assert_eq!(opened.open().setting("theme"), Some(json!("light")));
            assert_eq!(state.setting("textScale"), Some(json!(120)));
            assert!(state.retry_upgrade().is_none());
        }
    }

    #[test]
    fn changing_to_an_emptied_folder_used_before_copies_the_current_setup() {
        let opened = Opened::new(&[]);
        let state = opened.open();
        state.set_setting("theme", json!("light")).unwrap();
        let other = opened.home.path().join("other");
        state.relocate(&other).unwrap();
        state.relocate(&opened.folder).unwrap();
        state.set_setting("theme", json!("dark")).unwrap();
        std::fs::remove_dir_all(&other).unwrap();
        std::fs::create_dir(&other).unwrap();

        let moved = state.relocate(&other).unwrap();
        assert_eq!(moved.recovered_from, None);
        assert_eq!(moved.document.namespaces["settings"]["theme"], "dark");
        state.set_setting("theme", json!("light")).unwrap();
        assert!(
            std::fs::read_to_string(other.join("settings.toml"))
                .unwrap()
                .contains("theme = \"light\"")
        );
    }

    #[test]
    fn files_from_an_earlier_version_put_back_are_upgraded_again() {
        for while_running in [true, false] {
            let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
            let mut state = opened.open();
            state.set_setting("textScale", json!(90)).unwrap();
            opened.write("settings", SETTINGS);
            opened.write("tiling", &TILING.replace("inner = 8", "inner = 6"));
            if while_running {
                state.retry_upgrade().unwrap().unwrap();
            } else {
                state = opened.open();
            }
            let snapshot = state.store().load().unwrap();
            assert_eq!(snapshot.recovered_from, None);
            assert_eq!(snapshot.document.namespaces["tiling"]["inner"], 6);
            assert_eq!(
                snapshot.document.namespaces["desks"]["named"][0]["name"],
                "Code"
            );
            assert_eq!(state.setting("textScale"), Some(json!(120)));
            state.set_setting("textScale", json!(130)).unwrap();
            assert!(state.retry_upgrade().is_none());
        }
    }

    #[test]
    fn earlier_files_that_cannot_be_upgraded_leave_the_last_working_setup_in_use() {
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        opened.open();
        opened.write("settings", SETTINGS);
        opened.write("tiling", "version = 1\n[hooks\n");
        let before = opened.bytes();
        let state = opened.open();
        let snapshot = state.store().load().unwrap();
        assert!(snapshot.upgrade_error.unwrap().contains("tiling.toml"));
        assert_eq!(snapshot.document.namespaces["tiling"]["inner"], 8);
        assert_eq!(opened.bytes(), before);
        opened.write("tiling", TILING);
        state.retry_upgrade().unwrap().unwrap();
        state.set_setting("textScale", json!(130)).unwrap();
    }

    #[test]
    fn changing_to_an_empty_folder_brings_the_theme_files_along() {
        let opened = Opened::new(&[(
            "settings",
            "version = 2\n[settings.bar.theme]\nid = \"studio\"\n",
        )]);
        let presets = opened.folder.join("presets");
        std::fs::create_dir_all(presets.join("drafts")).unwrap();
        let studio = "# Mine\ntype = \"bar\"\nname = \"Studio\"\n";
        std::fs::write(presets.join("studio.toml"), studio).unwrap();
        std::fs::write(presets.join("notes.txt"), "not a theme").unwrap();
        std::fs::write(presets.join("drafts/later.toml"), studio).unwrap();
        let state = opened.open();

        let empty = opened.home.path().join("empty");
        std::fs::create_dir_all(empty.join("presets")).unwrap();
        std::fs::write(empty.join("presets/theirs.toml"), "type = \"bar\"\n").unwrap();
        state.relocate(&empty).unwrap();
        assert_eq!(
            std::fs::read_to_string(empty.join("presets/studio.toml")).unwrap(),
            studio
        );
        assert!(empty.join("presets/theirs.toml").exists());
        assert!(!empty.join("presets/notes.txt").exists());
        assert!(!empty.join("presets/drafts").exists());

        let used = opened.home.path().join("used");
        std::fs::create_dir_all(&used).unwrap();
        std::fs::write(used.join("settings.toml"), "version = 2\n").unwrap();
        state.relocate(&used).unwrap();
        assert!(!used.join("presets").exists());
    }

    #[test]
    fn a_chosen_folder_that_goes_missing_is_left_alone_until_it_returns() {
        for empty_mount_point in [false, true] {
            let opened = Opened::new(&[]);
            let mut state = opened.open();
            let drive = opened.home.path().join("drive");
            state.relocate(&drive).unwrap();
            state.set_setting("theme", json!("dark")).unwrap();
            let aside = opened.home.path().join("aside");
            std::fs::rename(&drive, &aside).unwrap();
            if empty_mount_point {
                std::fs::create_dir(&drive).unwrap();
            }
            for restarted in [false, true] {
                if restarted {
                    state = opened.open();
                } else {
                    assert!(state.retry_upgrade().unwrap().is_err());
                }
                drop(watch::start(state.store(), |_, _| {}).unwrap());
                let snapshot = state.store().load().unwrap();
                let reason = snapshot.upgrade_error.unwrap();
                assert!(reason.contains("is empty or missing"), "{reason}");
                assert!(reason.contains("Settings → Configuration"), "{reason}");
                assert_eq!(state.set_setting("theme", json!("light")), Err(reason));
                assert_eq!(state.setting("theme"), Some(json!("dark")));
                assert_eq!(drive.exists(), empty_mount_point);
                assert!(!drive.join("settings.toml").exists());
                assert!(!drive.join("presets").exists());
            }
            if empty_mount_point {
                std::fs::remove_dir(&drive).unwrap();
            }
            std::fs::rename(&aside, &drive).unwrap();
            state.retry_upgrade().unwrap().unwrap();
            assert_eq!(state.store().load().unwrap().upgrade_error, None);
            state.set_setting("theme", json!("light")).unwrap();
        }
    }

    #[test]
    fn a_missing_chosen_folder_can_be_swapped_for_an_empty_one() {
        let opened = Opened::new(&[]);
        let state = opened.open();
        let drive = opened.home.path().join("drive");
        state.relocate(&drive).unwrap();
        state.set_setting("theme", json!("dark")).unwrap();
        for target in [opened.home.path().join("new"), drive.clone()] {
            std::fs::remove_dir_all(state.store().folder()).unwrap();
            assert!(state.retry_upgrade().unwrap().is_err());
            let moved = state.relocate(&target).unwrap();
            assert_eq!(moved.recovered_from, None);
            assert_eq!(moved.upgrade_error, None);
            assert_eq!(state.setting("theme"), Some(json!("dark")));
            state.set_setting("textScale", json!(120)).unwrap();
        }
    }

    #[test]
    fn a_deleted_root_beside_files_it_included_is_not_replaced() {
        let opened = Opened::new(&[(
            "settings",
            "version = 2\ninclude = [\"keys.toml\"]\n[settings]\ntheme = \"dark\"\n",
        )]);
        std::fs::write(opened.folder.join("keys.toml"), "[tiling]\ninner = 6\n").unwrap();
        let state = opened.open();
        std::fs::remove_file(opened.folder.join("settings.toml")).unwrap();
        for state in [state, opened.open()] {
            let _ = state.retry_upgrade();
            let reason = state.store().load().unwrap().upgrade_error.unwrap();
            assert!(reason.contains("has no settings.toml"), "{reason}");
            assert!(!opened.folder.join("settings.toml").exists());
            assert_eq!(state.setting("theme"), Some(json!("dark")));
        }
        opened.write("settings", "version = 2\ninclude = [\"keys.toml\"]\n");
        let state = opened.open();
        state.set_setting("theme", json!("light")).unwrap();
    }

    const PARTS: &[(&str, &str)] = &[
        (
            "settings.toml",
            "version = 2\ninclude = [\"parts/keys.toml\", { path = \"tiling.toml\", into = \"tiling\" }]\n[settings]\ntheme = \"dark\"\n",
        ),
        ("parts/keys.toml", "[leaders.main]\nname = \"Main\"\n"),
        ("tiling.toml", "version = 1\ninner = 6\n"),
    ];

    fn arrive(folder: &Path, names: &[&str]) {
        for name in names {
            let text = PARTS
                .iter()
                .find(|(part, _)| part == name)
                .map_or("", |(_, text)| text);
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    fn tree(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap().filter_map(Result::ok) {
            if entry.path().is_dir() {
                files.extend(tree(&entry.path()));
            } else {
                files.push((entry.path(), std::fs::read(entry.path()).unwrap()));
            }
        }
        files.sort();
        files
    }

    #[test]
    fn a_first_start_waits_for_the_settings_file_of_a_folder_still_syncing() {
        for arrived in [
            &["parts/keys.toml"][..],
            &["parts/keys.toml", "tiling.toml"],
            &[".stfolder/marker", "tiling.toml"],
            &[".stfolder/marker", ".syncthing.settings.toml.tmp"],
            &[".settings.toml.icloud"],
        ] {
            let opened = Opened::new(&[]);
            arrive(&opened.folder, arrived);
            let before = tree(&opened.folder);
            let mut state = opened.open();
            for restarted in [false, true] {
                if restarted {
                    state = opened.open();
                }
                let snapshot = state.store().load().unwrap();
                let reason = snapshot.upgrade_error.expect("the folder is waited for");
                assert!(reason.contains("no settings.toml"), "{reason}");
                assert!(reason.contains("still syncing"), "{reason}");
                assert_eq!(
                    state.set_setting("theme", json!("light")),
                    Err(reason.clone())
                );
                state.note_displays(&displays());
                let _ = crate::manager::editor::seed(&state.store(), &opened.local());
                assert_eq!(state.retry_upgrade(), Some(Err(reason)));
                assert_eq!(tree(&opened.folder), before, "{arrived:?}");
            }

            arrive(&opened.folder, &["settings.toml"]);
            if !arrived.contains(&"parts/keys.toml") || !arrived.contains(&"tiling.toml") {
                assert!(state.retry_upgrade().unwrap().is_err());
                assert_eq!(
                    std::fs::read_to_string(opened.folder.join("settings.toml")).unwrap(),
                    PARTS[0].1
                );
                arrive(&opened.folder, &["parts/keys.toml", "tiling.toml"]);
            }
            state.retry_upgrade().unwrap().unwrap();
            let snapshot = state.store().load().unwrap();
            assert_eq!(snapshot.upgrade_error, None);
            assert_eq!(snapshot.document.namespaces["settings"]["theme"], "dark");
            assert_eq!(snapshot.document.namespaces["tiling"]["inner"], 6);
            assert_eq!(
                snapshot.document.namespaces["leader"]["leaders"][0]["name"],
                "Main"
            );
            state.set_setting("theme", json!("light")).unwrap();
        }
    }

    #[test]
    fn a_new_setup_can_be_started_beside_other_files_with_an_empty_configuration() {
        let opened = Opened::new(&[]);
        arrive(&opened.folder, &["parts/keys.toml"]);
        let state = opened.open();
        assert!(state.set_setting("theme", json!("dark")).is_err());
        opened.write("settings", "version = 2\n");
        state.retry_upgrade().unwrap().unwrap();
        state.set_setting("theme", json!("dark")).unwrap();
        let namespaces = state.store().load().unwrap().document.namespaces;
        assert!(!namespaces.contains_key("desks"));
    }

    #[test]
    fn a_first_start_beside_unrelated_files_makes_a_new_setup() {
        let opened = Opened::new(&[]);
        for name in [
            ".git/config",
            ".git/hooks/mine.toml",
            ".stfolder/marker",
            ".stversions/settings~20270101.toml",
            ".stignore",
            ".DS_Store",
            "README.md",
            "presets/studio.toml",
        ] {
            arrive(&opened.folder, &[name]);
        }
        let state = opened.open();
        state.set_setting("theme", json!("dark")).unwrap();
        assert_eq!(config::held_upgrade(&opened.folder), None);
    }

    #[test]
    fn an_earlier_setup_without_a_settings_file_is_still_upgraded_beside_other_files() {
        let opened = Opened::new(&[("tiling", TILING)]);
        arrive(&opened.folder, &[".stfolder/marker", "parts/keys.toml"]);
        opened.legacy().load().unwrap();
        let state = opened.open();
        assert_eq!(config::held_upgrade(&opened.folder), None);
        let tiling = state.store().read_namespace("tiling").unwrap().unwrap();
        assert_eq!(tiling["inner"], 8);
    }

    #[test]
    fn changing_to_a_folder_still_syncing_copies_nothing_and_keeps_the_current_one() {
        let opened = Opened::new(&[("settings", "version = 2\n[settings]\ntheme = \"light\"\n")]);
        let state = opened.open();
        for arrived in [
            &["parts/keys.toml"][..],
            &["parts/keys.toml", "tiling.toml"],
            &[".stfolder/marker", "tiling.toml"],
            &[".syncthing.settings.toml.tmp"],
        ] {
            let synced = tempfile::tempdir().unwrap();
            arrive(synced.path(), arrived);
            let before = tree(synced.path());
            let error = state.relocate(synced.path()).unwrap_err();
            assert!(error.contains("no settings.toml"), "{error}");
            assert_eq!(tree(synced.path()), before, "{arrived:?}");
            assert_eq!(state.store().folder(), opened.folder);
            assert_eq!(opened.open().store().folder(), opened.folder);

            arrive(
                synced.path(),
                &["settings.toml", "parts/keys.toml", "tiling.toml"],
            );
            let moved = state.relocate(synced.path()).unwrap();
            assert_eq!(moved.document.namespaces["settings"]["theme"], "dark");
            state.relocate(&opened.folder).unwrap();
        }
    }

    #[test]
    fn changing_to_an_empty_synced_folder_copies_the_setup() {
        let opened = Opened::new(&[("settings", "version = 2\n[settings]\ntheme = \"light\"\n")]);
        let state = opened.open();
        let synced = tempfile::tempdir().unwrap();
        arrive(
            synced.path(),
            &[".stfolder/marker", ".stignore", ".git/HEAD", "README.md"],
        );
        let moved = state.relocate(synced.path()).unwrap();
        assert_eq!(moved.document.namespaces["settings"]["theme"], "light");
        assert!(synced.path().join("settings.toml").exists());
    }

    #[test]
    fn a_restored_configuration_is_announced_until_a_workspace_is_edited() {
        let opened = Opened::new(&[]);
        let state = opened.open();
        state.set_setting("theme", json!("dark")).unwrap();
        assert_eq!(config::restored_notice(&opened.folder), None);
        std::fs::remove_dir_all(&opened.folder).unwrap();
        let state = opened.open();
        state.note_displays(&displays());
        let notice = config::restored_notice(&opened.folder).unwrap();
        assert!(notice.contains("last working configuration"), "{notice}");
        assert!(notice.contains("settings.toml"), "{notice}");
        let store = state.store();
        store
            .edit_workspaces(
                &store.current_revision().unwrap(),
                &["desks"],
                &opened.local(),
                |parts| {
                    parts.insert(
                        "desks".into(),
                        json!({"named": [{"id": "code", "name": "Code"}]}),
                    );
                    Ok(())
                },
                || Ok(None),
            )
            .unwrap();
        assert_eq!(config::restored_notice(&opened.folder), None);
    }

    #[test]
    fn a_paused_setup_moved_to_an_emptied_folder_does_not_bring_its_old_one_back() {
        let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
        let other = opened.home.path().join("other");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(
            other.join("settings.toml"),
            "version = 2\n[settings]\ntextScale = 90\n",
        )
        .unwrap();
        ConfigStore::new(&other)
            .with_local(opened.local())
            .load()
            .unwrap();
        std::fs::remove_file(other.join("settings.toml")).unwrap();
        config::during_upgrade(config::UpgradeMoment::AfterWriting, || {
            Err(config::ConfigError::Io("simulated read failure".into()))
        });
        let state = opened.open();
        assert!(config::held_upgrade(&opened.folder).is_some());
        let moved = state.relocate(&other).unwrap();
        assert_eq!(moved.recovered_from, None);
        assert_eq!(moved.document.namespaces["settings"]["textScale"], 120);
        assert_eq!(moved.document.namespaces["tiling"]["inner"], 8);
        state.set_setting("textScale", json!(130)).unwrap();
    }

    #[test]
    fn a_folder_change_that_fails_copies_no_theme_files() {
        let opened = Opened::new(&[]);
        std::fs::create_dir_all(opened.folder.join("presets")).unwrap();
        std::fs::write(
            opened.folder.join("presets/studio.toml"),
            "type = \"bar\"\n",
        )
        .unwrap();
        let state = opened.open();
        opened.write("settings", "version = [");
        let empty = opened.home.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        assert!(state.relocate(&empty).is_err());
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
    }

    #[test]
    fn a_folder_change_whose_theme_files_fail_can_be_tried_again() {
        let opened = Opened::new(&[("settings", "version = 2\ninclude = [\"mine.toml\"]\n")]);
        std::fs::write(
            opened.folder.join("mine.toml"),
            "[settings]\ntheme = \"dark\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(opened.folder.join("presets")).unwrap();
        std::fs::write(
            opened.folder.join("presets/studio.toml"),
            "type = \"bar\"\n",
        )
        .unwrap();
        let state = opened.open();
        let empty = opened.home.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        std::fs::write(empty.join("presets"), "in the way").unwrap();
        assert!(state.relocate(&empty).is_err());
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 1);
        assert_eq!(state.store().folder(), opened.folder);
        std::fs::remove_file(empty.join("presets")).unwrap();
        state.relocate(&empty).unwrap();
        assert!(empty.join("presets/studio.toml").exists());
    }

    #[test]
    fn earlier_files_without_a_version_or_a_settings_file_are_upgraded_again() {
        for (settings, scale) in [(Some("# Mine\ntextScale = 110\n"), 110), (None, 90)] {
            let opened = Opened::new(&[("settings", SETTINGS), ("tiling", TILING)]);
            let state = opened.open();
            state.set_setting("textScale", json!(90)).unwrap();
            std::fs::remove_file(opened.folder.join("settings.toml")).unwrap();
            if let Some(settings) = settings {
                opened.write("settings", settings);
            }
            opened.write("tiling", &TILING.replace("inner = 8", "inner = 6"));
            state.retry_upgrade().unwrap().unwrap();
            let snapshot = state.store().load().unwrap();
            assert_eq!(snapshot.recovered_from, None);
            assert_eq!(snapshot.document.namespaces["tiling"]["inner"], 6);
            assert_eq!(state.setting("textScale"), Some(json!(scale)));
            state.set_setting("textScale", json!(130)).unwrap();
            assert_eq!(
                files_named(&opened.local(), "configuration-before-upgrade"),
                0
            );
        }
    }

    #[test]
    fn a_current_or_empty_settings_file_without_a_version_is_left_to_the_user() {
        for text in ["", "# Nothing yet\n", "[settings]\ntextScale = 110\n"] {
            let opened = Opened::new(&[("settings", SETTINGS)]);
            let state = opened.open();
            opened.write("settings", text);
            assert!(state.retry_upgrade().is_none());
            assert!(state.store().load().unwrap().recovered_from.is_some());
            assert_eq!(state.setting("textScale"), Some(json!(120)));
        }
    }

    fn files_named(folder: &Path, part: &str) -> usize {
        std::fs::read_dir(folder)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| {
                if entry.path().is_dir() {
                    files_named(&entry.path(), part)
                } else {
                    usize::from(entry.file_name().to_string_lossy().contains(part))
                }
            })
            .sum()
    }

    #[test]
    fn a_sign_in_cut_short_by_a_crash_is_removed_at_the_next_start() {
        let opened = Opened::new(&[]);
        let profiles = opened.home.path().join("data/ai-usage/codex");
        for folder in [".sign-in-a1b2c3", "codex-1"] {
            std::fs::create_dir_all(profiles.join(folder)).unwrap();
            std::fs::write(profiles.join(folder).join("auth.json"), "{}").unwrap();
        }
        opened.open();
        assert!(!profiles.join(".sign-in-a1b2c3").exists());
        assert!(profiles.join("codex-1/auth.json").exists());
    }
}
