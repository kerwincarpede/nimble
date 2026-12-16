mod device;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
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

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{
    opt_in::{Cause, Source, Wanted, Watch},
    panels::PanelId,
    registry,
};
use device::Device;

pub(super) const WIDGET: &str = "bluetooth";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum State {
    Waiting,
    Refused,
    Off,
    On,
    Connected,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Bluetooth {
    state: State,
    devices: Vec<Device>,
}

impl Bluetooth {
    fn on(mut devices: Vec<Device>) -> Self {
        devices.sort_by_cached_key(|device| {
            (
                !device.connected,
                device.name.to_lowercase(),
                device.id.clone(),
            )
        });
        let state = if devices.iter().any(|device| device.connected) {
            State::Connected
        } else {
            State::On
        };
        Self { state, devices }
    }

    fn off(devices: Vec<Device>) -> Self {
        let devices = devices
            .into_iter()
            .map(|device| Device {
                connected: false,
                battery: None,
                switchable: false,
                ..device
            })
            .collect();
        Self {
            state: State::Off,
            ..Self::on(devices)
        }
    }
}

type Reading = Option<Bluetooth>;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BluetoothReading {
    revision: u64,
    bluetooth: Reading,
}

struct Radio {
    native: native::Native,
    bluetooth: Reading,
}

impl Source for Radio {
    type Reading = Reading;

    const DETAIL_EVERY: Duration = Duration::from_secs(5);
    const IDLE_EVERY: Option<Duration> = native::IDLE_EVERY;

    fn read(&mut self, cause: Cause, _: bool) -> Reading {
        if cause == Cause::Change || native::READS_ON_TICK {
            self.bluetooth = self.native.read();
        }
        self.bluetooth.clone()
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
        .name("bar-bluetooth".into())
        .spawn(move || {
            let watch = handle.state::<Watch<Reading>>();
            watch.run(
                worker,
                |changed| Radio {
                    native: native::Native::start(changed),
                    bluetooth: None,
                },
                |_| publish(&handle),
            );
        });
    if let Err(error) = spawned {
        eprintln!("Could not watch Bluetooth for the Workspace bar: {error}");
    }
}

fn current(app: &AppHandle) -> BluetoothReading {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return BluetoothReading::default();
    };
    let (revision, reading) = watch.current();
    BluetoothReading {
        revision,
        bluetooth: reading.flatten(),
    }
}

fn publish(app: &AppHandle) {
    let reading = current(app);
    for (label, _) in registry::widget_targets(app, WIDGET, PanelId::Bluetooth) {
        let event = format!("bar://bluetooth-reading/{label}");
        let _ = app.emit_to(&label, &event, &reading);
    }
}

fn require_panel(window: &WebviewWindow, action: &str) -> Result<(), String> {
    if registry::has_detail(window.app_handle(), window.label(), PanelId::Bluetooth) {
        Ok(())
    } else {
        Err(format!("Open the Bluetooth panel to {action}."))
    }
}

fn check_switch(reading: &Reading, id: &str) -> Result<(), String> {
    let known = reading
        .iter()
        .flat_map(|bluetooth| &bluetooth.devices)
        .any(|device| device.id == id && device.switchable);
    if known {
        Ok(())
    } else {
        Err("This device is not available any more.".into())
    }
}

fn switched(done: bool, connected: bool) -> Result<(), String> {
    match (done, connected) {
        (true, _) => Ok(()),
        (false, true) => Err("Could not connect. Check that it is on and nearby.".into()),
        (false, false) => Err("Could not disconnect. Try again.".into()),
    }
}

#[tauri::command]
pub(crate) fn bluetooth_reading(window: WebviewWindow) -> Result<BluetoothReading, String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    Ok(current(window.app_handle()))
}

#[tauri::command]
pub(crate) async fn set_bluetooth_connected(
    window: WebviewWindow,
    id: String,
    connected: bool,
) -> Result<(), String> {
    require_panel(&window, "connect a device")?;
    check_switch(&current(window.app_handle()).bluetooth, &id)?;
    let done = tauri::async_runtime::spawn_blocking(move || native::set_connected(&id, connected))
        .await
        .map_err(|error| error.to_string())?;
    switched(done, connected)
}

