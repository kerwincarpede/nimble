mod activation;
mod activity;
mod apps;
#[cfg(test)]
mod bench_tests;
mod late;
#[cfg(test)]
mod late_tests;
mod layout;
#[cfg(target_os = "windows")]
pub(crate) use apps::windows::current_program;
#[cfg(target_os = "windows")]
pub(crate) use layout::cached_display_names;
#[cfg(target_os = "linux")]
pub(crate) use layout::desktop_entry_named;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) use layout::leader::LeaderAppWindows;
#[cfg(target_os = "linux")]
pub(crate) use layout::leader::remember_leader_window;
#[cfg(target_os = "windows")]
pub(crate) use layout::leader::remember_windows_foreground;
#[cfg(target_os = "linux")]
pub(crate) use layout::linux::show_window;
pub(crate) use layout::{Rect as DisplayWorkArea, same_display_areas};
#[cfg(target_os = "macos")]
pub(crate) use layout::{display_uuid, screen_number};
mod profiles;
mod run;

use std::{cell::RefCell, sync::LazyLock, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::runtime::{
    RuntimeState,
    action::{Action, AppId, Platform, Target},
    announce_change,
    config::ConfigStore,
    executor::SystemLauncher,
};

use crate::leader::model::WorkspaceMode;
use activation::{
    Activations, ItemResult, LayoutPlan, check_restore, execute_action, execute_switch_action,
    plan_layout, restore_existing_item, restore_items, switch_item_placements,
};
use late::LatePlacements;
use layout::{BenchDesktop, Desktop, WindowAccess};
use profiles::{Profile, WorkspaceConfig, WorkspaceSnapshot};
use run::{Run, Settled};

#[cfg(target_os = "macos")]
pub(crate) use apps::macos::{bundle_path, names_at};

const NO_LAYOUT_DESK: &str =
    "Workspace layout unchanged: choose a Workspace for a window, or a landing Workspace.";
const MAX_ICONS: usize = 64;
const MOVED: &str = "The configuration folder changed. Reload Benches before continuing.";
const CANCELLED: &str = "The run was cancelled.";
const REMOVED: &str =
    "The Bench this item opens was removed. Choose another Bench for it in the leader menu.";
const REMOVED_PREVIOUS: &str = "The previous Bench in this session was removed.";
const REMOVED_CURRENT: &str = "The current Bench in this session was removed.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchAction {
    Back,
    Reapply,
}

pub const ACTIVATION_EVENT: &str = "workspace://activation";
pub const ACTIVITY_EVENT: &str = "workspace://activity";

