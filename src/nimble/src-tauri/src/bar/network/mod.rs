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
    opt_in::{Cause, Changed, Source, Wanted, Watch},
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
    meter: Meter,
}

impl Source for Network {
    type Reading = Reading;

    const DETAIL_EVERY: Duration = Duration::from_secs(1);
    const IDLE_EVERY: Option<Duration> = native::IDLE_EVERY;

    fn read(&mut self, cause: Cause, detail: bool) -> Reading {
        if cause == Cause::Change || native::READS_ON_TICK {
            self.connection = self.native.connection();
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
            speed,
        }
    }
}

pub(super) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    app.manage(Watch::<Reading>::default());
}

pub(super) fn follow(app: &AppHandle, wanted: Wanted) {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return;
    };
    let Some(worker) = watch.follow(wanted) else {
        return;
    };
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("bar-network".into())
        .spawn(move || {
            let watch = handle.state::<Watch<Reading>>();
            watch.run(
                worker,
                |changed: Changed| Network {
                    native: native::Native::start(changed),
                    connection: None,
                    meter: Meter::default(),
                },
                |before| publish(&handle, before),
            );
        });
    if let Err(error) = spawned {
        eprintln!("Could not watch the network for the Workspace bar: {error}");
    }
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
    let summary = before.map(|before| &before.connection) != Some(&reading.reading.connection);
    for (label, detail) in registry::widget_targets(app, WIDGET, PanelId::Network) {
        if detail || summary {
            let event = format!("bar://network-reading/{label}");
            let _ = app.emit_to(&label, &event, reading.clone().for_bar(detail));
        }
    }
}

fn require_panel(window: &WebviewWindow, action: &str) -> Result<(), String> {
    if registry::has_detail(window.app_handle(), window.label(), PanelId::Network) {
        Ok(())
    } else {
        Err(format!("Open the Network panel to {action}."))
    }
}

#[tauri::command]
pub(crate) fn network_reading(window: WebviewWindow) -> Result<NetworkReading, String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    let app = window.app_handle();
    let detail = registry::has_detail(app, window.label(), PanelId::Network);
    Ok(current(app).for_bar(detail))
}

#[tauri::command]
pub(crate) async fn open_network_settings(window: WebviewWindow) -> Result<(), String> {
    require_panel(&window, "open network settings")?;
    let wifi = current(window.app_handle())
        .reading
        .connection
        .is_some_and(|connection| connection.kind == Kind::Wifi);
    tauri::async_runtime::spawn_blocking(move || native::open_settings(wifi))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn show_network_name(window: WebviewWindow) -> Result<(), String> {
    require_panel(&window, "show the network name")?;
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
                "revision": 4, "connection": connection,
                "speed": { "download": 2000, "upload": 300 }
            })
        );
        assert_eq!(
            serde_json::to_value(reading.for_bar(false)).unwrap()["speed"],
            serde_json::Value::Null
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
                meter: Meter::default(),
            },
            |_| {
                watch.follow(Wanted::default());
            },
        );
        assert_eq!(watch.current().1, None);
    }
}
