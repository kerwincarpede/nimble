use serde::Serialize;
use tauri::Manager;

#[macro_use]
mod messages;

mod app_icon;
pub mod appearance;
pub mod background;
mod backoff;
mod bar;
pub mod dropzone;
#[cfg(target_os = "windows")]
mod foreground;
pub mod gnome;
pub mod highlight;
#[cfg(target_os = "linux")]
pub mod keyd;
mod layer_shell;
pub mod leader;
#[cfg(target_os = "macos")]
mod macos_ax;
#[cfg(target_os = "macos")]
mod macos_windows;
pub mod main_window;
pub mod manager;
mod motion;
mod region;
pub mod runtime;
pub mod snippets;
mod startup;
mod statistics;
#[cfg(any(test, feature = "simulated-keys"))]
pub mod test_build;
pub mod tiling;
mod update;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) mod wayland;
#[cfg(target_os = "linux")]
mod wayland_keys;
#[cfg(target_os = "windows")]
mod win32_handle;
#[cfg(target_os = "windows")]
mod win32_window;
pub mod workspace;
#[cfg(target_os = "linux")]
mod x11_client;
#[cfg(target_os = "linux")]
mod x11_displays;
#[cfg(target_os = "linux")]
mod x11_keys;
#[cfg(target_os = "linux")]
pub mod x11_shortcuts;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        name: "Nimble".into(),
        version: app_version(app.package_info()),
    }
}

pub fn app_version(package: &tauri::PackageInfo) -> String {
    package.version.to_string()
}