static ACTIVATIONS: LazyLock<Activations> = LazyLock::new(Activations::default);

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WorkspaceRequest {
    Status,
    Load,
    Displays,
    DeskNames,
    DeskIds,
    DeskColors,
    AppRules,
    ExcludedApps {
        apps: Vec<AppId>,
    },
    SaveAppRule {
        folder: String,
        based_on: String,
        change: crate::tiling::rule_edit::RuleChange,
    },
    SaveBuiltInExclusion {
        folder: String,
        based_on: String,
        id: String,
        on: bool,
    },
    SaveReturnReopenedApps {
        folder: String,
        based_on: String,
        on: bool,
    },
    LastApp,
    Activate {
        profile_id: String,
        folder: String,
        based_on: String,
    },
    Switch {
        profile_id: String,
        folder: String,
        based_on: String,
    },
    Restore {
        profile_id: String,
        folder: String,
        based_on: String,
    },
    Activation,
    Cancel {
        id: u32,
    },
    Save {
        config: WorkspaceConfig,
        folder: String,
        based_on: String,
    },
    Apps,
    CheckApps {
        apps: Vec<AppId>,
    },
    AppIcons {
        apps: Vec<AppId>,
    },
    BundleNames {
        bundle_ids: Vec<String>,
    },
    OpenWindows,
    Activity {
        profile_id: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppRulesSnapshot {
    folder: String,
    revision: String,
    problem: Option<String>,
    float: Vec<crate::tiling::AppRule>,
    exclude: Vec<crate::tiling::AppRule>,
    built_in_exclusions: Vec<crate::tiling::built_in::BuiltInGroup>,
    return_reopened_apps: bool,
    unlisted: usize,
    pending_releases: Vec<crate::tiling::PendingExclusionRelease>,
    problems: Vec<String>,
}

fn read_tiling(store: &ConfigStore) -> (crate::tiling::TilingConfig, Option<String>) {
    use crate::tiling::TilingConfig;
    let current = store
        .peek_namespace("tiling")
        .map_err(|error| error.to_string())
        .and_then(|value| TilingConfig::from_namespace(value.as_ref()));
    let error = match current {
        Ok(config) => return (config, None),
        Err(error) => error,
    };
    if let Ok(value) = store.read_namespace("tiling")
        && let Ok(config) = TilingConfig::from_namespace(value.as_ref())
    {
        let problem = format!(
            "{error} Nimble is using the rules from its last good copy. Fix the configuration in your editor to change them."
        );
        return (config, Some(problem));
    }
    let problem = format!("{error} Fix the configuration in your editor to change the rules.");
    (TilingConfig::default(), Some(problem))
}

fn read_tiling_config(store: &ConfigStore) -> crate::tiling::TilingConfig {
    read_tiling(store).0
}

fn app_rules(
    store: &ConfigStore,
    pending: Vec<crate::tiling::PendingExclusionRelease>,
) -> Result<AppRulesSnapshot, String> {
    let revision = store
        .current_revision()
        .map_err(|error| error.to_string())?;
    let (tiling, problem) = read_tiling(store);
    let workspaces = crate::manager::desk_config::live_ids();
    let mut problems = tiling.rule_problems();
    if !workspaces.is_empty() {
        let known: Vec<&str> = workspaces.iter().map(String::as_str).collect();
        problems.extend(tiling.workspace_problems(&known));
    }
    Ok(AppRulesSnapshot {
        folder: store.folder().to_string_lossy().into_owned(),
        revision,
        problem,
        problems,
        built_in_exclusions: tiling.built_in_exclusions.listed_for(Platform::current()),
        return_reopened_apps: tiling.return_reopened_apps,
        unlisted: tiling.unlisted_rules(),
        float: tiling.app_rules(crate::tiling::Manage::Float),
        exclude: tiling.app_rules(crate::tiling::Manage::Exclude),
        pending_releases: pending,
    })
}

fn save_app_rule(
    store: &ConfigStore,
    based_on: &str,
    change: &crate::tiling::rule_edit::RuleChange,
) -> Result<(), String> {
    save_rules(store, based_on, |raw| change.apply(raw))
}

fn save_rules(
    store: &ConfigStore,
    based_on: &str,
    apply: impl Fn(Option<Value>) -> Result<Value, String>,
) -> Result<(), String> {
    let mut refused = None;
    store
        .update_namespace("tiling", based_on, |raw| {
            apply(raw).map_err(|error| {
                refused = Some(error.clone());
                crate::runtime::config::ConfigError::Invalid(error)
            })
        })
        .map(|_| ())
        .map_err(|error| refused.unwrap_or_else(|| error.to_string()))
}

fn last_app() -> Option<apps::InstalledApp> {
    #[cfg(target_os = "macos")]
    {
        layout::last_app().map(|(name, id)| apps::InstalledApp {
            name,
            file_name: None,
            other_names: Vec::new(),
            app: AppId::BundleId { id },
            args: Vec::new(),
        })
    }
    #[cfg(not(target_os = "macos"))]
    crate::manager::last_local_app().map(|(name, app)| apps::InstalledApp {
        name,
        file_name: None,
        other_names: Vec::new(),
        app,
        args: Vec::new(),
    })
}

#[tauri::command]
pub async fn workspace_request(app: AppHandle, request: WorkspaceRequest) -> Result<Value, String> {
    match request {
        WorkspaceRequest::Status => Ok(json!({ "profiles": true })),
        WorkspaceRequest::Load => {
            let handle = app.clone();
            let snapshot =
                blocking(move || profiles::load(&handle.state::<RuntimeState>().store())).await?;
            ensure_folder(&app.state::<RuntimeState>().store(), &snapshot.folder)?;
            Ok(json!(snapshot))
        }
        WorkspaceRequest::Displays => {
            let handle = app.clone();
            let displays = blocking(move || {
                let mut displays = json!(layout::inspect(&handle));
                displays["supportsWorkspaces"] = json!(crate::manager::supports_workspaces());
                displays["managesWorkspaces"] =
                    json!(crate::manager::desks_unavailable().is_none());
                Ok(displays)
            })
            .await?;
            Ok(displays)
        }
        WorkspaceRequest::DeskNames => {
            let names = blocking(move || {
                let runtime = app.state::<RuntimeState>();
                let store = runtime.store();
                let value = store
                    .read_namespace("desks")
                    .map_err(|error| error.to_string())?;
                crate::manager::desk_names(runtime.desks(&store, value).as_ref())
            })
            .await?;
            Ok(json!(names))
        }
        WorkspaceRequest::DeskIds => {
            let ids = blocking(move || {
                let runtime = app.state::<RuntimeState>();
                let store = runtime.store();
                let value = store
                    .read_namespace("desks")
                    .map_err(|error| error.to_string())?;
                crate::manager::desk_ids(runtime.desks(&store, value).as_ref())
            })
            .await?;
            Ok(json!(ids))
        }
        WorkspaceRequest::DeskColors => {
            let colors = blocking(move || {
                let runtime = app.state::<RuntimeState>();
                let store = runtime.store();
                let value = store
                    .read_namespace("desks")
                    .map_err(|error| error.to_string())?;
                crate::manager::desk_colors(runtime.desks(&store, value).as_ref())
            })
            .await?;
            Ok(json!(colors))
        }
        WorkspaceRequest::AppRules => {
            let rules = blocking(move || {
                let store = app.state::<RuntimeState>().store();
                app_rules(&store, crate::manager::pending_exclusion_releases())
            })
            .await?;
            Ok(json!(rules))
        }
        WorkspaceRequest::ExcludedApps { apps } => {
            let excluded = blocking(move || {
                let tiling = read_tiling_config(&app.state::<RuntimeState>().store());
                Ok(layout::excluded_apps(&apps, &tiling))
            })
            .await?;
            Ok(json!(excluded))
        }
        WorkspaceRequest::SaveAppRule {
            folder,
            based_on,
            change,
        } => {
            let handle = app.clone();
            let rules = blocking(move || {
                in_current_folder(
                    || handle.state::<RuntimeState>().store(),
                    &folder,
                    |store| {
                        save_app_rule(store, &based_on, &change)?;
                        app_rules(store, crate::manager::pending_exclusion_releases())
                    },
                )
            })
            .await?;
            announce_change(&app, &rules.revision);
            crate::manager::rules_changed();
            Ok(json!(rules))
        }
        WorkspaceRequest::SaveBuiltInExclusion {
            folder,
            based_on,
            id,
            on,
        } => {
            let handle = app.clone();
            let rules = blocking(move || {
                in_current_folder(
                    || handle.state::<RuntimeState>().store(),
                    &folder,
                    |store| {
                        save_rules(store, &based_on, |raw| {
                            crate::tiling::built_in::switch(raw, &id, on)
                        })?;
                        app_rules(store, crate::manager::pending_exclusion_releases())
                    },
                )
            })
            .await?;
            announce_change(&app, &rules.revision);
            crate::manager::rules_changed();
            Ok(json!(rules))
        }
        WorkspaceRequest::SaveReturnReopenedApps {
            folder,
            based_on,
            on,
        } => {
            let handle = app.clone();
            let rules = blocking(move || {
                in_current_folder(
                    || handle.state::<RuntimeState>().store(),
                    &folder,
                    |store| {
                        save_rules(store, &based_on, |raw| {
                            crate::tiling::rule_edit::switch_return_reopened_apps(raw, on)
                        })?;
                        app_rules(store, crate::manager::pending_exclusion_releases())
                    },
                )
            })
            .await?;
            announce_change(&app, &rules.revision);
            crate::manager::rules_changed();
            Ok(json!(rules))
        }
        WorkspaceRequest::LastApp => Ok(json!(blocking(|| Ok(last_app())).await?)),
        WorkspaceRequest::Activate {
            profile_id,
            folder,
            based_on,
        } => {
            let profile = load_profile(&app, profile_id, folder.clone(), based_on).await?;
            let run = begin_activate(app.clone(), profile, folder, Hooks::none())?;
            Ok(run_response(&app, Some(run)))
        }
        WorkspaceRequest::Switch {
            profile_id,
            folder,
            based_on,
        } => {
            let profile = load_profile(&app, profile_id, folder.clone(), based_on).await?;
            let run = begin_switch(app.clone(), profile, folder, Hooks::none())?;
            Ok(run_response(&app, Some(run)))
        }
        WorkspaceRequest::Restore {
            profile_id,
            folder,
            based_on,
        } => {
            let profile = load_profile(&app, profile_id, folder.clone(), based_on).await?;
            let run = begin_restore(app.clone(), profile, folder, Hooks::none(), false).await?;
            Ok(run_response(&app, Some(run)))
        }
        WorkspaceRequest::Activation => Ok(run_response(&app, ACTIVATIONS.current())),
        WorkspaceRequest::Cancel { id } => {
            let cancelled = ACTIVATIONS.cancel(id);
            announce(&app);
            Ok(run_response(&app, cancelled))
        }
        WorkspaceRequest::Save {
            config,
            folder,
            based_on,
        } => {
            let handle = app.clone();
            let snapshot = blocking(move || {
                in_current_folder(
                    || handle.state::<RuntimeState>().store(),
                    &folder,
                    |store| profiles::save(store, config, folder.clone(), &based_on),
                )
            })
            .await?;
            ensure_folder(&app.state::<RuntimeState>().store(), &snapshot.folder)?;
            announce_change(&app, &snapshot.revision);
            Ok(json!(snapshot))
        }
        WorkspaceRequest::Apps => Ok(json!(blocking(|| Ok(apps::installed())).await?)),
        WorkspaceRequest::CheckApps { apps } => {
            if apps.len() > apps::MAX_CHECKS {
                return Err(format!(
                    "Check at most {} apps at a time.",
                    apps::MAX_CHECKS
                ));
            }
            Ok(json!(blocking(move || Ok(apps::check(&apps))).await?))
        }
        WorkspaceRequest::AppIcons { apps } => {
            if apps.len() > MAX_ICONS {
                return Err(format!("Read at most {MAX_ICONS} app icons at a time."));
            }
            Ok(json!(
                blocking(move || { Ok(apps.iter().map(crate::app_icon::of).collect::<Vec<_>>()) })
                    .await?
            ))
        }
        WorkspaceRequest::BundleNames { bundle_ids } => {
            if bundle_ids.len() > apps::MAX_CHECKS {
                return Err(format!(
                    "Look up at most {} bundle IDs at a time.",
                    apps::MAX_CHECKS
                ));
            }
            Ok(json!(
                blocking(move || Ok(apps::bundle_names(&bundle_ids))).await?
            ))
        }
        WorkspaceRequest::OpenWindows => {
            let handle = app.clone();
            Ok(json!(
                blocking(move || {
                    let store = handle.state::<RuntimeState>().store();
                    let tiling = read_tiling_config(&store);
                    Ok(layout::open_windows(&handle, &tiling))
                })
                .await?
            ))
        }
        WorkspaceRequest::Activity { profile_id } => {
            check_profile_id(&profile_id)?;
            let folder = app.state::<RuntimeState>().data_folder().to_path_buf();
            Ok(json!(
                blocking(move || Ok(activity::read(&folder, &profile_id))).await?
            ))
        }
    }
}

fn check_profile_id(profile_id: &str) -> Result<(), String> {
    if profile_id.trim().is_empty() || profile_id.len() > activity::MAX_PROFILE_ID {
        Err("Choose a saved Bench.".into())
    } else {
        Ok(())
    }
}

struct Hooks {
    started: Box<dyn FnOnce() + Send>,
    finished: Box<dyn FnOnce(Option<String>) + Send>,
}

impl Hooks {
    fn none() -> Self {
        Self {
            started: Box::new(|| {}),
            finished: Box::new(|_| {}),
        }
    }
}

fn run_response(app: &AppHandle, run: Option<activation::Activation>) -> Value {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    let in_bar = crate::bar::showing_bench_progress(app);
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let in_bar = {
        let _ = app;
        false
    };
    run.map_or(Value::Null, |run| {
        let mut response = json!(run);
        response["inBar"] = json!(in_bar);
        response
    })
}

fn announce(app: &AppHandle) {
    let _ = app.emit(ACTIVATION_EVENT, ());
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    if let Some((mut progress, current_app)) = ACTIVATIONS.bench_snapshot() {
        progress.current_icon = current_app.as_ref().and_then(crate::app_icon::cached);
        if ACTIVATIONS.is_current_sequence(progress.sequence) {
            crate::bar::publish_bench(app, progress);
        }
    }
}

fn publish_bench_blocking(app: &AppHandle) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    if let Some((mut progress, current_app)) = ACTIVATIONS.bench_snapshot() {
        progress.current_icon = current_app.as_ref().and_then(crate::app_icon::of);
        if ACTIVATIONS.is_current_sequence(progress.sequence) {
            crate::bar::publish_bench(app, progress);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = app;
}

fn announce_blocking(app: &AppHandle) {
    let _ = app.emit(ACTIVATION_EVENT, ());
    publish_bench_blocking(app);
}

fn finish_run(
    app: &AppHandle,
    run_id: u32,
    profile_id: &str,
    ended: Option<activation::Activation>,
    finished: Box<dyn FnOnce(Option<String>) + Send>,
) {
    crate::manager::bench_finished(run_id);
    let Some(ended) = ended else {
        finished(None);
        return;
    };
    publish_bench_blocking(app);
    if let Some(entry) = ended.activity(activity::now()) {
        let folder = app.state::<RuntimeState>().data_folder().to_path_buf();
        if let Err(error) = activity::record(&folder, profile_id, entry) {
            eprintln!("Nimble could not record workspace activity: {error}");
        } else {
            let _ = app.emit(ACTIVITY_EVENT, profile_id);
        }
    }
    let _ = app.emit(ACTIVATION_EVENT, ());
    finished(ended.shortfall());
}

fn runnable(profile: Profile) -> Result<Profile, String> {
    let mut profile = profile.enabled()?;
    apps::follow_updates(&mut profile.items);
    Ok(profile)
}

fn open_plan<'a>(
    app: &AppHandle,
    profile: &'a Profile,
    platform: Platform,
    wayland: bool,
) -> LayoutPlan<'a, BenchDesktop<Desktop>> {
    let tiling = read_tiling_config(&app.state::<RuntimeState>().store());
    let plan = plan_layout(profile, platform, wayland, tiling, || {
        let desktop = Desktop::open(app)?;
        desktop.check_access()?;
        let displays = desktop.displays()?;
        Ok((desktop, displays))
    });
    wrap_bench_plan(plan, false)
}

fn hold_recipe<D: WindowAccess>(
    plan: &LayoutPlan<'_, BenchDesktop<D>>,
    routing: bool,
) -> Option<crate::manager::Recipe> {
    if let LayoutPlan::Selected { desktop, .. } = plan {
        desktop.routing.set(routing);
    }
    (!routing).then(crate::manager::reserve_recipe)
}

/// Whether the manager is on and places this Bench's windows itself. A Bench that took placement
/// away from it would bring every hidden window back and drop the Workspace actions in hand.
fn manager_places<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    managing: impl FnOnce() -> bool,
) -> bool {
    match plan {
        LayoutPlan::Selected { desktop, .. } => desktop.manages_desks(),
        _ => managing(),
    }
}

