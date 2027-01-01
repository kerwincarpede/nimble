use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Runtime, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

mod last_run;
#[cfg(target_os = "linux")]
mod login_entry;
mod login_preference;
mod startup_apps;
mod tray_menu;
#[cfg(any(test, windows))]
mod tray_register;
#[cfg(any(test, target_os = "linux"))]
mod tray_wait;
mod updated;

#[cfg(windows)]
pub(crate) use startup_apps::remove as remove_login_entry;
pub use tray_menu::TrayCommand;
#[cfg(all(windows, feature = "desktop-tests"))]
pub(crate) use tray_register::{probe_lose, probe_registered};

#[cfg(target_os = "macos")]
mod app_menu;
#[cfg(target_os = "macos")]
pub use app_menu::{follow_main_window, launch_in_background, stay_in_background};

#[cfg(target_os = "macos")]
mod login_item;

#[cfg(target_os = "macos")]
static LOGIN_ITEM_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn autostart_plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec![LOGIN_ARG]),
    )
}

const LOGIN_ARG: &str = "--nimble-login-item";

pub const MAIN: &str = "main";

#[derive(Default)]
pub struct BackgroundState {
    tray: AtomicBool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundStatus {
    pub tray: bool,
    pub login_item_blocked: bool,
}

pub const MENU_BAR_ICON: &[u8] = include_bytes!("../icons/tray-icon.png");

fn with_tray_icon<R: Runtime>(app: &AppHandle<R>, tray: TrayIconBuilder<R>) -> TrayIconBuilder<R> {
    if cfg!(target_os = "macos")
        && let Ok(icon) = tauri::image::Image::from_bytes(MENU_BAR_ICON)
    {
        return tray.icon_templated(icon);
    }
    match app.default_window_icon() {
        Some(icon) => tray.icon(icon.clone()),
        None => tray,
    }
}

pub fn tray_command(id: &str) -> Option<TrayCommand> {
    TrayCommand::from_id(id)
}

pub fn reopen<R: Runtime>(app: &AppHandle<R>) {
    crate::main_window::show(app);
}

pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    crate::leader::dismiss(app);
    app.exit(0);
}

pub fn hides_on_close(label: &str) -> bool {
    label == MAIN || label == crate::leader::OVERLAY
}

pub fn on_window_event<R: Runtime>(window: &tauri::Window<R>, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if hides_on_close(window.label()) => {
            api.prevent_close();
            if window.label() == crate::leader::OVERLAY
                && matches!(
                    crate::leader::input::session(),
                    crate::leader::input::Session::Windows | crate::leader::input::Session::X11
                )
            {
                crate::leader::dismiss(window.app_handle());
            } else if let Some(main) = window
                .app_handle()
                .get_webview_window(MAIN)
                .filter(|_| window.label() == MAIN)
            {
                let _ = crate::main_window::put_away(&main);
            } else {
                let _ = window.hide();
            }
        }
        WindowEvent::Focused(false) if dismisses_on_blur(window.label()) => {
            crate::leader::on_blur(window.app_handle());
        }
        WindowEvent::Moved(_) | WindowEvent::Resized(_) if window.label() == MAIN => {
            crate::main_window::settle(window.app_handle());
        }
        _ => {}
    }
}

pub fn dismisses_on_blur(label: &str) -> bool {
    label == crate::leader::OVERLAY
}

static LAST_RUN: OnceLock<(PathBuf, String)> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launch {
    pub login: bool,
    pub quiet: bool,
}

impl Launch {
    fn new(login_start: bool, updated: Option<bool>) -> Self {
        Self {
            login: login_start && updated != Some(true),
            quiet: login_start && updated.is_none(),
        }
    }
}

pub fn launch<R: Runtime>(app: &AppHandle<R>, login_start: bool) -> Launch {
    if cfg!(target_os = "macos") {
        return Launch::new(login_start, None);
    }
    let Some(runtime) = app.try_state::<crate::runtime::RuntimeState>() else {
        return Launch::new(login_start, None);
    };
    let file = runtime.data_folder().join(last_run::FILE);
    let version = crate::app_version(app.package_info());
    let updated = last_run::after_update(&file, &version, updated::restarted_after_update)
        .unwrap_or_else(|error| {
            eprintln!("Nimble could not save which version it is: {error}");
            None
        });
    let _ = LAST_RUN.set((file, version));
    Launch::new(login_start, updated)
}

