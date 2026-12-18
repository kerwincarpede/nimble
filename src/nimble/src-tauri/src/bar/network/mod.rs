#[cfg(any(target_os = "macos", target_os = "linux"))]
mod address;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod speed;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
use self::windows as native;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as native;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use unsupported as native;

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{
    opt_in::{self, Cause, Changed, Source, Wanted, Watch},
    panels::PanelId,
    registry,
};
use speed::{Meter, Speed};

pub(super) const WIDGET: &str = "network";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Wifi,
    Wired,
    Other,
    Offline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum NameAccess {
    Ask,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    kind: Kind,
    name: Option<String>,
    strength: Option<u8>,
    address: Option<String>,
    name_access: Option<NameAccess>,
}

impl Connection {
    fn offline() -> Self {
        Self {
            kind: Kind::Offline,
            name: None,
            strength: None,
            address: None,
            name_access: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Reading {
    connection: Option<Connection>,
    wifi_on: Option<bool>,
    speed: Option<Speed>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NetworkReading {
    revision: u64,
    #[serde(flatten)]
    reading: Reading,
}

impl NetworkReading {
    fn for_bar(mut self, detail: bool) -> Self {
        if !detail {
            self.reading.speed = None;
        }
        self
    }
}

struct Network {
    native: native::Native,
    connection: Option<Connection>,
    wifi_on: Option<bool>,
    meter: Meter,
}

impl Source for Network {
    type Reading = Reading;

    const DETAIL_EVERY: Duration = Duration::from_secs(1);
    const IDLE_EVERY: Option<Duration> = native::IDLE_EVERY;

    fn read(&mut self, cause: Cause, detail: bool) -> Reading {
        if cause == Cause::Change || native::READS_ON_TICK {
            self.connection = self.native.connection();
            self.wifi_on = self.native.wifi_on();
        }
        let speed = if detail {
            let counters = self.native.counters();
            self.meter.measure(counters, Instant::now())
        } else {
            self.meter.reset();
            None
        };
        Reading {
            connection: self.connection.clone(),
            wifi_on: self.wifi_on,
            speed,
        }
    }
}

pub(super) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    app.manage(Watch::<Reading>::default());
}

pub(super) fn follow(app: &AppHandle, wanted: Wanted) {
    opt_in::follow(
        app,
        WIDGET,
        "watch the network",
        wanted,
        |_, changed: Changed| Network {
            native: native::Native::start(changed),
            connection: None,
            wifi_on: None,
            meter: Meter::default(),
        },
        publish,
    );
}

fn current(app: &AppHandle) -> NetworkReading {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return NetworkReading::default();
    };
    let (revision, reading) = watch.current();
    NetworkReading {
        revision,
        reading: reading.unwrap_or_default(),
    }
}

fn publish(app: &AppHandle, before: Option<&Reading>) {
    let reading = current(app);
    let summary = before.is_none_or(|before| !same_summary(before, &reading.reading));
    for (label, detail) in registry::widget_targets(app, WIDGET, PanelId::Network) {
        if detail || summary {
            let event = opt_in::reading_event(WIDGET, &label);
            let _ = app.emit_to(&label, &event, reading.clone().for_bar(detail));
        }
    }
}

fn same_summary(before: &Reading, now: &Reading) -> bool {
    before.connection == now.connection && before.wifi_on == now.wifi_on
}

fn check_wifi(wifi_on: Option<bool>) -> Result<(), String> {
    wifi_on
        .map(|_| ())
        .ok_or_else(|| "This computer has no Wi-Fi Nimble can turn on or off.".into())
}

fn powered(done: bool, on: bool) -> Result<(), String> {
    match (done, on) {
        (true, _) => Ok(()),
        (false, true) => Err("Could not turn Wi-Fi on. Try network settings.".into()),
        (false, false) => Err("Could not turn Wi-Fi off. Try network settings.".into()),
    }
}

#[tauri::command]
pub(crate) fn network_reading(window: WebviewWindow) -> Result<NetworkReading, String> {
    opt_in::require_bar(&window)?;
    let app = window.app_handle();
    let detail = registry::has_detail(app, window.label(), PanelId::Network);
    Ok(current(app).for_bar(detail))
}

#[tauri::command]
pub(crate) async fn open_network_settings(window: WebviewWindow) -> Result<(), String> {
    opt_in::require_panel(&window, PanelId::Network, "open network settings")?;
    let wifi = current(window.app_handle())
        .reading
        .connection
        .is_some_and(|connection| connection.kind == Kind::Wifi);
    tauri::async_runtime::spawn_blocking(move || native::open_settings(wifi))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn set_wifi_on(window: WebviewWindow, on: bool) -> Result<(), String> {
    opt_in::require_panel(&window, PanelId::Network, "turn Wi-Fi on or off")?;
    check_wifi(current(window.app_handle()).reading.wifi_on)?;
    let done = tauri::async_runtime::spawn_blocking(move || native::set_wifi_on(on))
        .await
        .map_err(|error| error.to_string())?;
    powered(done, on)
}

#[tauri::command]
pub(crate) async fn show_network_name(window: WebviewWindow) -> Result<(), String> {
    opt_in::require_panel(&window, PanelId::Network, "show the network name")?;
    #[cfg(target_os = "macos")]
    {
        let app = window.app_handle().clone();
        window
            .run_on_main_thread(move || macos::ask_for_location(&app))
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_gets_speeds_only_with_the_panel_open() {
        let reading = NetworkReading {
            revision: 4,
            reading: Reading {
                connection: Some(Connection {
                    kind: Kind::Wifi,
                    name: None,
                    strength: Some(3),
                    address: Some("192.168.1.20".into()),
                    name_access: Some(NameAccess::Ask),
                }),
                wifi_on: Some(true),
                speed: Some(Speed {
                    download: 2_000,
                    upload: 300,
                }),
            },
        };
        let connection = serde_json::json!({
            "kind": "wifi", "name": null, "strength": 3,
            "address": "192.168.1.20", "nameAccess": "ask"
        });
        assert_eq!(
            serde_json::to_value(reading.clone().for_bar(true)).unwrap(),
            serde_json::json!({
                "revision": 4, "connection": connection, "wifiOn": true,
                "speed": { "download": 2000, "upload": 300 }
            })
        );
        assert_eq!(
            serde_json::to_value(reading.for_bar(false)).unwrap()["speed"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn the_bar_hears_when_wifi_turns_on_or_off() {
        let on = Reading {
            connection: Some(Connection::offline()),
            wifi_on: Some(true),
            speed: None,
        };
        let off = Reading {
            wifi_on: Some(false),
            ..on.clone()
        };
        let faster = Reading {
            speed: Some(Speed {
                download: 1,
                upload: 1,
            }),
            ..on.clone()
        };
        assert!(!same_summary(&on, &off));
        assert!(same_summary(&on, &faster));
    }

    #[test]
    fn wifi_turns_on_or_off_only_where_the_system_has_it() {
        assert!(check_wifi(Some(false)).is_ok());
        assert!(check_wifi(None).is_err());
        assert_eq!(powered(true, true), Ok(()));
        assert!(powered(false, true).unwrap_err().contains("turn Wi-Fi on"));
        assert!(
            powered(false, false)
                .unwrap_err()
                .contains("turn Wi-Fi off")
        );
    }

    #[test]
    fn reads_this_computer_without_asking_for_anything() {
        let watch = Watch::<Reading>::default();
        let worker = watch
            .follow(Wanted {
                shown: true,
                detail: true,
            })
            .unwrap();
        watch.run(
            worker,
            |changed| Network {
                native: native::Native::start(changed),
                connection: None,
                wifi_on: None,
                meter: Meter::default(),
            },
            |_| {
                watch.follow(Wanted::default());
            },
        );
        assert_eq!(watch.current().1, None);
    }
}