fn manager_is_on() -> bool {
    crate::manager::desks_unavailable().is_none()
}

pub(crate) fn bench_count(store: &crate::runtime::config::ConfigStore) -> usize {
    profiles::load(store).map_or(0, |saved| saved.config.profiles.len())
}

fn begin_activate(
    app: AppHandle,
    profile: Profile,
    folder: String,
    hooks: Hooks,
) -> Result<activation::Activation, String> {
    let profile = runnable(profile)?;
    let (progress, generation) = ACTIVATIONS.start_activate_run(&profile)?;
    crate::statistics::count(crate::statistics::Feature::BenchOpen);
    let run_id = progress.id;
    announce(&app);
    (hooks.started)();
    crate::manager::bench_started(&profile.name, run_id);
    drop(tauri::async_runtime::spawn_blocking(move || {
        let platform = Platform::current();
        let wayland = layout::wayland_for(profile.wayland_command.is_some());
        let plan = open_plan(&app, &profile, platform, wayland);
        let run = Run {
            activations: &ACTIVATIONS,
            profile: &profile,
            mode: WorkspaceMode::Activate,
            id: run_id,
            generation,
        };
        let routing = run::routes(run.mode, false, || manager_places(&plan, manager_is_on));
        let reserved = hold_recipe(&plan, routing);
        let mut requested_apps = Vec::new();
        let folder_ok = || ensure_folder(&app.state::<RuntimeState>().store(), &folder);
        let check = || run.check(folder_ok);
        let report = |item: &str, placements: &[layout::PlacementResult]| {
            ACTIVATIONS.report_placements(run_id, generation, item, placements);
            announce_blocking(&app);
        };
        let late = RefCell::new(LatePlacements::new(&plan, platform, layout::POLL));
        let done = run.execute(
            &plan,
            &profile.items,
            reserved,
            folder_ok,
            |item| {
                let target = item.targets.for_platform(platform);
                let result = execute_action(
                    item,
                    platform,
                    &SystemLauncher,
                    |app| target.app_folder().is_none() && apps::is_running(app),
                    check,
                    &mut requested_apps,
                );
                let mut late = late.borrow_mut();
                let reopened = result == ItemResult::Reused
                    && check().is_ok()
                    && bring_back(
                        &plan,
                        item,
                        platform,
                        &SystemLauncher,
                        apps::presence,
                        &mut requested_apps,
                    );
                late.after_item(opens_windows(target, &result), check, report);
                let fresh = reopened || result != ItemResult::Reused;
                let (wait, patience) = if fresh {
                    (late::FIRST_WAIT, late::FINAL_WAIT)
                } else {
                    (Duration::ZERO, Duration::ZERO)
                };
                let placements =
                    late.place_before_stopping(item, &result, (wait, patience), folder_ok, || {
                        check().is_err()
                    });
                (result, placements)
            },
            |_, _| Settled::placed(late.borrow_mut().settle(check, report)),
            || announce_blocking(&app),
        );
        finish_run(&app, run.id, &profile.id, done, hooks.finished);
    }));
    Ok(progress)
}

#[allow(clippy::too_many_arguments)]
fn focus_switch_target<D: WindowAccess>(
    activations: &Activations,
    plan: &LayoutPlan<'_, D>,
    run_id: u32,
    generation: u64,
    cancelled: bool,
    target: Option<&(AppId, D::Handle)>,
    landing_desk: Option<&str>,
) -> Option<String> {
    if cancelled {
        return None;
    }
    activations
        .with_current_run(run_id, generation, || {
            if let Some(desk) = landing_desk {
                return match plan {
                    LayoutPlan::Selected { desktop, .. } => desktop.select_desk(desk).err(),
                    LayoutPlan::Unavailable(reason) => Some(format!(
                        "Landing Workspace '{}' unchanged: {reason}",
                        crate::manager::desk_config::live_name(desk)
                    )),
                    _ => Some(format!(
                        "Landing Workspace '{}' is not supported on this platform.",
                        crate::manager::desk_config::live_name(desk)
                    )),
                };
            }
            if let Some((app_id, handle)) = target
                && let LayoutPlan::Selected { desktop, .. } = plan
            {
                let _ = desktop.focus(handle, app_id);
            }
            None
        })
        .flatten()
}

/// Runs after any landing, even when the run was cancelled part way: a Bench may have sent the
/// focused window to a hidden Workspace, so focus moves to a window you can see. A run that
/// another one replaced leaves focus to the newer run.
fn keep_focus_visible<D: WindowAccess>(
    activations: &Activations,
    plan: &LayoutPlan<'_, D>,
    run_id: u32,
    generation: u64,
) {
    if let LayoutPlan::Selected { desktop, .. } = plan
        && activations.is_current_run(run_id, generation)
    {
        desktop.focus_visible();
    }
}

fn opens_windows(target: &Target, result: &ItemResult) -> bool {
    !matches!(target, Target::App { .. } | Target::Unavailable)
        && matches!(result, ItemResult::Completed | ItemResult::HandedOff)
}