#[tauri::command]
pub(crate) async fn open_bluetooth_settings(window: WebviewWindow) -> Result<(), String> {
    require_panel(&window, "open Bluetooth settings")?;
    tauri::async_runtime::spawn_blocking(native::open_settings)
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::{device::Kind, *};

    fn device(name: &str, connected: bool) -> Device {
        Device {
            id: format!("id-{name}"),
            name: name.into(),
            kind: Kind::Audio,
            connected,
            battery: connected.then_some(80),
            switchable: true,
        }
    }

    #[test]
    fn connected_devices_come_first_and_set_the_state() {
        let names = |bluetooth: &Bluetooth| {
            bluetooth
                .devices
                .iter()
                .map(|device| device.name.clone())
                .collect::<Vec<_>>()
        };
        let on = Bluetooth::on(vec![device("speaker", false), device("Keyboard", false)]);
        assert_eq!(on.state, State::On);
        assert_eq!(names(&on), ["Keyboard", "speaker"]);
        let connected = Bluetooth::on(vec![
            device("Keyboard", false),
            device("speaker", true),
            device("Mouse", true),
        ]);
        assert_eq!(connected.state, State::Connected);
        assert_eq!(names(&connected), ["Mouse", "speaker", "Keyboard"]);
    }

    #[test]
    fn with_bluetooth_off_devices_stay_listed_but_nothing_is_connected() {
        let off = Bluetooth::off(vec![device("Mouse", true)]);
        assert_eq!(off.state, State::Off);
        let mouse = &off.devices[0];
        assert_eq!(
            (mouse.connected, mouse.battery, mouse.switchable),
            (false, None, false)
        );
    }

    #[test]
    fn the_page_switches_only_devices_the_system_lists_and_allows() {
        let fixed = Device {
            switchable: false,
            ..device("Keyboard", false)
        };
        let reading = Some(Bluetooth::on(vec![device("Mouse", true), fixed]));
        assert!(check_switch(&reading, "id-Mouse").is_ok());
        assert!(check_switch(&reading, "id-Keyboard").is_err());
        assert!(check_switch(&reading, "/org/bluez").is_err());
        assert!(check_switch(&None, "id-Mouse").is_err());
    }

    #[test]
    fn a_failed_switch_says_what_to_do() {
        assert_eq!(switched(true, true), Ok(()));
        assert!(switched(false, true).unwrap_err().contains("nearby"));
        assert!(switched(false, false).unwrap_err().contains("disconnect"));
    }

    #[test]
    fn the_page_gets_the_state_and_each_device() {
        let reading = BluetoothReading {
            revision: 2,
            bluetooth: Some(Bluetooth::on(vec![device("Mouse", true)])),
        };
        assert_eq!(
            serde_json::to_value(reading).unwrap(),
            serde_json::json!({
                "revision": 2,
                "bluetooth": {
                    "state": "connected",
                    "devices": [{
                        "id": "id-Mouse", "name": "Mouse", "kind": "audio",
                        "connected": true, "battery": 80, "switchable": true
                    }]
                }
            })
        );
    }

    #[test]
    fn a_returning_bar_reads_bluetooth_again() {
        use super::super::opt_in::{again_event, watched};
        assert!(watched().any(|entry| entry == (PanelId::Bluetooth, WIDGET)));
        assert_eq!(
            again_event(WIDGET, "bar-a"),
            "bar://bluetooth-reading/bar-a/again"
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn reads_this_computer_without_asking_for_anything() {
        let watch = Watch::<Reading>::default();
        let worker = watch
            .follow(Wanted {
                shown: true,
                detail: false,
            })
            .unwrap();
        watch.run(
            worker,
            |changed| Radio {
                native: native::Native::start(changed),
                bluetooth: None,
            },
            |_| {
                watch.follow(Wanted::default());
            },
        );
        assert_eq!(watch.current().1, None);
    }
}
