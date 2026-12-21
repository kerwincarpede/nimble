mod audio;
mod battery;

use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Arc, Mutex, MutexGuard, Once,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use ::windows::{
    Devices::{
        Bluetooth::{BluetoothAdapter, BluetoothDevice, BluetoothLEDevice},
        Enumeration::{
            DeviceInformation, DeviceInformationKind, DeviceInformationUpdate, DeviceWatcher,
        },
        Radios::{Radio, RadioAccessStatus, RadioState},
    },
    Foundation::{IPropertyValue, TypedEventHandler},
    Win32::{
        System::Com::CoIncrementMTAUsage,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{GUID, HSTRING, IInspectable, Interface, PCWSTR, Result as WinResult, w},
};
use windows_collections::IIterable;

use super::{
    super::opt_in::Changed,
    Bluetooth, Reading,
    device::{Device, Kind},
};

pub(super) use audio::set_connected;

pub(super) const IDLE_EVERY: Option<Duration> = Some(Duration::from_secs(60));
pub(super) const READS_ON_TICK: bool = true;

const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const CONTAINER: &str = "System.Devices.Aep.ContainerId";
const CLASS_MAJOR: &str = "System.Devices.Aep.Bluetooth.Cod.Major";
const CLASS_MINOR: &str = "System.Devices.Aep.Bluetooth.Cod.Minor";
const APPEARANCE: &str = "System.Devices.Aep.Bluetooth.Le.Appearance";

type Known = Arc<Mutex<BTreeMap<String, DeviceInformation>>>;

fn join_com() {
    static COM: Once = Once::new();
    COM.call_once(|| {
        let _ = unsafe { CoIncrementMTAUsage() };
    });
}

fn locked(known: &Known) -> MutexGuard<'_, BTreeMap<String, DeviceInformation>> {
    known.lock().unwrap_or_else(|poison| poison.into_inner())
}

struct Watcher(DeviceWatcher);

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

fn follow(
    watcher: DeviceWatcher,
    known: Option<&Known>,
    changed: &Changed,
    flag: Option<&Arc<AtomicBool>>,
) -> WinResult<Watcher> {
    let (devices, notify, flag_added) = (known.cloned(), changed.clone(), flag.cloned());
    watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
        move |_, found| {
            if let (Some(devices), Some(found)) = (&devices, found.as_ref()) {
                locked(devices).insert(found.Id()?.to_string_lossy(), found.clone());
            }
            if let Some(flag) = &flag_added {
                flag.store(true, Ordering::Release);
            }
            notify.notify();
            Ok(())
        },
    ))?;
    let (devices, notify, flag_updated) = (known.cloned(), changed.clone(), flag.cloned());
    watcher.Updated(
        &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, update| {
            if let (Some(devices), Some(update)) = (&devices, update.as_ref())
                && let Some(device) = locked(devices).get(&update.Id()?.to_string_lossy())
            {
                device.Update(update)?;
            }
            if let Some(flag) = &flag_updated {
                flag.store(true, Ordering::Release);
            }
            notify.notify();
            Ok(())
        }),
    )?;
    let (devices, notify, flag_removed) = (known.cloned(), changed.clone(), flag.cloned());
    watcher.Removed(
        &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, gone| {
            if let (Some(devices), Some(gone)) = (&devices, gone.as_ref()) {
                locked(devices).remove(&gone.Id()?.to_string_lossy());
            }
            if let Some(flag) = &flag_removed {
                flag.store(true, Ordering::Release);
            }
            notify.notify();
            Ok(())
        }),
    )?;
    let (notify, flag_done) = (changed.clone(), flag.cloned());
    watcher.EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
        move |_, _| {
            if let Some(flag) = &flag_done {
                flag.store(true, Ordering::Release);
            }
            notify.notify();
            Ok(())
        },
    ))?;
    watcher.Start()?;
    Ok(Watcher(watcher))
}

fn watch_paired(selector: &HSTRING, known: &Known, changed: &Changed) -> WinResult<Watcher> {
    let properties: Vec<HSTRING> = [CONNECTED, CONTAINER, CLASS_MAJOR, CLASS_MINOR, APPEARANCE]
        .map(HSTRING::from)
        .to_vec();
    let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
        selector,
        &IIterable::from(properties),
        DeviceInformationKind::AssociationEndpoint,
    )?;
    follow(watcher, Some(known), changed, None)
}