fn bring_back<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    item: &Action,
    platform: Platform,
    launcher: &dyn crate::runtime::executor::Launcher,
    presence: impl FnOnce(&AppId) -> apps::Presence,
    requested_apps: &mut activation::RequestedApps,
) -> bool {
    let Target::App { app, .. } = item.targets.for_platform(platform) else {
        return false;
    };
    if let LayoutPlan::Selected { desktop, .. } = plan {
        desktop.unhide_app(app);
    }
    let reopened = platform == Platform::Macos
        && lacks_a_window(plan, app, presence(app))
        && crate::runtime::executor::run(item, platform, launcher).is_ok();
    if reopened {
        requested_apps.push((app.clone(), Vec::new()));
    }
    reopened
}

fn lacks_a_window<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    app: &AppId,
    presence: apps::Presence,
) -> bool {
    presence.in_dock
        && match plan {
            LayoutPlan::Selected { desktop, .. } => {
                desktop.windows(app).is_ok_and(|windows| windows.is_empty())
            }
            _ => !presence.on_screen,
        }
}

fn prefer_in_view<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    held: &mut Option<(AppId, D::Handle)>,
    found: Option<(AppId, D::Handle)>,
) {
    let LayoutPlan::Selected { desktop, .. } = plan else {
        return;
    };
    let Some(found) = found else {
        return;
    };
    let shown = |target: &(AppId, D::Handle)| layout::in_view(desktop, &target.1);
    if held
        .as_ref()
        .is_none_or(|held| !shown(held) && shown(&found))
    {
        *held = Some(found);
    }
}

fn folder_is_open<D: WindowAccess>(plan: &LayoutPlan<'_, D>, app: &AppId, folder: &str) -> bool {
    let LayoutPlan::Selected { desktop, .. } = plan else {
        return true;
    };
    desktop.windows(app).map_or(true, |windows| {
        windows
            .iter()
            .any(|window| layout::names_folder(&window.title, folder))
    })
}

fn begin_switch(
    app: AppHandle,
    profile: Profile,
    folder: String,
    hooks: Hooks,
) -> Result<activation::Activation, String> {
    let profile = runnable(profile)?;
    let (progress, generation) = ACTIVATIONS.start_switch_run(&profile)?;
    crate::statistics::count(crate::statistics::Feature::BenchOpen);
    let run_id = progress.id;
    announce(&app);
    (hooks.started)();
    crate::manager::bench_started(&profile.name, run_id);
    drop(tauri::async_runtime::spawn_blocking(move || {
        let platform = Platform::current();
        let wayland = layout::wayland_for(profile.wayland_command.is_some());
        let plan = open_plan(&app, &profile, platform, wayland);
        let run = Run {
            activations: &ACTIVATIONS,
            profile: &profile,
            mode: WorkspaceMode::Switch,
            id: run_id,
            generation,
        };
        let reserved = hold_recipe(&plan, run::routes(run.mode, false, || true));
        let mut requested_apps = Vec::new();
        let focus_target = RefCell::new(None);
        let folder_ok = || ensure_folder(&app.state::<RuntimeState>().store(), &folder);
        let check = || run.check(folder_ok);
        let report = |item: &str, placements: &[layout::PlacementResult]| {
            ACTIVATIONS.report_placements(run_id, generation, item, placements);
            announce_blocking(&app);
        };
        let late = RefCell::new(LatePlacements::new(&plan, platform, layout::POLL));
        let kept = RefCell::new(Vec::new());
        let done = run.execute(
            &plan,
            &profile.items,
            reserved,
            folder_ok,
            |item| {
                let target = item.targets.for_platform(platform);
                let result = execute_switch_action(
                    item,
                    platform,
                    &SystemLauncher,
                    |app| {
                        apps::is_running(app)
                            && target
                                .app_folder()
                                .is_none_or(|folder| folder_is_open(&plan, app, folder))
                    },
                    check,
                    &mut requested_apps,
                    &profile.rerun_on_switch,
                );
                let mut late = late.borrow_mut();
                late.after_item(opens_windows(target, &result), check, report);
                if matches!(result, ItemResult::HandedOff | ItemResult::AlreadyRequested) {
                    let placements = late.place_before_stopping(
                        item,
                        &result,
                        (late::FIRST_WAIT, late::FINAL_WAIT),
                        folder_ok,
                        || check().is_err(),
                    );
                    return (result, placements);
                }
                let (placements, candidate) =
                    switch_item_placements(&plan, item, platform, &result, false, folder_ok);
                kept.borrow_mut().extend(placements.iter().cloned());
                prefer_in_view(&plan, &mut focus_target.borrow_mut(), candidate);
                (result, placements)
            },
            |_, _| {
                let mut late = late.borrow_mut();
                let mut placements = kept.take();
                placements.extend(late.settle(check, report));
                let mut focus = focus_target.take();
                prefer_in_view(&plan, &mut focus, late.focus.take());
                Settled { placements, focus }
            },
            || announce_blocking(&app),
        );
        finish_run(&app, run.id, &profile.id, done, hooks.finished);
    }));
    Ok(progress)
}

fn bench_desks<'a, D: WindowAccess>(
    profile: &'a Profile,
    plan: &'a LayoutPlan<'_, D>,
) -> Vec<(&'a str, String)> {
    let LayoutPlan::Selected {
        desktop,
        placements,
        ..
    } = plan
    else {
        return Vec::new();
    };
    let mut desks: Vec<(&str, String)> = Vec::new();
    for name in placements
        .iter()
        .filter_map(|placement| placement.desk.as_deref())
        .chain(profile.landing_desk.as_deref())
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        let id = desktop.desk_id(name);
        if !desks.iter().any(|(_, seen)| *seen == id) {
            desks.push((name, id));
        }
    }
    desks
}

fn apply_desk_layout<D: WindowAccess>(
    activations: &Activations,
    profile: &Profile,
    plan: &LayoutPlan<'_, D>,
    run_id: u32,
    generation: u64,
    cancelled: bool,
) -> Option<String> {
    let legacy = profile.workspace_mode().is_some();
    if cancelled || (!legacy && profile.workspace_layouts.is_empty()) {
        return None;
    }
    activations
        .with_current_run(run_id, generation, || {
            if matches!(plan, LayoutPlan::Wayland { .. }) {
                return legacy
                    .then(|| "Workspace layout is not supported on this platform.".into());
            }
            if let LayoutPlan::Unavailable(reason) = plan {
                let landing_mode = profile.landing_desk.as_deref().and_then(|name| {
                    let id = crate::manager::workspace_id(name.trim());
                    profile.workspace_mode_for(&id, crate::manager::workspace_id)
                });
                return (legacy || landing_mode.is_some())
                    .then(|| format!("Workspace layout unchanged: {reason}"));
            }
            let LayoutPlan::Selected { desktop, .. } = plan else {
                return legacy.then(|| NO_LAYOUT_DESK.into());
            };
            let desks = bench_desks(profile, plan);
            if desks.is_empty() {
                return legacy.then(|| NO_LAYOUT_DESK.into());
            }
            let failed: Vec<String> = desks
                .into_iter()
                .filter_map(|(desk, id)| {
                    let mode = profile.workspace_mode_for(&id, |key| desktop.desk_id(key))?;
                    let reason = desktop.set_desk_layout(desk, mode).err()?;
                    Some(format!(
                        "Workspace '{}' layout unchanged: {reason}",
                        crate::manager::desk_config::live_name(desk)
                    ))
                })
                .collect();
            (!failed.is_empty()).then(|| failed.join(" "))
        })
        .flatten()
}

/// Runs after the Workspaces have their layouts, since changing a layout can rearrange windows.
fn apply_desk_order<D: WindowAccess>(
    activations: &Activations,
    plan: &LayoutPlan<'_, D>,
    run_id: u32,
    generation: u64,
    cancelled: bool,
) -> Option<String> {
    let LayoutPlan::Selected {
        desktop,
        placements,
        ..
    } = plan
    else {
        return None;
    };
    if cancelled {
        return None;
    }
    activations
        .with_current_run(run_id, generation, || desktop.order_joined(placements))
        .flatten()
}

fn notes(first: Option<String>, second: Option<String>) -> Option<String> {
    match (first, second) {
        (Some(first), Some(second)) => Some(format!("{first} {second}")),
        (first, second) => first.or(second),
    }
}