pub(crate) fn note_restart(managing: bool) {
    if let Some((file, version)) = LAST_RUN.get()
        && let Err(error) = last_run::note_update(file, version, managing)
    {
        eprintln!("Nimble could not save that it is restarting: {error}");
    }
}

pub(crate) fn forget_restart() {
    if let Some((file, version)) = LAST_RUN.get()
        && let Err(error) = last_run::forget_update(file, version)
    {
        eprintln!("Nimble could not save that it did not restart: {error}");
    }
}

pub(crate) fn is_login_start(args: &[String], app_name: &str) -> bool {
    login_start(args, || launchd_job(app_name))
}

fn login_start(args: &[String], launchd_job: impl FnOnce() -> Option<bool>) -> bool {
    has_login_item_marker(args) && launchd_job().unwrap_or(true)
}

#[cfg(target_os = "macos")]
fn launchd_job(app_name: &str) -> Option<bool> {
    Some(login_item::is_job_process(app_name))
}

#[cfg(not(target_os = "macos"))]
fn launchd_job(_: &str) -> Option<bool> {
    None
}

pub(crate) fn start_hidden_at_login(
    windows: &mut [tauri::utils::config::WindowConfig],
    login_start: bool,
) {
    if !login_start {
        return;
    }
    for window in windows.iter_mut().filter(|window| window.label == MAIN) {
        window.visible = false;
    }
}

pub fn on_first_launch<R: Runtime>(
    app: &AppHandle<R>,
    args: &[String],
    login_start: bool,
    launch: Launch,
) {
    #[cfg(windows)]
    tray_register::start(app, launch.quiet && !opens_leader(args));
    if opens_leader(args) {
        if let Some(window) = app.get_webview_window(MAIN) {
            let _ = window.hide();
        }
        #[cfg(target_os = "macos")]
        follow_main_window(app, false);
        crate::leader::activate(app);
    } else if login_start {
        let tray = app.state::<BackgroundState>().tray.load(Ordering::Relaxed);
        if stays_hidden(launch, tray) {
            crate::main_window::went_away();
            #[cfg(target_os = "linux")]
            tray_wait::start(app);
        } else {
            crate::main_window::show(app);
        }
    }
}

fn stays_hidden(launch: Launch, tray: bool) -> bool {
    launch.quiet && tray
}

pub fn opens_leader(args: &[String]) -> bool {
    args.iter().any(|a| a == crate::leader::ACTIVATE_ARG)
}

pub fn on_second_launch<R: Runtime>(app: &AppHandle<R>, args: &[String]) {
    if opens_leader(args) {
        crate::leader::activate(app);
    } else if second_launch_opens_window(args) {
        reopen(app);
    }
}

fn second_launch_opens_window(args: &[String]) -> bool {
    !has_login_item_marker(args)
}

pub fn start(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        crate::main_window::watch_app_hiding(app);
        crate::main_window::watch_full_screen();
    }
    #[cfg(not(target_os = "macos"))]
    {
        apply_start_at_login(app);
        if let Err(error) = mark_login_entry(app) {
            eprintln!("Nimble could not update its login entry: {error}");
        }
        #[cfg(target_os = "linux")]
        if !tauri::is_dev()
            && let Err(error) = login_entry::follow_the_app(app)
        {
            eprintln!("Nimble could not update its login entry: {error}");
        }
    }
    let created = (|| -> tauri::Result<()> {
        let menu = tray_menu::build(app, &tray_menu::Model::unavailable())?;
        let mut tray = TrayIconBuilder::with_id(tray_menu::TRAY_ID)
            .tooltip("Nimble")
            .menu(&menu)
            .on_menu_event(|app, event| {
                if let Some(command) = tray_command(event.id.as_ref()) {
                    run_tray_command(app, command);
                }
            });
        tray = with_tray_icon(app, tray);
        tray.build(app)?;
        Ok(())
    })()
    .is_ok();
    if created {
        tray_menu::follow(app);
    }
    app.state::<BackgroundState>()
        .tray
        .store(created, Ordering::Relaxed);
}

