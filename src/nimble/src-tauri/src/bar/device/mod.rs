#[cfg(target_os = "macos")]
mod audio;
mod awake;
#[cfg(target_os = "macos")]
mod clock;
#[cfg(not(target_os = "macos"))]
mod desktop;
mod history;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(all(test, not(target_os = "macos")))]
mod live_test;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod power;
mod reading;
mod reading_types;
#[cfg(target_os = "windows")]
mod windows;

use tauri::{Emitter, Manager};

#[cfg(target_os = "windows")]
use self::windows as native;
#[cfg(not(target_os = "macos"))]
use desktop as platform;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as platform;

pub(super) use reading_types::Snapshot;
use reading_types::{BatteryHealth, OutputChoice};

#[cfg(target_os = "macos")]
pub(super) use audio::recording_apps;
#[cfg(target_os = "linux")]
pub(super) use linux::{dbus, recordings};

#[cfg(not(target_os = "macos"))]
pub(super) use desktop::{prepare, send_current, set_visible};
#[cfg(target_os = "macos")]
pub(super) use macos::{prepare, send_current, set_visible};
#[cfg(test)]
pub(super) use reading::deliver_current;
pub(super) use reading::{Changes, Interests};

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub(crate) fn toggle_display_awake(app: &tauri::AppHandle) -> Result<(), String> {
    let awake = platform::toggle_display_awake(app).map_err(|error| error.to_string())?;
    remember_display_awake(app, awake);
    Ok(())
}

fn remember_display_awake(app: &tauri::AppHandle, on: bool) {
    let saved = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())
        .and_then(|folder| awake::remember(&folder, on));
    if let Err(error) = saved {
        eprintln!("Could not remember whether to keep the display awake: {error}");
    }
}

/// Keeps the display awake again when it was on as Nimble last stopped. The
/// desktop's service can be slow to answer, so startup does not wait for it.
pub(super) fn restore_display_awake(app: &tauri::AppHandle) {
    if !app
        .path()
        .app_data_dir()
        .is_ok_and(|folder| awake::remembered(&folder))
    {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = platform::restore_display_awake(&app) {
            eprintln!("{error}");
        }
    });
}

#[cfg(target_os = "macos")]
pub(crate) fn set_awake_stop_chord(app: &tauri::AppHandle, chord: Option<String>) {
    macos::set_awake_stop_chord(app, chord);
}

pub(crate) fn shutdown(app: &tauri::AppHandle) {
    platform::shutdown(app);
}

#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub(crate) fn set_display_awake(window: tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    if enabled {
        return Err("The Workspace bar can only turn display awake off.".into());
    }
    platform::with_bar(&window, |app| {
        let awake = platform::stop_display_awake(app).map_err(|error| error.to_string())?;
        remember_display_awake(app, awake);
        Ok(())
    })
}

#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub(crate) fn device_reading(window: tauri::WebviewWindow) -> Result<Snapshot, String> {
    platform::with_bar(&window, |app| Ok(platform::current(app)))
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_reading(app: &tauri::AppHandle) -> Snapshot {
    platform::current(app)
}

#[tauri::command]
pub(crate) async fn set_volume(
    window: tauri::WebviewWindow,
    output_id: u32,
    percent: u8,
) -> Result<Snapshot, String> {
    platform::change_audio(&window, output_id, move |reader| {
        reading::set_volume(reader, percent)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_muted(
    window: tauri::WebviewWindow,
    output_id: u32,
    muted: bool,
) -> Result<Snapshot, String> {
    platform::change_audio(&window, output_id, move |reader| {
        use reading::Reader as _;
        reader.set_muted(muted)
    })
    .await
}

fn announce_outputs(app: &tauri::AppHandle) {
    for label in super::registry::detail_targets(app, super::panels::PanelId::Volume) {
        let _ = app.emit_to(&label, &format!("bar://audio-outputs/{label}"), ());
    }
}

#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub(crate) fn audio_outputs(window: tauri::WebviewWindow) -> Result<Vec<OutputChoice>, String> {
    #[cfg(target_os = "macos")]
    let outputs = audio::outputs;
    #[cfg(not(target_os = "macos"))]
    let outputs = native::outputs;
    platform::with_bar(&window, |_| Ok(outputs()))
}

#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub(crate) fn set_audio_output(window: tauri::WebviewWindow, output_id: u32) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let choose = audio::set_default_output;
    #[cfg(not(target_os = "macos"))]
    let choose = native::choose_output;
    platform::with_bar(&window, |_| {
        choose(output_id).map_err(|error| error.to_string())
    })
}

#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub(crate) fn battery_history(
    window: tauri::WebviewWindow,
) -> Result<Vec<history::BatterySample>, String> {
    platform::with_bar(&window, |app| Ok(platform::battery_history(app)))
}

#[cfg_attr(target_os = "macos", tauri::command)]
#[cfg_attr(not(target_os = "macos"), tauri::command(async))]
pub(crate) fn battery_health(
    window: tauri::WebviewWindow,
) -> Result<Option<BatteryHealth>, String> {
    #[cfg(target_os = "macos")]
    let health = power::battery_health;
    #[cfg(not(target_os = "macos"))]
    let health = native::battery_health;
    platform::with_bar(&window, |_| Ok(health()))
}