struct Power {
    radio: Radio,
    token: i64,
}

impl Power {
    fn follow(changed: Changed) -> Option<Self> {
        let adapter = BluetoothAdapter::GetDefaultAsync().ok()?.join().ok()?;
        let radio = adapter.GetRadioAsync().ok()?.join().ok()?;
        let token = radio
            .StateChanged(&TypedEventHandler::new(move |_, _| {
                changed.notify();
                Ok(())
            }))
            .ok()?;
        Some(Self { radio, token })
    }

    fn is_on(&self) -> bool {
        self.radio.State() == Ok(RadioState::On)
    }
}

impl Drop for Power {
    fn drop(&mut self) {
        let _ = self.radio.RemoveStateChanged(self.token);
    }
}

pub(super) fn set_on(on: bool) -> bool {
    join_com();
    let set = || -> WinResult<bool> {
        let adapter = BluetoothAdapter::GetDefaultAsync()?.join()?;
        let radio = adapter.GetRadioAsync()?.join()?;
        if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
            return Ok(false);
        }
        let state = if on { RadioState::On } else { RadioState::Off };
        Ok(radio.SetStateAsync(state)?.join()? == RadioAccessStatus::Allowed)
    };
    set().unwrap_or(false)
}

pub(super) struct Native {
    changed: Changed,
    known: Known,
    power: Option<Power>,
    adapter_changed: Arc<AtomicBool>,
    _watchers: Vec<Watcher>,
}