fn run_tray_command(app: &AppHandle, command: TrayCommand) {
    match command {
        TrayCommand::Open => reopen(app),
        TrayCommand::Quit => quit(app),
        command => {
            let app = app.clone();
            // Commands wait for the manager, which may need this thread.
            std::thread::spawn(move || {
                use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                let result = match command.cli() {
                    Some((name, target)) => crate::manager::run_from_menu(name, target),
                    None => crate::manager::recover(),
                };
                tray_menu::update_after_command(&app);
                if let Err(error) = result {
                    app.dialog()
                        .message(error)
                        .title(command.title())
                        .kind(MessageDialogKind::Error)
                        .show(|_| {});
                }
            });
        }
    }
}

pub async fn status<R: Runtime>(app: &AppHandle<R>) -> BackgroundStatus {
    let created = app.state::<BackgroundState>().tray.load(Ordering::Relaxed);
    BackgroundStatus {
        tray: tray_shown(created, tray_host().await),
        login_item_blocked: login_item_blocked(app).await,
    }
}

#[cfg(target_os = "macos")]
fn login_item_path<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, String> {
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let label = &app.package_info().name;
    Ok(home
        .join("Library/LaunchAgents")
        .join(format!("{label}.plist")))
}

#[cfg(target_os = "macos")]
async fn login_item_blocked<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Ok(path) = login_item_path(app) else {
        return false;
    };
    tauri::async_runtime::spawn_blocking(move || login_item::is_blocked(&path))
        .await
        .unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
async fn login_item_blocked<R: Runtime>(_: &AppHandle<R>) -> bool {
    false
}

#[cfg(target_os = "macos")]
pub fn open_login_items() -> Result<(), String> {
    login_item::open_settings()
}

#[cfg(not(target_os = "macos"))]
pub fn open_login_items() -> Result<(), String> {
    Err("Only macOS has Login Items.".into())
}

pub fn tray_shown(created: bool, host: Option<bool>) -> bool {
    created && host.unwrap_or(true)
}

#[cfg(target_os = "linux")]
async fn tray_host() -> Option<bool> {
    let xembed = tauri::async_runtime::spawn_blocking(xembed_tray)
        .await
        .unwrap_or(false);
    Some(xembed || status_notifier_watcher().await)
}

#[cfg(not(target_os = "linux"))]
async fn tray_host() -> Option<bool> {
    None
}

#[cfg(target_os = "linux")]
async fn status_notifier_watcher() -> bool {
    use ashpd::zbus;
    let Ok(connection) = zbus::Connection::session().await else {
        return false;
    };
    let Ok(bus) = zbus::fdo::DBusProxy::new(&connection).await else {
        return false;
    };
    let Ok(name) = zbus::names::BusName::try_from("org.kde.StatusNotifierWatcher") else {
        return false;
    };
    bus.name_has_owner(name).await.unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn xembed_tray() -> bool {
    use x11rb::protocol::xproto::ConnectionExt;
    if std::env::var_os("DISPLAY").is_none() {
        return false;
    }
    let Ok((connection, screen)) = x11rb::connect(None) else {
        return false;
    };
    let name = format!("_NET_SYSTEM_TRAY_S{screen}");
    let atom = connection
        .intern_atom(true, name.as_bytes())
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| reply.atom)
        .filter(|atom| *atom != x11rb::NONE);
    let Some(atom) = atom else { return false };
    connection
        .get_selection_owner(atom)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .is_some_and(|reply| reply.owner != x11rb::NONE)
}

pub fn start_at_login<R: Runtime>(app: &AppHandle<R>) -> Result<bool, String> {
    let registered = app.autolaunch().is_enabled().map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    let registered = registered && !login_entry::turned_off(app);
    Ok(registered)
}

