use std::{collections::HashMap, env, time::Duration};

use gio::{
    BusType, DBusCallFlags, DBusConnection, DBusMessage, DBusMessageType,
    glib::{
        Variant, VariantDict,
        variant::{FromVariant, ObjectPath},
    },
    prelude::*,
};

use super::{
    super::{
        device::dbus::{self, NO_CANCEL, Target},
        opt_in::Changed,
        system::{find_binary, path_dirs},
    },
    Bluetooth, Reading,
    device::{Device, Kind},
};
use crate::runtime::executor::{Launcher, SystemLauncher};

pub(super) const IDLE_EVERY: Option<Duration> = None;
pub(super) const READS_ON_TICK: bool = false;

const SERVICE: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const CONNECT_TIMEOUT_MS: i32 = 30_000;
const CHANGES: [&str; 3] = [
    "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties',path_namespace='/org/bluez'",
    "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.ObjectManager'",
    "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'",
];
const SHOWN: [&str; 7] = [
    "Powered",
    "Paired",
    "Connected",
    "Alias",
    "Icon",
    "Percentage",
    "Adapter",
];

type Objects = HashMap<ObjectPath, HashMap<String, VariantDict>>;

pub(super) struct Native {
    bus: Option<DBusConnection>,
}

impl Native {
    pub fn start(changed: Changed) -> Self {
        Self {
            bus: watch(changed),
        }
    }

    pub fn read(&mut self) -> Reading {
        bluetooth(&objects(self.bus.as_ref()?)?)
    }
}

fn objects(bus: &DBusConnection) -> Option<Objects> {
    let target = Target {
        name: SERVICE,
        path: "/",
        interface: "org.freedesktop.DBus.ObjectManager",
    };
    let reply = dbus::call(
        bus,
        &target,
        "GetManagedObjects",
        None,
        DBusCallFlags::NO_AUTO_START,
    )
    .ok()?;
    reply.try_child_value(0)?.get()
}

impl Drop for Native {
    fn drop(&mut self) {
        if let Some(bus) = &self.bus {
            let _ = bus.close_sync(NO_CANCEL);
        }
    }
}

fn watch(changed: Changed) -> Option<DBusConnection> {
    let bus = dbus::connect(BusType::System).ok()?;
    bus.add_filter(move |_, message, incoming| {
        if incoming && message.message_type() == DBusMessageType::Signal && concerns(message) {
            changed.notify();
        }
        Some(message.clone())
    });
    let target = Target {
        name: "org.freedesktop.DBus",
        path: "/org/freedesktop/DBus",
        interface: "org.freedesktop.DBus",
    };
    for rule in CHANGES {
        dbus::call(
            &bus,
            &target,
            "AddMatch",
            Some(&(rule,).to_variant()),
            DBusCallFlags::NONE,
        )
        .ok()?;
    }
    Some(bus)
}

fn concerns(message: &DBusMessage) -> bool {
    match message.member().as_deref() {
        Some("PropertiesChanged") => message.body().is_none_or(|body| changes_what_shows(&body)),
        Some("InterfacesAdded" | "InterfacesRemoved" | "NameOwnerChanged") => true,
        _ => false,
    }
}

fn changes_what_shows(body: &Variant) -> bool {
    let Some((_, changed, gone)) = body.get::<(String, HashMap<String, Variant>, Vec<String>)>()
    else {
        return true;
    };
    changed
        .keys()
        .chain(&gone)
        .any(|name| SHOWN.contains(&name.as_str()))
}

fn get<T: FromVariant>(properties: &VariantDict, key: &str) -> Option<T> {
    properties
        .lookup_value(key, None)
        .and_then(|value: Variant| value.get())
}

fn bluetooth(objects: &Objects) -> Reading {
    let adapters: HashMap<&str, bool> = objects
        .iter()
        .filter_map(|(path, interfaces)| {
            let adapter = interfaces.get(ADAPTER)?;
            Some((path.as_str(), get(adapter, "Powered").unwrap_or(false)))
        })
        .collect();
    if adapters.is_empty() {
        return None;
    }
    let devices = objects
        .iter()
        .filter_map(|(path, interfaces)| device(path.as_str(), interfaces, &adapters))
        .collect();
    Some(if adapters.values().any(|powered| *powered) {
        Bluetooth::on(devices)
    } else {
        Bluetooth::off(devices)
    })
}