impl Native {
    pub fn start(changed: Changed) -> Self {
        join_com();
        let known = Known::default();
        let adapter_changed = Arc::new(AtomicBool::new(true));
        let adapters = BluetoothAdapter::GetDeviceSelector()
            .and_then(|selector| DeviceInformation::CreateWatcherAqsFilter(&selector))
            .and_then(|watcher| follow(watcher, None, &changed, Some(&adapter_changed)));
        let classic = BluetoothDevice::GetDeviceSelectorFromPairingState(true)
            .and_then(|selector| watch_paired(&selector, &known, &changed));
        let low_energy = BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)
            .and_then(|selector| watch_paired(&selector, &known, &changed));
        Self {
            changed,
            known,
            power: None,
            adapter_changed,
            _watchers: [adapters, classic, low_energy]
                .into_iter()
                .flatten()
                .collect(),
        }
    }

    pub fn read(&mut self) -> Reading {
        if self.adapter_changed.swap(false, Ordering::AcqRel)
            || self
                .power
                .as_ref()
                .is_none_or(|power| power.radio.State().is_err())
        {
            self.power = Power::follow(self.changed.clone());
        }
        let on = self.power.as_ref()?.is_on();
        let found = locked(&self.known)
            .iter()
            .filter_map(|(id, device)| Found::read(id, device))
            .collect();
        let found = merged(found);
        let any_connected = on && found.iter().any(|device| device.connected);
        let batteries = if any_connected {
            battery::levels()
        } else {
            HashMap::new()
        };
        let audio = audio::containers();
        let devices = found
            .into_iter()
            .map(|found| found.shown(&batteries, &audio))
            .collect();
        Some(if on {
            Bluetooth::on(devices)
        } else {
            Bluetooth::off(devices)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    id: String,
    container: Option<GUID>,
    name: String,
    kind: Kind,
    connected: bool,
}

impl Found {
    fn read(id: &str, device: &DeviceInformation) -> Option<Self> {
        if !device.Pairing().ok()?.IsPaired().ok()? {
            return None;
        }
        let value = |name: &str| -> Option<IPropertyValue> {
            device
                .Properties()
                .ok()?
                .Lookup(&HSTRING::from(name))
                .ok()?
                .cast()
                .ok()
        };
        let number = |name: &str| -> Option<u32> {
            let value = value(name)?;
            value
                .GetUInt16()
                .map(u32::from)
                .or_else(|_| value.GetUInt32())
                .or_else(|_| value.GetUInt8().map(u32::from))
                .ok()
        };
        Some(Self {
            id: id.to_owned(),
            container: value(CONTAINER)
                .and_then(|value| value.GetGuid().ok())
                .filter(|container| *container != GUID::zeroed()),
            name: device
                .Name()
                .ok()
                .map(|name| name.to_string_lossy())
                .filter(|name| !name.is_empty())?,
            kind: match number(CLASS_MAJOR) {
                Some(major) => Kind::of_class(major, number(CLASS_MINOR).unwrap_or(0)),
                None => number(APPEARANCE).map_or(Kind::Other, kind_of_appearance),
            },
            connected: value(CONNECTED)
                .and_then(|value| value.GetBoolean().ok())
                .unwrap_or(false),
        })
    }

    fn shown(self, batteries: &HashMap<GUID, u8>, audio: &[GUID]) -> Device {
        let container = self.container;
        Device {
            id: container.map_or(self.id, audio::id),
            name: self.name,
            kind: self.kind,
            connected: self.connected,
            battery: container
                .filter(|_| self.connected)
                .and_then(|container| batteries.get(&container).copied()),
            switchable: container.is_some_and(|container| audio.contains(&container)),
        }
    }
}

fn merged(found: Vec<Found>) -> Vec<Found> {
    let mut devices: Vec<Found> = Vec::new();
    for next in found {
        let same = devices
            .iter_mut()
            .find(|device| device.container.is_some() && device.container == next.container);
        match same {
            Some(device) => {
                device.connected |= next.connected;
                if device.kind == Kind::Other {
                    device.kind = next.kind;
                }
            }
            None => devices.push(next),
        }
    }
    devices
}

fn kind_of_appearance(appearance: u32) -> Kind {
    const PHONE: u32 = 1;
    const COMPUTER: u32 = 2;
    const INPUT: u32 = 15;
    const SPEAKER: u32 = 33;
    const HEADSET: u32 = 37;
    match (appearance >> 6, appearance & 0x3f) {
        (PHONE, _) => Kind::Phone,
        (COMPUTER, _) => Kind::Computer,
        (INPUT, 1) => Kind::Keyboard,
        (INPUT, 2) => Kind::Mouse,
        (INPUT, 3 | 4) => Kind::Gamepad,
        (SPEAKER..=HEADSET, _) => Kind::Audio,
        _ => Kind::Other,
    }
}

pub(super) fn open_settings() -> Result<(), String> {
    join_com();
    let instance = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:bluetooth"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if instance.0.addr() > 32 {
        Ok(())
    } else {
        Err("Could not open Bluetooth settings.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: &str, container: Option<u128>, kind: Kind, connected: bool) -> Found {
        Found {
            id: id.into(),
            container: container.map(GUID::from_u128),
            name: id.into(),
            kind,
            connected,
        }
    }

    #[test]
    fn a_device_paired_over_both_kinds_of_bluetooth_is_listed_once() {
        let devices = merged(vec![
            found("classic", Some(1), Kind::Other, false),
            found("low energy", Some(1), Kind::Audio, true),
            found("mouse", None, Kind::Mouse, false),
            found("keyboard", None, Kind::Keyboard, false),
        ]);
        assert_eq!(devices.len(), 3);
        assert_eq!(
            devices[0],
            Found {
                name: "classic".into(),
                ..found("classic", Some(1), Kind::Audio, true)
            }
        );
    }

    #[test]
    fn only_audio_devices_can_be_switched_and_only_connected_ones_show_a_battery() {
        let (headset, mouse) = (GUID::from_u128(1), GUID::from_u128(2));
        let batteries = HashMap::from([(headset, 80), (mouse, 55)]);
        let shown = |found: Found| found.shown(&batteries, &[headset]);
        let device = shown(found("headset", Some(1), Kind::Audio, false));
        assert_eq!((device.battery, device.switchable), (None, true));
        assert_eq!(device.id, audio::id(headset));
        let device = shown(found("mouse", Some(2), Kind::Mouse, true));
        assert_eq!((device.battery, device.switchable), (Some(55), false));
        let device = shown(found("unknown", None, Kind::Other, true));
        assert_eq!((device.id.as_str(), device.battery), ("unknown", None));
    }

    #[test]
    fn low_energy_devices_tell_their_kind() {
        assert_eq!(
            [961, 962, 964, 64, 128, 2113, 0].map(kind_of_appearance),
            [
                Kind::Keyboard,
                Kind::Mouse,
                Kind::Gamepad,
                Kind::Phone,
                Kind::Computer,
                Kind::Audio,
                Kind::Other
            ]
        );
    }
}