fn wrap_bench_plan<D: WindowAccess>(
    plan: LayoutPlan<'_, D>,
    routing: bool,
) -> LayoutPlan<'_, BenchDesktop<D>> {
    match plan {
        LayoutPlan::Selected {
            desktop,
            displays,
            placements,
            ambiguous,
            lone,
            exact_topology,
            tiling,
        } => LayoutPlan::Selected {
            desktop: BenchDesktop {
                desktop,
                routing: routing.into(),
                joined: Default::default(),
            },
            displays,
            placements,
            ambiguous,
            lone,
            exact_topology,
            tiling,
        },
        LayoutPlan::None => LayoutPlan::None,
        LayoutPlan::Unavailable(reason) => LayoutPlan::Unavailable(reason),
        LayoutPlan::Wayland {
            command,
            has_linux_layouts,
        } => LayoutPlan::Wayland {
            command,
            has_linux_layouts,
        },
    }
}

async fn begin_restore(
    app: AppHandle,
    profile: Profile,
    folder: String,
    hooks: Hooks,
    reapply: bool,
) -> Result<activation::Activation, String> {
    let platform = Platform::current();
    let wayland = layout::wayland_for(profile.wayland_command.is_some());
    let profile = runnable(profile)?;
    check_restore(&profile, platform, wayland)?;
    let (reserved, mut started) = tauri::async_runtime::channel(1);
    drop(tauri::async_runtime::spawn_blocking(move || {
        let plan = open_plan(&app, &profile, platform, wayland);
        let items = restore_items(&profile, platform, &plan);
        let started_run = ACTIVATIONS.start_restore_run(&profile, &items);
        let (progress, generation) = match started_run {
            Ok((progress, generation)) => {
                let _ = reserved.blocking_send(Ok(progress.clone()));
                (progress, generation)
            }
            Err(error) => {
                let _ = reserved.blocking_send(Err(error));
                return;
            }
        };
        let run = Run {
            activations: &ACTIVATIONS,
            profile: &profile,
            mode: WorkspaceMode::Restore,
            id: progress.id,
            generation,
        };
        let routing = run::routes(run.mode, reapply, || manager_places(&plan, manager_is_on));
        let reserved = hold_recipe(&plan, routing);
        announce_blocking(&app);
        (hooks.started)();
        crate::manager::bench_started(&profile.name, run.id);
        let folder_ok = || ensure_folder(&app.state::<RuntimeState>().store(), &folder);
        let check = || run.check(folder_ok);
        let done = run.execute(
            &plan,
            &items,
            reserved,
            folder_ok,
            |item| restore_existing_item(&plan, item, platform, check),
            |_, collected| Settled::placed(collected.to_vec()),
            || announce_blocking(&app),
        );
        finish_run(&app, run.id, &profile.id, done, hooks.finished);
    }));
    started
        .recv()
        .await
        .ok_or("Rearrange stopped before it started.")?
}

/// A Bench that a Leader key names.
pub enum Pressed {
    Saved(String, WorkspaceMode),
    Action(BenchAction),
}

/// The plate of the Bench a pressed key is about to run, or None when it can't start.
pub(crate) async fn caught(
    app: &AppHandle,
    pressed: Pressed,
    at: f64,
) -> Option<crate::bar::bench::CaughtBench> {
    let mode = match pressed {
        Pressed::Saved(_, mode) => mode,
        Pressed::Action(BenchAction::Back) => WorkspaceMode::Switch,
        Pressed::Action(BenchAction::Reapply) => WorkspaceMode::Restore,
    };
    if ACTIVATIONS.is_busy_for(mode) {
        return None;
    }
    let handle = app.clone();
    let profile = blocking(move || {
        let snapshot = profiles::load(&handle.state::<RuntimeState>().store())?;
        match pressed {
            Pressed::Saved(id, _) => resolve(snapshot, &id, REMOVED),
            Pressed::Action(action) => resolve_bench_action(&ACTIVATIONS, snapshot, action),
        }?
        .enabled()
    })
    .await
    .ok()?;
    (!profile.items.is_empty()).then_some(crate::bar::bench::CaughtBench {
        profile_id: profile.id,
        color: profile.color,
        glyph: profile.glyph,
        at,
    })
}

pub async fn run_saved(
    app: &AppHandle,
    profile_id: &str,
    mode: WorkspaceMode,
    claim: impl Future<Output = Result<(), String>>,
    started: impl FnOnce() + Send + 'static,
    finished: impl FnOnce(Option<String>) + Send + 'static,
) -> Result<Value, String> {
    let handle = app.clone();
    let id = profile_id.to_owned();
    let (profile, folder) = blocking(move || {
        let snapshot = profiles::load(&handle.state::<RuntimeState>().store())?;
        let folder = snapshot.folder.clone();
        Ok((resolve(snapshot, &id, REMOVED)?, folder))
    })
    .await?;
    ensure_folder(&app.state::<RuntimeState>().store(), &folder)?;
    claim.await?;
    let hooks = Hooks {
        started: Box::new(started),
        finished: Box::new(finished),
    };
    let progress = match mode {
        WorkspaceMode::Activate => begin_activate(app.clone(), profile, folder, hooks)?,
        WorkspaceMode::Switch => begin_switch(app.clone(), profile, folder, hooks)?,
        WorkspaceMode::Restore => begin_restore(app.clone(), profile, folder, hooks, false).await?,
    };
    Ok(json!(progress))
}

fn resolve_bench_action(
    activations: &Activations,
    snapshot: WorkspaceSnapshot,
    action: BenchAction,
) -> Result<Profile, String> {
    let (target_id, missing) = match action {
        BenchAction::Back => (
            activations
                .previous_bench()
                .ok_or("No previous Bench in this session.")?,
            REMOVED_PREVIOUS,
        ),
        BenchAction::Reapply => (
            activations
                .current_bench()
                .ok_or("No current Bench in this session. Switch to or launch a Bench first.")?,
            REMOVED_CURRENT,
        ),
    };
    resolve(snapshot, &target_id, missing)
}

pub async fn run_bench(
    app: &AppHandle,
    action: BenchAction,
    claim: impl Future<Output = Result<(), String>>,
    started: impl FnOnce() + Send + 'static,
    finished: impl FnOnce(Option<String>) + Send + 'static,
) -> Result<Value, String> {
    let handle = app.clone();
    let (profile, folder) = blocking(move || {
        let snapshot = profiles::load(&handle.state::<RuntimeState>().store())?;
        let folder = snapshot.folder.clone();
        Ok((
            resolve_bench_action(&ACTIVATIONS, snapshot, action)?,
            folder,
        ))
    })
    .await?;
    ensure_folder(&app.state::<RuntimeState>().store(), &folder)?;
    claim.await?;
    let hooks = Hooks {
        started: Box::new(started),
        finished: Box::new(finished),
    };
    let progress = match action {
        BenchAction::Back => begin_switch(app.clone(), profile, folder, hooks)?,
        BenchAction::Reapply => begin_restore(app.clone(), profile, folder, hooks, true).await?,
    };
    Ok(json!(progress))
}

pub fn run_cli(app: &AppHandle, command: &str, target: Option<&str>) -> Result<(), String> {
    let store = app.state::<RuntimeState>().store();
    let snapshot = profiles::load(&store)?;
    let folder = snapshot.folder.clone();
    ensure_folder(&store, &folder)?;
    match command {
        "bench-switch" => {
            let name = target.ok_or("Pass the name of a Bench to switch to.")?;
            let profile = resolve_by_name(snapshot, name)?;
            begin_switch(app.clone(), profile, folder, Hooks::none())?;
            Ok(())
        }
        "bench-back" => {
            let profile = resolve_bench_action(&ACTIVATIONS, snapshot, BenchAction::Back)?;
            begin_switch(app.clone(), profile, folder, Hooks::none())?;
            Ok(())
        }
        "bench-reapply" => {
            let profile = resolve_bench_action(&ACTIVATIONS, snapshot, BenchAction::Reapply)?;
            tauri::async_runtime::block_on(begin_restore(
                app.clone(),
                profile,
                folder,
                Hooks::none(),
                true,
            ))?;
            Ok(())
        }
        _ => Err(format!("Unknown Bench command: {command}")),
    }
}