pub(crate) fn context() -> tauri::Context<tauri::Wry> {
    #[cfg_attr(not(feature = "simulated-keys"), allow(unused_mut))]
    let mut context = tauri::generate_context!();
    #[cfg(feature = "simulated-keys")]
    test_build::separate(&mut context);
    context
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let mut context = context();
    let login_start = background::is_login_start(&args, &context.package_info().name);
    background::start_hidden_at_login(&mut context.config_mut().app.windows, login_start);
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(!login_start);
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app = builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            background::on_second_launch(app, &args);
        }))
        .plugin(startup::state_before_windows(startup::open_runtime))
        .plugin(region::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(background::autostart_plugin())
        .plugin(leader::shortcut::plugin())
        .manage(update::PendingUpdate::default())
        .manage(leader::LeaderState::default())
        .manage(background::BackgroundState::default())
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            background::stay_in_background(app);
            appearance::start(app.handle());
            #[cfg(target_os = "macos")]
            motion::start(app.handle());
            runtime::start_watch(app.handle());
            let launch = background::launch(app.handle(), login_start);
            bar::start(app.handle());
            manager::start(app.handle().clone(), launch.login);
            background::start(app.handle());
            leader::start(app.handle());
            highlight::start(app.handle());
            background::on_first_launch(app.handle(), &args, login_start, launch);
            statistics::start(app.handle());
            update::start(app.handle());
            #[cfg(target_os = "linux")]
            wayland::start(app.handle());
            #[cfg(feature = "desktop-tests")]
            test_build::start_probe(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            main_window::on_window_event(window, event);
            background::on_window_event(window, event);
            bar::on_window_event(window, event);
            tiling::zone_overlay::on_window_event(window, event);
            if let tauri::WindowEvent::ThemeChanged(theme) = event
                && window.label() == background::MAIN
            {
                highlight::on_theme_changed(window.app_handle(), *theme == tauri::Theme::Dark);
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            bar::settings::bar_settings,
            bar::bar_state,
            bar::bar_bench_expand,
            bar::bar_notice_expand,
            bar::bar_pointer_position,
            bar::glass::bar_glass_update,
            bar::tooltip::bar_tooltips,
            bar::system::system_reading,
            bar::system::open_activity_monitor,
            bar::ai_usage::ai_usage,
            bar::ai_usage::ai_usage_refresh,
            bar::ai_usage::accounts::ai_usage_sign_in,
            bar::ai_usage::accounts::ai_usage_sign_in_cancel,
            bar::ai_usage::accounts::ai_usage_profile,
            bar::ai_usage::accounts::ai_usage_reconnected,
            bar::device::device_reading,
            bar::device::set_display_awake,
            bar::device::set_volume,
            bar::device::set_muted,
            bar::device::audio_outputs,
            bar::device::set_audio_output,
            bar::device::battery_health,
            bar::device::battery_history,
            bar::bluetooth::bluetooth_reading,
            bar::bluetooth::open_bluetooth_settings,
            bar::bluetooth::set_bluetooth_connected,
            bar::bluetooth::set_bluetooth_on,
            bar::network::network_reading,
            bar::network::open_network_settings,
            bar::network::show_network_name,
            bar::network::set_wifi_on,
            bar::teams::open_teams,
            bar::github::github_reading,
            bar::github::github_refresh,
            bar::github::github_check_repository,
            bar::github::open_github,
            bar::github::github_account,
            bar::teams::teams_reading,
            bar::panels::bar_panel_open,
            bar::panels::bar_panel_close,
            bar::panels::bar_panel_fit,
            bar::panels::bar_panel_place,
            bar::panels::bar_island_draw,
            bar::panels::bar_panel_closed,
            bar::panels::bar_panel_pin,
            bar::panels::bar_parts_place,
            bar::panels::bar_notice_place,
            bar::bar_release,
            bar::bar_focus_pass,
            bar::bar_open_workspaces,
            bar::bar_open_benches,
            bar::bar_set_workspace_layout,
            bar::bar_switch_workspace,
            bar::bar_bring_window,
            bar::bar_open_page,
            appearance::text_scale,
            appearance::set_text_scale,
            appearance::step_text_scale,
            appearance::theme,
            motion::reduced_motion,
            appearance::set_theme,
            main_window::manage_nimble,
            main_window::set_manage_nimble,
            main_window::set_main_window_standalone,
            update::fake_update,
            update::check_update,
            update::install_update,
            update::update_channel,
            update::set_update_channel,
            statistics::statistics,
            statistics::statistics_preview,
            statistics::set_share_statistics,
            statistics::confirm_statistics,
            runtime::runtime_request,
            snippets::snippets_request,
            leader::leader_request,
            workspace::workspace_request,
            manager::editor::live_workspace_request,
            highlight::highlight_request,
            gnome::gnome_extension,
            gnome::gnome_extension_install,
            gnome::gnome_extension_remove,
            dropzone::dropzone_state,
            tiling::zone_overlay::zone_overlay_open,
            tiling::zone_overlay::zone_overlay_state,
            tiling::zone_overlay::zone_overlay_finish,
            tiling::zone_overlay::zone_overlay_cancel,
        ])
        .build(context)
        .expect("error while building Nimble");
    #[cfg(target_os = "macos")]
    if login_start {
        background::launch_in_background(&mut app);
    }
    app.run(|app, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            background::reopen(app);
        }
        match event {
            tauri::RunEvent::ExitRequested { code, api, .. } => {
                manager::recover_before_exit(app, code, &api);
            }
            tauri::RunEvent::Exit => {
                bar::device::shutdown(app);
                bar::shutdown();
                leader::hyper::restore(app);
                highlight::stop();
                wayland::stop();
                statistics::close(app);
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(version: &str) -> tauri::PackageInfo {
        tauri::PackageInfo {
            name: "Nimble".into(),
            version: version.parse().unwrap(),
            authors: "",
            description: "",
            crate_name: "nimble",
        }
    }

    #[test]
    fn the_version_is_the_one_a_release_stamps_not_the_crate_s() {
        assert_eq!(app_version(&package("0.7.3")), "0.7.3");
        assert_eq!(app_version(&package("1.0.0-rc.1")), "1.0.0-rc.1");
    }

    #[test]
    fn only_a_test_build_has_its_own_identifier() {
        let context = context();
        let test_build = context.config().identifier == "com.kerwincarpede.nimble.test"
            && context.package_info().name == "Nimble Test";
        let installed = context.config().identifier == "com.kerwincarpede.nimble";
        assert_eq!(
            (test_build, installed),
            (
                cfg!(feature = "simulated-keys"),
                !cfg!(feature = "simulated-keys")
            )
        );
    }

    #[test]
    fn app_info_serialises_as_the_page_expects() {
        let info = AppInfo {
            name: "Nimble".into(),
            version: app_version(&package("0.7.3")),
        };
        assert_eq!(
            serde_json::to_value(info).unwrap(),
            serde_json::json!({ "name": "Nimble", "version": "0.7.3" })
        );
    }
}