fn device(
    path: &str,
    interfaces: &HashMap<String, VariantDict>,
    adapters: &HashMap<&str, bool>,
) -> Option<Device> {
    let device = interfaces.get(DEVICE)?;
    if !get::<bool>(device, "Paired")? {
        return None;
    }
    let adapter: ObjectPath = get(device, "Adapter")?;
    let powered = *adapters.get(adapter.as_str())?;
    let connected = powered && get(device, "Connected").unwrap_or(false);
    Some(Device {
        id: path.to_owned(),
        name: get::<String>(device, "Alias")
            .filter(|name| !name.is_empty())
            .or_else(|| get(device, "Address"))?,
        kind: get::<String>(device, "Icon").map_or(Kind::Other, |icon| kind(&icon)),
        connected,
        battery: interfaces
            .get(BATTERY)
            .filter(|_| connected)
            .and_then(|battery| get::<u8>(battery, "Percentage"))
            .filter(|percent| *percent <= 100),
        switchable: powered,
    })
}

fn kind(icon: &str) -> Kind {
    match icon {
        "input-keyboard" => Kind::Keyboard,
        "input-mouse" | "input-tablet" => Kind::Mouse,
        "input-gaming" => Kind::Gamepad,
        "phone" => Kind::Phone,
        "computer" => Kind::Computer,
        icon if icon.starts_with("audio-") => Kind::Audio,
        _ => Kind::Other,
    }
}

pub(super) fn set_connected(id: &str, connected: bool) -> bool {
    let method = if connected { "Connect" } else { "Disconnect" };
    let Ok(bus) = dbus::connect(BusType::System) else {
        return false;
    };
    let done = bus
        .call_sync(
            Some(SERVICE),
            id,
            DEVICE,
            method,
            None,
            None,
            DBusCallFlags::NO_AUTO_START,
            CONNECT_TIMEOUT_MS,
            NO_CANCEL,
        )
        .is_ok();
    let _ = bus.close_sync(NO_CANCEL);
    done
}

pub(super) fn set_on(on: bool) -> bool {
    let Ok(bus) = dbus::connect(BusType::System) else {
        return false;
    };
    let adapters = objects(&bus)
        .map(|objects| adapter_paths(&objects))
        .unwrap_or_default();
    let done = !adapters.is_empty()
        && adapters.iter().all(|path| {
            bus.call_sync(
                Some(SERVICE),
                path,
                "org.freedesktop.DBus.Properties",
                "Set",
                Some(&(ADAPTER, "Powered", on.to_variant()).to_variant()),
                None,
                DBusCallFlags::NO_AUTO_START | DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                CONNECT_TIMEOUT_MS,
                NO_CANCEL,
            )
            .is_ok()
        });
    let _ = bus.close_sync(NO_CANCEL);
    done
}

fn adapter_paths(objects: &Objects) -> Vec<String> {
    let mut paths: Vec<String> = objects
        .iter()
        .filter(|(_, interfaces)| interfaces.contains_key(ADAPTER))
        .map(|(path, _)| path.as_str().to_owned())
        .collect();
    paths.sort();
    paths
}

const GNOME: [&str; 2] = ["gnome-control-center", "bluetooth"];
const KDE: [&str; 2] = ["systemsettings", "kcm_bluetooth"];
const KDE_5: [&str; 2] = ["systemsettings5", "kcm_bluetooth"];
const BLUEMAN: [&str; 1] = ["blueman-manager"];
const BLUEBERRY: [&str; 1] = ["blueberry"];

fn settings_apps(desktop: &str) -> Vec<&'static [&'static str]> {
    let desktop = desktop.to_ascii_lowercase();
    if desktop.contains("kde") {
        vec![&KDE, &KDE_5, &BLUEMAN, &GNOME]
    } else if desktop.contains("cinnamon") {
        vec![&BLUEBERRY, &BLUEMAN, &GNOME]
    } else if desktop.contains("gnome") || desktop.contains("unity") {
        vec![&GNOME, &BLUEMAN]
    } else {
        vec![&BLUEMAN, &BLUEBERRY, &GNOME, &KDE, &KDE_5]
    }
}

pub(super) fn open_settings() -> Result<(), String> {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let dirs = path_dirs();
    settings_apps(&desktop)
        .into_iter()
        .find_map(|command| {
            let program = find_binary(command[0], &dirs)?;
            let args: Vec<String> = command[1..].iter().map(|arg| (*arg).to_owned()).collect();
            Some(SystemLauncher.spawn_detached(&program.to_string_lossy(), &args))
        })
        .unwrap_or_else(|| Err("No Bluetooth settings app is installed.".into()))
}