/// How long a running app gets to open a new window before its last one is raised.
#[cfg(any(target_os = "linux", target_os = "windows"))]
const CUT_REUSE: Duration = Duration::from_millis(1500);
#[cfg(any(target_os = "linux", target_os = "windows"))]
const CUT_START: Duration = Duration::from_secs(20);
#[cfg(any(target_os = "linux", target_os = "windows"))]
const FOREGROUND_CHECKS: usize = 5;

/// The names of the saved Benches, in the order the user keeps them.
pub(crate) fn bench_names(app: &AppHandle) -> Result<Vec<String>, String> {
    let store = app.state::<RuntimeState>().store();
    Ok(profiles::load(&store)?
        .config
        .profiles
        .into_iter()
        .map(|profile| profile.name)
        .collect())
}

/// The windows an app has before a cut opens it.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) fn cut_windows(app: &AppHandle, target: &AppId) -> Vec<usize> {
    let Ok(desktop) = layout::Desktop::open(app) else {
        return Vec::new();
    };
    desktop
        .windows(target)
        .unwrap_or_default()
        .iter()
        .map(|window| desktop.cut_key(&window.handle))
        .collect()
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) fn settled_foreground(app: &AppHandle) -> Option<usize> {
    let desktop = layout::Desktop::open(app).ok()?;
    let mut last = desktop.foreground().unwrap_or_default();
    for _ in 0..FOREGROUND_CHECKS {
        std::thread::sleep(layout::POLL);
        let now = desktop.foreground().unwrap_or_default();
        if now == last {
            break;
        }
        last = now;
    }
    Some(last)
}

/// Brings the app a cut opened to the front, unless the user moves on first.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) fn focus_cut_app(
    app: &AppHandle,
    target: &AppId,
    mut foreground: usize,
    before: &[usize],
) {
    let Ok(desktop) = layout::Desktop::open(app) else {
        return;
    };
    let started = std::time::Instant::now();
    let mut reused = before.is_empty();
    while started.elapsed() < CUT_START {
        let windows = desktop.recent_windows(target).unwrap_or_default();
        if desktop
            .foreground()
            .is_some_and(|window| window != foreground)
        {
            return;
        }
        if let Some(window) = windows
            .iter()
            .find(|window| !before.contains(&desktop.cut_key(&window.handle)))
        {
            let _ = desktop.focus(&window.handle, target);
            return;
        }
        if !reused && started.elapsed() >= CUT_REUSE {
            reused = true;
            let shown = windows
                .iter()
                .find(|window| !desktop.hidden_by_nimble(&window.handle));
            if let Some(window) = shown.or(windows.first()) {
                if shown.is_none() {
                    let id = desktop.cut_key(&window.handle) as crate::tiling::WindowId;
                    let _ = crate::manager::show_leader_app(target, &[id]);
                }
                let _ = desktop.focus(&window.handle, target);
                std::thread::sleep(layout::POLL);
                foreground = desktop.foreground().unwrap_or(foreground);
            }
        }
        std::thread::sleep(layout::POLL);
    }
}

pub(crate) fn check_apps(apps: &[AppId]) -> Vec<bool> {
    apps::check(apps)
}

pub(crate) fn switch_from_workspace_action(
    app: &AppHandle,
    name: &str,
    on_finish: Box<dyn FnOnce() + Send>,
) -> Result<(), String> {
    let store = app.state::<RuntimeState>().store();
    let snapshot = profiles::load(&store)?;
    let folder = snapshot.folder.clone();
    ensure_folder(&store, &folder)?;
    let profile = resolve_by_name(snapshot, name)?;
    let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
    let hooks = Hooks {
        started: Box::new(|| {}),
        finished: Box::new(move |shortfall| {
            let _ = done_tx.send(shortfall);
            on_finish();
        }),
    };
    begin_switch(app.clone(), profile, folder, hooks)?;
    match done_rx.recv_timeout(std::time::Duration::from_secs(60)) {
        Ok(None) => Ok(()),
        Ok(Some(shortfall)) => Err(shortfall),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            Err("The Bench switch did not finish within 60 seconds.".into())
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Err("The Bench switch stopped before finishing.".into())
        }
    }
}

fn resolve_by_name(snapshot: WorkspaceSnapshot, name: &str) -> Result<Profile, String> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return Err("Name the Bench to switch to.".into());
    }
    let mut matches = snapshot
        .config
        .profiles
        .iter()
        .filter(|profile| profile.name.trim().to_lowercase() == wanted);
    let Some(first) = matches.next() else {
        return Err(format!("No Bench is called \"{}\".", name.trim()));
    };
    if matches.next().is_some() {
        return Err(format!(
            "More than one Bench is called \"{}\".",
            name.trim()
        ));
    }
    let id = first.id.clone();
    let missing = format!("No Bench is called \"{}\".", name.trim());
    resolve(snapshot, &id, &missing)
}

fn resolve(
    snapshot: WorkspaceSnapshot,
    profile_id: &str,
    missing: &str,
) -> Result<Profile, String> {
    if let Some(error) = snapshot.profile_errors.get(profile_id) {
        return Err(error.clone());
    }
    snapshot
        .config
        .profiles
        .into_iter()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| missing.into())
}

async fn load_profile(
    app: &AppHandle,
    profile_id: String,
    folder: String,
    based_on: String,
) -> Result<Profile, String> {
    let handle = app.clone();
    let requested_folder = folder.clone();
    let profile = blocking(move || {
        in_current_folder(
            || handle.state::<RuntimeState>().store(),
            &folder,
            |store| {
                let snapshot = profiles::load(store)?;
                if snapshot.revision != based_on {
                    return Err(
                        "The configuration changed. Reload the Benches before running one.".into(),
                    );
                }
                resolve(snapshot, &profile_id, "This Bench could not be found.")
            },
        )
    })
    .await?;
    ensure_folder(&app.state::<RuntimeState>().store(), &requested_folder)?;
    Ok(profile)
}

fn ensure_folder(store: &ConfigStore, folder: &str) -> Result<(), String> {
    if store.folder().to_string_lossy() == folder {
        Ok(())
    } else {
        Err(MOVED.into())
    }
}

fn in_current_folder<T>(
    current_store: impl Fn() -> ConfigStore,
    folder: &str,
    work: impl FnOnce(&ConfigStore) -> Result<T, String>,
) -> Result<T, String> {
    let store = current_store();
    ensure_folder(&store, folder)?;
    let result = work(&store);
    ensure_folder(&current_store(), folder)?;
    result
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

pub fn namespace_schema() -> schemars::Schema {
    schemars::schema_for!(profiles::WorkspaceConfig)
}

pub fn check_namespace(value: &serde_json::Value) -> Result<(), String> {
    profiles::check_namespace(value)
}

pub(crate) fn zone_overlay_area(app: &AppHandle, id: &str) -> Result<crate::tiling::Rect, String> {
    let displays = layout::inspect(app);
    if displays.wayland {
        return Err("Editing on the display isn’t available on Wayland.".into());
    }
    let area = displays
        .displays
        .into_iter()
        .find(|display| display.id == id)
        .map(|display| display.work_area)
        .filter(|area| area.width > 0 && area.height > 0)
        .ok_or("Connect this display to edit zones on it.")?;
    Ok(crate::tiling::Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    })
}

#[cfg(target_os = "linux")]
pub(crate) fn is_wayland_session() -> bool {
    layout::session_wayland()
}

#[cfg(target_os = "linux")]
pub(crate) fn icon_of_pid(pid: u32) -> Option<String> {
    let id = apps::linux::desktop_entry_of_pid(pid)?;
    crate::app_icon::of(&AppId::DesktopId { id })
}