fn change_login_entry<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let changed = if on {
        manager.enable()
    } else {
        manager.disable()
    };
    changed.map_err(|error| error.to_string())?;
    #[cfg(target_os = "linux")]
    login_entry::start_this_app(app)?;
    Ok(())
}

pub fn set_start_at_login<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    let _item_lock = LOGIN_ITEM_LOCK.lock().unwrap();

    let runtime = app.try_state::<crate::runtime::RuntimeState>();
    let saved = runtime
        .as_ref()
        .and_then(|runtime| runtime.setting(START_AT_LOGIN))
        .and_then(|value| value.as_bool());
    change_start_at_login(
        enabled,
        saved,
        |on| match &runtime {
            Some(runtime) => runtime
                .set_setting(START_AT_LOGIN, serde_json::Value::Bool(on))
                .map(|_| ()),
            None => Ok(()),
        },
        || start_at_login(app),
        |on| {
            change_login_entry(app, on)
                .map_err(|error| format!("Could not change Start at login: {error}"))
        },
    )
}

fn change_start_at_login(
    enabled: bool,
    saved: Option<bool>,
    save: impl Fn(bool) -> Result<(), String>,
    read_entry: impl Fn() -> Result<bool, String>,
    change_entry: impl FnOnce(bool) -> Result<(), String>,
) -> Result<bool, String> {
    let before = saved.or_else(|| read_entry().ok()).unwrap_or(!enabled);
    save(enabled)?;
    let changed = change_entry(enabled).and_then(|()| read_entry());
    let keep = *changed.as_ref().unwrap_or(&before);
    if keep != enabled
        && let Err(error) = save(keep)
    {
        eprintln!("Nimble could not put Start at login back: {error}");
    }
    changed
}

pub const START_AT_LOGIN: &str = "startAtLogin";

pub fn resume_window_management_at_login(data_folder: &std::path::Path) -> bool {
    crate::tiling::system_support().management && login_preference::read(data_folder)
}

pub fn set_resume_window_management_at_login(
    data_folder: &std::path::Path,
    enabled: bool,
) -> Result<bool, String> {
    if !crate::tiling::system_support().management {
        return Err("Window management isn’t available on this system.".into());
    }
    login_preference::save(data_folder, enabled)
}

pub fn apply_start_at_login<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    let _item_lock = LOGIN_ITEM_LOCK.lock().unwrap();

    if let Err(error) = sync_start_at_login(app) {
        eprintln!("Nimble could not change Start at login: {error}");
    }
}

fn changes_login_entry(
    wanted: bool,
    enabled: Option<bool>,
    turned_off: impl FnOnce() -> bool,
) -> bool {
    enabled != Some(wanted) && !(wanted && turned_off())
}

fn sync_start_at_login<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let Some(wanted) = app
        .try_state::<crate::runtime::RuntimeState>()
        .and_then(|runtime| runtime.setting(START_AT_LOGIN))
        .and_then(|value| value.as_bool())
    else {
        return Ok(());
    };
    let enabled = start_at_login(app).ok();
    #[cfg(target_os = "linux")]
    let turned_off = || login_entry::turned_off(app);
    #[cfg(not(target_os = "linux"))]
    let turned_off = || startup_apps::turned_off(&app.package_info().name);
    if !changes_login_entry(wanted, enabled, turned_off) {
        return Ok(());
    }
    change_login_entry(app, wanted)
}

#[cfg(not(target_os = "macos"))]
fn mark_login_entry<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let Some(runtime) = app.try_state::<crate::runtime::RuntimeState>() else {
        return Ok(());
    };
    mark_login_entry_once(
        runtime.data_folder(),
        || start_at_login(app),
        || change_login_entry(app, true),
    )
}