#[cfg(test)]
mod tests {
    use super::{super::State, *};

    const HCI: &str = "/org/bluez/hci0";

    fn object(path: &str) -> ObjectPath {
        path.to_owned().try_into().unwrap()
    }

    fn interface(name: &str, properties: &[(&str, Variant)]) -> (String, VariantDict) {
        let dict = VariantDict::new(None);
        for (key, value) in properties {
            dict.insert_value(key, value);
        }
        (name.to_owned(), dict)
    }

    fn adapter(powered: bool) -> (ObjectPath, HashMap<String, VariantDict>) {
        let adapter = interface(ADAPTER, &[("Powered", powered.to_variant())]);
        (object(HCI), HashMap::from([adapter]))
    }

    fn found(
        name: &str,
        paired: bool,
        connected: bool,
        battery: Option<u8>,
    ) -> (ObjectPath, HashMap<String, VariantDict>) {
        let device = interface(
            DEVICE,
            &[
                ("Adapter", object(HCI).to_variant()),
                ("Alias", name.to_variant()),
                ("Icon", "audio-headset".to_variant()),
                ("Paired", paired.to_variant()),
                ("Connected", connected.to_variant()),
            ],
        );
        let mut interfaces = HashMap::from([device]);
        interfaces.extend(
            battery.map(|percent| interface(BATTERY, &[("Percentage", percent.to_variant())])),
        );
        (object(&format!("{HCI}/dev_{name}")), interfaces)
    }

    #[test]
    fn reads_paired_devices_their_connections_and_batteries() {
        let objects = Objects::from([
            adapter(true),
            found("Speaker", true, false, None),
            found("Headset", true, true, Some(70)),
            found("Stranger", false, false, None),
        ]);
        let wire: Objects = objects.to_variant().get().unwrap();
        let reading = bluetooth(&wire).unwrap();
        assert_eq!(reading.state, State::Connected);
        let devices: Vec<_> = reading
            .devices
            .iter()
            .map(|device| (device.name.as_str(), device.connected, device.battery))
            .collect();
        assert_eq!(
            devices,
            [("Headset", true, Some(70)), ("Speaker", false, None)]
        );
        assert_eq!(reading.devices[0].kind, Kind::Audio);
        assert_eq!(reading.devices[0].id, "/org/bluez/hci0/dev_Headset");
        assert!(reading.devices.iter().all(|device| device.switchable));
    }

    #[test]
    fn tells_off_from_on_and_from_a_computer_without_bluetooth() {
        let state = |objects: Objects| bluetooth(&objects).map(|reading| reading.state);
        assert_eq!(state(Objects::new()), None);
        assert_eq!(state(Objects::from([adapter(true)])), Some(State::On));
        assert_eq!(
            state(Objects::from([
                adapter(false),
                found("Headset", true, false, None)
            ])),
            Some(State::Off)
        );
    }

    #[test]
    fn turns_every_adapter_on_or_off_but_no_device() {
        let objects = Objects::from([adapter(true), found("Headset", true, true, None)]);
        assert_eq!(adapter_paths(&objects), [HCI]);
        assert!(adapter_paths(&Objects::new()).is_empty());
    }

    #[test]
    fn signal_strength_of_devices_nearby_wakes_nothing() {
        let changed = |name: &str| {
            (
                DEVICE,
                HashMap::from([(name.to_owned(), 1_i16.to_variant())]),
                Vec::<String>::new(),
            )
                .to_variant()
        };
        assert!(!changes_what_shows(&changed("RSSI")));
        assert!(!changes_what_shows(&changed("ManufacturerData")));
        assert!(changes_what_shows(&changed("Connected")));
        let gone = (
            BATTERY,
            HashMap::<String, Variant>::new(),
            vec!["Percentage".to_owned()],
        );
        assert!(changes_what_shows(&gone.to_variant()));
    }

    #[test]
    fn opens_the_desktop_s_own_bluetooth_settings_first() {
        let first = |desktop| settings_apps(desktop)[0].join(" ");
        assert_eq!(first("ubuntu:GNOME"), "gnome-control-center bluetooth");
        assert_eq!(first("KDE"), "systemsettings kcm_bluetooth");
        assert_eq!(first("X-Cinnamon"), "blueberry");
        assert_eq!(first("sway"), "blueman-manager");
    }
}