pub(crate) fn manager_observation(app: &AppHandle, supported: bool) -> crate::manager::Observation {
    let info = layout::inspect(app);
    #[cfg(target_os = "macos")]
    let focused = layout::focused_app();
    #[cfg(not(target_os = "macos"))]
    let focused = None;
    let displays = info
        .displays
        .iter()
        .map(|display| {
            let value = serde_json::to_value(display).unwrap_or_default();
            #[cfg(target_os = "macos")]
            let value = {
                let mut value = value;
                if let Some(native) = display.app_kit {
                    value["appKitScreenIndex"] = serde_json::json!(native.index);
                    value["builtIn"] = serde_json::json!(native.built_in);
                    if native.system_bottom_inset > 0 {
                        value["systemBottomInset"] = serde_json::json!(native.system_bottom_inset);
                    }
                }
                value
            };
            #[cfg(windows)]
            let value = {
                let mut value = value;
                if let Some(dpi) = layout::display_dpi(display.work_area) {
                    value["dpi"] = serde_json::json!(dpi);
                }
                value
            };
            value
        })
        .collect();
    crate::manager::Observation {
        supported,
        permission: info.unavailable.is_none(),
        focused,
        displays,
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn window_manager_conflict() -> Option<String> {
    layout::window_manager_conflict()
}

#[cfg(windows)]
pub(crate) fn window_manager_conflict() -> Option<String> {
    apps::windows::window_manager_conflict()
}

#[cfg(target_os = "linux")]
pub(crate) fn window_manager_conflict() -> Option<String> {
    crate::tiling::x11_desktop::window_manager_conflict()
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub(crate) fn window_manager_conflict() -> Option<String> {
    None
}

/// The app that owns a Windows process, from its packaged app ID or
/// executable path.
#[cfg(windows)]
pub(crate) fn app_of_pid(pid: u32) -> Option<AppId> {
    apps::windows::app_of_pid(pid, &mut vec![0; 32_768])
}

#[cfg(windows)]
pub(crate) fn app_of_frame(window: ::windows::Win32::Foundation::HWND) -> Option<AppId> {
    layout::frame_app_id(window).map(|id| AppId::Aumid { id })
}

/// The desktop entry that launched a Linux process.
#[cfg(target_os = "linux")]
pub(crate) fn app_of_pid(pid: u32) -> Option<AppId> {
    apps::linux::desktop_entry_of_pid(pid).map(|id| AppId::DesktopId { id })
}

/// The key that recovery stores for an app, the same one Bench uses.
#[cfg(any(windows, target_os = "linux", test))]
pub(crate) fn app_key(app: &AppId) -> String {
    apps::identity_key(app)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_folder_switch_during_work_invalidates_the_result() {
        let current = Cell::new("original");
        let result = in_current_folder(
            || ConfigStore::new(current.get()),
            "original",
            |store| {
                assert_eq!(store.folder().to_str(), Some("original"));
                current.set("moved");
                Ok(())
            },
        );
        assert_eq!(result, Err(MOVED.into()));
        let result = in_current_folder(
            || ConfigStore::new(current.get()),
            "original",
            |_| panic!("work in an abandoned folder must not start"),
        );
        assert_eq!(result, Err::<(), _>(MOVED.into()));
    }

    fn snapshot(profiles: Vec<Profile>, errors: &[(&str, &str)]) -> WorkspaceSnapshot {
        WorkspaceSnapshot {
            folder: "/config".into(),
            revision: "r1".into(),
            recovered_from: None,
            config: WorkspaceConfig { profiles },
            profile_errors: errors
                .iter()
                .map(|(id, error)| ((*id).to_string(), (*error).to_string()))
                .collect(),
        }
    }

    fn profile(id: &str, name: &str) -> Profile {
        Profile {
            id: id.into(),
            name: name.into(),
            items: Vec::new(),
            layouts: Vec::new(),
            wayland_command: None,
            color: None,
            glyph: None,
            workspace_layout: None,
            workspace_layouts: Default::default(),
            landing_desk: None,
            rerun_on_switch: Vec::new(),
            disabled_items: Vec::new(),
        }
    }

    #[test]
    fn new_requests_parse_with_camel_case_fields() {
        let request: WorkspaceRequest = serde_json::from_value(json!({
            "kind": "checkApps",
            "apps": [{ "kind": "desktopId", "id": "org.example.App" }],
        }))
        .unwrap();
        assert!(matches!(request, WorkspaceRequest::CheckApps { apps } if apps.len() == 1));
        let request: WorkspaceRequest =
            serde_json::from_value(json!({ "kind": "activity", "profileId": "work" })).unwrap();
        assert!(
            matches!(request, WorkspaceRequest::Activity { profile_id } if profile_id == "work")
        );
        for kind in ["apps", "openWindows", "appRules", "lastApp"] {
            assert!(serde_json::from_value::<WorkspaceRequest>(json!({ "kind": kind })).is_ok());
        }
        let save = serde_json::from_value::<WorkspaceRequest>(json!({
            "kind": "saveAppRule",
            "folder": "/config",
            "basedOn": "r1",
            "change": {"label": "Rider", "apps": [{"bundleId": "com.jetbrains.rider"}], "rule": "excludeFromManagement"},
        }))
        .unwrap();
        assert!(matches!(
            save,
            WorkspaceRequest::SaveAppRule { change, .. }
                if change.rule == crate::tiling::rules::AppPlacementRule::ExcludeFromManagement
                    && change.remove.is_empty()
        ));
        assert!(
            serde_json::from_value::<WorkspaceRequest>(json!({
                "kind": "saveAppRule", "folder": "/config", "basedOn": "r1",
                "change": {"label": null, "apps": [], "rule": "tile"},
            }))
            .is_err()
        );
        assert!(check_profile_id("work").is_ok());
        assert!(check_profile_id(" ").is_err());
        assert!(check_profile_id(&"x".repeat(activity::MAX_PROFILE_ID + 1)).is_err());
    }

    #[test]
    fn stored_profile_ids_resolve_by_id_not_by_name() {
        let found = resolve(
            snapshot(vec![profile("a", "Work"), profile("b", "Home")], &[]),
            "b",
            REMOVED,
        )
        .unwrap();
        assert_eq!(found.name, "Home");
        let renamed = resolve(snapshot(vec![profile("b", "Evening")], &[]), "b", REMOVED);
        assert_eq!(renamed.unwrap().name, "Evening");
    }

    #[test]
    fn removed_and_damaged_profiles_are_refused_without_a_fallback() {
        let removed = resolve(snapshot(vec![profile("other", "Work")], &[]), "a", REMOVED);
        assert_eq!(removed.unwrap_err(), REMOVED);
        let damaged = resolve(
            snapshot(
                vec![profile("a", "Work")],
                &[("a", "Each item in Work needs a unique ID.")],
            ),
            "a",
            REMOVED,
        );
        assert_eq!(damaged.unwrap_err(), "Each item in Work needs a unique ID.");
    }

    #[test]
    fn switch_requests_bench_actions_and_resolve_by_name_work() {
        let req: WorkspaceRequest = serde_json::from_value(json!({
            "kind": "switch",
            "profileId": "work",
            "folder": "/config",
            "basedOn": "r1",
        }))
        .unwrap();
        assert!(matches!(
            req,
            WorkspaceRequest::Switch { profile_id, .. } if profile_id == "work"
        ));
        assert!(matches!(BenchAction::Back, BenchAction::Back));
        assert!(matches!(BenchAction::Reapply, BenchAction::Reapply));

        let found = resolve_by_name(
            snapshot(vec![profile("a", "Work"), profile("b", "Home")], &[]),
            " work ",
        )
        .unwrap();
        assert_eq!(found.id, "a");

        assert!(resolve_by_name(snapshot(vec![profile("a", "Work")], &[]), "  ").is_err());
        assert!(
            resolve_by_name(snapshot(vec![profile("a", "Work")], &[]), "Focus")
                .unwrap_err()
                .contains("No Bench is called \"Focus\"")
        );
        assert!(
            resolve_by_name(
                snapshot(vec![profile("a", "Work"), profile("b", "work")], &[]),
                "Work"
            )
            .unwrap_err()
            .contains("More than one Bench")
        );
    }

    #[test]
    fn focus_switch_target_skips_cancelled_and_superseded_runs() {
        use std::cell::RefCell;

        use crate::runtime::action::{Action, PlatformTargets, Target};

        struct FocusDesktop(RefCell<Vec<u32>>);
        impl WindowAccess for FocusDesktop {
            type Handle = u32;

            fn windows(&self, _: &AppId) -> Result<Vec<layout::Window<Self::Handle>>, String> {
                Ok(Vec::new())
            }

            fn place(&self, _: &Self::Handle, _: &AppId, _: layout::Rect) -> Result<(), String> {
                Ok(())
            }

            fn focus(&self, window: &Self::Handle, _: &AppId) -> Result<(), String> {
                self.0.borrow_mut().push(*window);
                Ok(())
            }

            fn select_desk(&self, desk: &str) -> Result<(), String> {
                if desk != "dev" {
                    return Err("Unknown desk.".into());
                }
                self.0.borrow_mut().push(777);
                Ok(())
            }
        }

        let app_id = AppId::DesktopId {
            id: "org.example.Editor".into(),
        };
        let mut bench_a = profile("a", "Bench A");
        bench_a.items.push(Action {
            id: "ed".into(),
            label: "Editor".into(),
            targets: PlatformTargets {
                linux: Target::App {
                    app: app_id.clone(),
                    folder: None,
                    args: Vec::new(),
                },
                ..PlatformTargets::default()
            },
        });
        let mut bench_b = profile("b", "Bench B");
        bench_b.items = bench_a.items.clone();

        let activations = Activations::default();
        let (run_a, gen_a) = activations.start_switch_run(&bench_a).unwrap();
        let desktop = FocusDesktop(RefCell::new(Vec::new()));
        let plan = LayoutPlan::Selected {
            desktop,
            displays: Vec::new(),
            placements: &[],
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Default::default(),
        };
        let target = (app_id, 42);

        focus_switch_target(
            &activations,
            &plan,
            run_a.id,
            gen_a,
            true,
            Some(&target),
            None,
        );
        let LayoutPlan::Selected { desktop, .. } = &plan else {
            unreachable!()
        };
        assert!(desktop.0.borrow().is_empty());

        focus_switch_target(
            &activations,
            &plan,
            run_a.id,
            gen_a,
            false,
            Some(&target),
            None,
        );
        assert_eq!(*desktop.0.borrow(), [42]);

        let (run_b, gen_b) = activations.start_switch_run(&bench_b).unwrap();
        focus_switch_target(
            &activations,
            &plan,
            run_a.id,
            gen_a,
            false,
            Some(&target),
            None,
        );
        focus_switch_target(
            &activations,
            &plan,
            run_a.id,
            gen_a,
            false,
            Some(&target),
            Some("dev"),
        );
        assert_eq!(*desktop.0.borrow(), [42]);

        focus_switch_target(
            &activations,
            &plan,
            run_b.id,
            gen_b,
            false,
            Some(&(target.0.clone(), 99)),
            None,
        );
        assert_eq!(*desktop.0.borrow(), [42, 99]);
        assert_eq!(
            focus_switch_target(
                &activations,
                &plan,
                run_b.id,
                gen_b,
                false,
                Some(&target),
                Some("dev")
            ),
            None
        );
        assert_eq!(*desktop.0.borrow(), [42, 99, 777]);
        assert_eq!(
            focus_switch_target(
                &activations,
                &plan,
                run_b.id,
                gen_b,
                false,
                Some(&target),
                Some("unknown")
            ),
            Some("Unknown desk.".into())
        );
        assert_eq!(*desktop.0.borrow(), [42, 99, 777]);
        activations.cancel(run_b.id);
        focus_switch_target(
            &activations,
            &plan,
            run_b.id,
            gen_b,
            false,
            Some(&target),
            Some("dev"),
        );
        assert_eq!(*desktop.0.borrow(), [42, 99, 777]);
    }

    #[test]
    fn every_run_moves_focus_off_a_hidden_window_after_any_landing() {
        use std::cell::RefCell;

        use crate::runtime::action::{Action, PlatformTargets, Target};

        struct Calls(RefCell<Vec<String>>);
        impl WindowAccess for Calls {
            type Handle = u32;

            fn windows(&self, _: &AppId) -> Result<Vec<layout::Window<Self::Handle>>, String> {
                Ok(Vec::new())
            }

            fn place(&self, _: &Self::Handle, _: &AppId, _: layout::Rect) -> Result<(), String> {
                Ok(())
            }

            fn focus(&self, window: &Self::Handle, _: &AppId) -> Result<(), String> {
                self.0.borrow_mut().push(format!("focus {window}"));
                Ok(())
            }

            fn select_desk(&self, desk: &str) -> Result<(), String> {
                self.0.borrow_mut().push(format!("land {desk}"));
                Ok(())
            }

            fn focus_visible(&self) {
                self.0.borrow_mut().push("visible".into());
            }
        }

        let mut bench = profile("a", "Bench A");
        bench.items.push(Action {
            id: "docs".into(),
            label: "Docs".into(),
            targets: PlatformTargets {
                linux: Target::Url {
                    url: "https://example.com".into(),
                },
                ..PlatformTargets::default()
            },
        });
        let plan = LayoutPlan::Selected {
            desktop: Calls(RefCell::new(Vec::new())),
            displays: Vec::new(),
            placements: &[],
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Default::default(),
        };
        let LayoutPlan::Selected { desktop, .. } = &plan else {
            unreachable!()
        };
        let calls = || desktop.0.take();

        // A run without a Landing Workspace.
        let activations = Activations::default();
        let (run, generation) = activations.start_activate_run(&bench).unwrap();
        focus_switch_target(&activations, &plan, run.id, generation, false, None, None);
        keep_focus_visible(&activations, &plan, run.id, generation);
        assert_eq!(calls(), ["visible"]);

        // A run with one lands first.
        let activations = Activations::default();
        let (run, generation) = activations.start_switch_run(&bench).unwrap();
        let target = (AppId::DesktopId { id: "ed".into() }, 7);
        focus_switch_target(
            &activations,
            &plan,
            run.id,
            generation,
            false,
            Some(&target),
            Some("dev"),
        );
        keep_focus_visible(&activations, &plan, run.id, generation);
        assert_eq!(calls(), ["land dev", "visible"]);

        // Reapply never lands, but still moves focus off a hidden window, even when the
        // run was cancelled after it hid the focused one.
        let activations = Activations::default();
        let (run, generation) = activations.start_restore_run(&bench, &bench.items).unwrap();
        keep_focus_visible(&activations, &plan, run.id, generation);
        assert_eq!(calls(), ["visible"]);
        activations.cancel(run.id);
        keep_focus_visible(&activations, &plan, run.id, generation);
        assert_eq!(calls(), ["visible"]);

        // A run another one replaced leaves focus to the newer run.
        let activations = Activations::default();
        let (old, old_generation) = activations.start_switch_run(&bench).unwrap();
        let (new, new_generation) = activations.start_switch_run(&bench).unwrap();
        keep_focus_visible(&activations, &plan, old.id, old_generation);
        assert!(calls().is_empty());
        keep_focus_visible(&activations, &plan, new.id, new_generation);
        assert_eq!(calls(), ["visible"]);
    }

    #[test]
    fn resolve_bench_action_handles_missing_removed_and_present_session_benches() {
        use crate::runtime::action::{Action, PlatformTargets, Target};

        let mut bench_a = profile("a", "Alpha");
        bench_a.items.push(Action {
            id: "docs".into(),
            label: "Docs".into(),
            targets: PlatformTargets {
                linux: Target::Url {
                    url: "https://example.com".into(),
                },
                ..PlatformTargets::default()
            },
        });
        let mut bench_b = profile("b", "Beta");
        bench_b.items = bench_a.items.clone();

        let activations = Activations::default();
        assert_eq!(
            resolve_bench_action(
                &activations,
                snapshot(vec![bench_a.clone()], &[]),
                BenchAction::Back
            )
            .unwrap_err(),
            "No previous Bench in this session."
        );
        assert_eq!(
            resolve_bench_action(
                &activations,
                snapshot(vec![bench_a.clone()], &[]),
                BenchAction::Reapply
            )
            .unwrap_err(),
            "No current Bench in this session. Switch to or launch a Bench first."
        );

        activations.start_switch_run(&bench_a).unwrap();
        activations.start_switch_run(&bench_b).unwrap();

        assert_eq!(
            resolve_bench_action(
                &activations,
                snapshot(vec![bench_a.clone(), bench_b.clone()], &[]),
                BenchAction::Back
            )
            .unwrap()
            .id,
            "a"
        );
        assert_eq!(
            resolve_bench_action(
                &activations,
                snapshot(vec![bench_a.clone(), bench_b.clone()], &[]),
                BenchAction::Reapply
            )
            .unwrap()
            .id,
            "b"
        );

        assert_eq!(
            resolve_bench_action(
                &activations,
                snapshot(vec![bench_b], &[]),
                BenchAction::Back
            )
            .unwrap_err(),
            REMOVED_PREVIOUS
        );
        assert_eq!(
            resolve_bench_action(
                &activations,
                snapshot(vec![bench_a], &[]),
                BenchAction::Reapply
            )
            .unwrap_err(),
            REMOVED_CURRENT
        );
    }
}