#[cfg(any(test, not(target_os = "macos")))]
fn mark_login_entry_once(
    data_folder: &std::path::Path,
    enabled: impl FnOnce() -> Result<bool, String>,
    rewrite: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let marked = data_folder.join("login-entry-marked");
    if marked.exists() {
        return Ok(());
    }
    if enabled()? {
        rewrite()?;
    }
    crate::runtime::config::write_atomic(&marked, b"1").map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
pub(crate) fn prepare_login_item<R: Runtime>(app: &AppHandle<R>) -> Result<bool, String> {
    let _item_lock = LOGIN_ITEM_LOCK.lock().unwrap();
    sync_start_at_login(app)?;
    let enabled = start_at_login(app)?;
    if enabled {
        let label = &app.package_info().name;
        let path = login_item_path(app)?;
        let running = std::env::current_exe()
            .and_then(|path| path.canonicalize())
            .ok();
        login_item::update_existing(&path, label, running.as_deref())?;
    }
    Ok(enabled)
}

fn has_login_item_marker(args: &[String]) -> bool {
    args.iter().skip(1).any(|arg| arg == LOGIN_ARG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_bar_icon_decodes() {
        let icon = tauri::image::Image::from_bytes(MENU_BAR_ICON).expect("a PNG");
        assert_eq!((icon.width(), icon.height()), (44, 44));
    }

    #[test]
    fn tray_items_map_to_commands() {
        assert_eq!(tray_command("open"), Some(TrayCommand::Open));
        assert_eq!(tray_command("bring-all-back"), Some(TrayCommand::Recover));
        assert_eq!(tray_command("pause"), Some(TrayCommand::Pause));
        assert_eq!(
            tray_command("workspace:Writing"),
            Some(TrayCommand::Workspace("Writing".into()))
        );
        assert_eq!(tray_command("quit"), Some(TrayCommand::Quit));
        assert_eq!(tray_command("other"), None);
    }

    #[test]
    fn the_tray_is_shown_only_where_a_host_shows_it() {
        assert!(tray_shown(true, None));
        assert!(tray_shown(true, Some(true)));
        assert!(!tray_shown(true, Some(false)));
        assert!(!tray_shown(false, None));
    }

    #[test]
    fn only_the_leader_argument_opens_the_menu() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(opens_leader(&args(&["nimble", "--leader"])));
        assert!(!opens_leader(&args(&["nimble"])));
        assert!(!opens_leader(&args(&["nimble", "--leaders"])));
    }

    #[test]
    fn start_at_login_stays_as_it_was_when_the_setting_or_the_login_entry_cannot_change() {
        use std::cell::Cell;
        for wanted in [true, false] {
            let entry = Cell::new(!wanted);
            let saved = Cell::new(!wanted);
            let save = |on| {
                saved.set(on);
                Ok(())
            };
            let change = |on| {
                entry.set(on);
                Ok(())
            };
            let read = || Ok(entry.get());
            let broken = |_| Err("Fix settings.toml first.".to_owned());

            let refused = change_start_at_login(wanted, Some(!wanted), broken, read, change);
            assert_eq!(refused, Err("Fix settings.toml first.".into()));
            assert_eq!(entry.get(), !wanted, "the login entry is left alone");

            assert!(change_start_at_login(wanted, None, save, read, broken).is_err());
            assert_eq!((entry.get(), saved.get()), (!wanted, !wanted));

            assert_eq!(
                change_start_at_login(wanted, Some(!wanted), save, read, change),
                Ok(wanted)
            );
            assert_eq!((entry.get(), saved.get()), (wanted, wanted));
        }
    }

    #[test]
    fn an_enabled_login_entry_is_rewritten_once_and_retried_after_a_failure() {
        let folder = tempfile::tempdir().unwrap();
        let rewrites = std::cell::Cell::new(0);
        let launch = |enabled, result: Result<(), String>| {
            mark_login_entry_once(
                folder.path(),
                || enabled,
                || {
                    rewrites.set(rewrites.get() + 1);
                    result
                },
            )
        };
        assert!(launch(Err("unreadable".into()), Ok(())).is_err());
        assert_eq!(rewrites.get(), 0);
        assert!(launch(Ok(true), Err("locked".into())).is_err());
        assert_eq!(rewrites.get(), 1);
        launch(Ok(true), Ok(())).unwrap();
        assert_eq!(rewrites.get(), 2);
        launch(Ok(true), Ok(())).unwrap();
        assert_eq!(rewrites.get(), 2);
    }

    #[test]
    fn a_disabled_login_entry_is_never_turned_on() {
        let folder = tempfile::tempdir().unwrap();
        for _ in 0..2 {
            mark_login_entry_once(
                folder.path(),
                || Ok(false),
                || panic!("a disabled entry was rewritten"),
            )
            .unwrap();
        }
    }

    #[test]
    fn saved_settings_do_not_undo_turning_nimble_off_in_task_manager() {
        assert!(!changes_login_entry(true, Some(false), || true));
        assert!(changes_login_entry(true, Some(false), || false));
        assert!(changes_login_entry(true, None, || false));
        assert!(changes_login_entry(false, Some(true), || true));
        assert!(!changes_login_entry(true, Some(true), || false));
        assert!(!changes_login_entry(false, Some(false), || true));
    }

    #[test]
    fn only_the_overlay_closes_on_blur() {
        assert!(dismisses_on_blur("overlay"));
        assert!(!dismisses_on_blur("main"));
    }

    #[test]
    fn closing_hides_nimble_s_windows() {
        assert!(hides_on_close("main"));
        assert!(hides_on_close("overlay"));
        assert!(!hides_on_close("settings"));
    }

    #[test]
    fn the_login_marker_is_for_manager_startup_and_is_not_a_second_launch_action() {
        let marked = ["nimble".into(), LOGIN_ARG.into()];
        assert!(has_login_item_marker(&marked));
        assert!(!opens_leader(&marked));
        assert!(!has_login_item_marker(&["nimble".into()]));
        assert!(!has_login_item_marker(&[LOGIN_ARG.into()]));
    }

    #[test]
    fn a_login_start_needs_the_marker_and_on_macos_the_login_items_own_process() {
        let started = |args: &[&str], launchd_job| {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            login_start(&args, || launchd_job)
        };
        let marked = ["nimble", LOGIN_ARG];
        assert!(started(&marked, None));
        assert!(started(&marked, Some(true)));
        assert!(!started(&marked, Some(false)));
        for launchd_job in [None, Some(true), Some(false)] {
            assert!(!started(&["nimble"], launchd_job));
            assert!(!started(&["nimble", "--leader"], launchd_job));
        }
    }

    #[test]
    fn launchd_is_asked_only_about_a_start_with_the_login_marker() {
        assert!(!login_start(&["nimble".into()], || panic!("asked launchd")));
    }

    #[test]
    fn a_second_login_start_leaves_the_window_alone() {
        assert!(!second_launch_opens_window(&[
            "nimble".into(),
            LOGIN_ARG.into()
        ]));
        assert!(second_launch_opens_window(&["nimble".into()]));
    }

    #[test]
    fn only_a_login_start_hides_the_main_window() {
        use tauri::utils::config::WindowConfig;

        let shown = |login_start| {
            let mut windows = [MAIN, "other"].map(|label| WindowConfig {
                label: label.into(),
                ..WindowConfig::default()
            });
            start_hidden_at_login(&mut windows, login_start);
            windows.map(|window| window.visible)
        };
        assert_eq!(shown(true), [false, true]);
        assert_eq!(shown(false), [true, true]);
    }

    #[test]
    fn a_hidden_start_shows_its_window_after_an_update_or_without_a_tray_icon() {
        let quiet = Launch::new(true, None);
        assert!(stays_hidden(quiet, true));
        assert!(!stays_hidden(quiet, false));
        for managing in [true, false] {
            assert!(!stays_hidden(Launch::new(true, Some(managing)), true));
        }
    }

    #[test]
    fn an_update_after_a_login_launch_is_not_another_login() {
        let launch = |login, quiet| Launch { login, quiet };
        assert_eq!(Launch::new(true, None), launch(true, true));
        assert_eq!(Launch::new(true, Some(true)), launch(false, false));
        assert_eq!(Launch::new(true, Some(false)), launch(true, false));
        for updated in [None, Some(true), Some(false)] {
            assert_eq!(Launch::new(false, updated), launch(false, false));
        }
    }
}
