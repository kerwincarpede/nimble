use std::sync::{Arc, Mutex};

use gio::{
    BusType, DBusCallFlags, DBusConnection, DBusMessageType,
    glib::{
        Variant, VariantDict,
        variant::{FromVariant, ObjectPath},
    },
    prelude::*,
};

use super::{
    super::{
        super::device::dbus::{self, NO_CANCEL, Target},
        Connection, Kind,
        address::{address_of, addresses},
    },
    Changed, Found,
};

const SERVICE: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const ACCESS_POINTS: &str = "/org/freedesktop/NetworkManager/AccessPoint/";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const WIFI_DEVICE: u32 = 2;
const SWITCH_TIMEOUT_MS: i32 = 30_000;
const CHANGES: &str = "type='signal',sender='org.freedesktop.NetworkManager',interface='org.freedesktop.DBus.Properties',path_namespace='/org/freedesktop/NetworkManager'";

trait Properties {
    fn all(&self, path: &str, interface: &str) -> Option<VariantDict>;
}

impl Properties for DBusConnection {
    fn all(&self, path: &str, interface: &str) -> Option<VariantDict> {
        let target = Target {
            name: SERVICE,
            path,
            interface: "org.freedesktop.DBus.Properties",
        };
        let reply = dbus::call(
            self,
            &target,
            "GetAll",
            Some(&(interface,).to_variant()),
            DBusCallFlags::NO_AUTO_START,
        )
        .ok()?;
        let properties = reply.try_child_value(0)?;
        properties
            .is::<VariantDict>()
            .then(|| VariantDict::new(Some(&properties)))
    }
}

pub(super) struct Manager {
    bus: DBusConnection,
    access_point: Arc<Mutex<Option<String>>>,
}

impl Manager {
    pub fn start(changed: Changed) -> Option<Self> {
        let bus = dbus::connect(BusType::System).ok()?;
        let access_point = Arc::new(Mutex::new(None::<String>));
        let current = Arc::clone(&access_point);
        bus.add_filter(move |_, message, incoming| {
            if incoming
                && message.message_type() == DBusMessageType::Signal
                && message.path().is_some_and(|path| {
                    let current = current.lock().unwrap_or_else(|p| p.into_inner());
                    concerns(&path, current.as_deref())
                })
            {
                changed.notify();
            }
            Some(message.clone())
        });
        let manager = Self { bus, access_point };
        let target = Target {
            name: "org.freedesktop.DBus",
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
        };
        dbus::call(
            &manager.bus,
            &target,
            "AddMatch",
            Some(&(CHANGES,).to_variant()),
            DBusCallFlags::NONE,
        )
        .ok()?;
        Some(manager)
    }

    pub fn connection(&self) -> Option<Found> {
        let primary = primary(&self.bus);
        *self.access_point.lock().unwrap_or_else(|p| p.into_inner()) = primary
            .as_ref()
            .and_then(|primary| primary.access_point.clone());
        let Primary {
            interface,
            kind,
            name,
            strength,
            ..
        } = primary?;
        Some(Found {
            connection: Connection {
                kind,
                name,
                strength,
                address: address_of(&interface, &addresses()),
                name_access: None,
            },
            interface,
        })
    }
}

impl Manager {
    pub fn wifi_on(&self) -> Option<bool> {
        wifi_on(&self.bus)
    }
}

pub(in super::super) fn set_wifi_on(on: bool) -> bool {
    let Ok(bus) = dbus::connect(BusType::System) else {
        return false;
    };
    let done = bus
        .call_sync(
            Some(SERVICE),
            ROOT,
            "org.freedesktop.DBus.Properties",
            "Set",
            Some(&(SERVICE, "WirelessEnabled", on.to_variant()).to_variant()),
            None,
            DBusCallFlags::NO_AUTO_START | DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
            SWITCH_TIMEOUT_MS,
            NO_CANCEL,
        )
        .is_ok();
    let _ = bus.close_sync(NO_CANCEL);
    done
}

fn wifi_on(bus: &impl Properties) -> Option<bool> {
    let root = bus.all(ROOT, SERVICE)?;
    let has_wifi = get::<Vec<ObjectPath>>(&root, "Devices")?
        .iter()
        .filter_map(|device| bus.all(device.as_str(), DEVICE))
        .any(|device| get::<u32>(&device, "DeviceType") == Some(WIFI_DEVICE));
    if !has_wifi {
        return None;
    }
    get(&root, "WirelessEnabled")
}

impl Drop for Manager {
    fn drop(&mut self) {
        let _ = self.bus.close_sync(NO_CANCEL);
    }
}

fn concerns(path: &str, access_point: Option<&str>) -> bool {
    path.starts_with(ROOT) && (!path.starts_with(ACCESS_POINTS) || access_point == Some(path))
}

#[derive(Debug, PartialEq, Eq)]
struct Primary {
    interface: String,
    kind: Kind,
    name: Option<String>,
    strength: Option<u8>,
    access_point: Option<String>,
}

fn get<T: FromVariant>(properties: &VariantDict, key: &str) -> Option<T> {
    properties
        .lookup_value(key, None)
        .and_then(|value: Variant| value.get())
}

fn path(properties: &VariantDict, key: &str) -> Option<String> {
    let path: ObjectPath = get(properties, key)?;
    (path.as_str() != "/").then(|| path.as_str().to_owned())
}

fn primary(bus: &impl Properties) -> Option<Primary> {
    let root = bus.all(ROOT, SERVICE)?;
    let active = bus.all(&path(&root, "PrimaryConnection")?, ACTIVE)?;
    let device = get::<Vec<ObjectPath>>(&active, "Devices")?
        .first()
        .and_then(|device| bus.all(device.as_str(), DEVICE))?;
    let interface = ["IpInterface", "Interface"]
        .into_iter()
        .filter_map(|key| get::<String>(&device, key))
        .find(|name| !name.is_empty())?;
    let kind = match get::<String>(&active, "Type")?.as_str() {
        "802-11-wireless" => Kind::Wifi,
        "802-3-ethernet" | "bond" | "bridge" | "team" | "vlan" => Kind::Wired,
        _ => Kind::Other,
    };
    let saved = get::<String>(&active, "Id").filter(|name| !name.is_empty());
    if kind != Kind::Wifi {
        return Some(Primary {
            interface,
            kind,
            name: saved,
            strength: None,
            access_point: None,
        });
    }
    let access_point = path(&active, "SpecificObject");
    let signal = access_point
        .as_deref()
        .and_then(|path| bus.all(path, ACCESS_POINT));
    let broadcast = signal
        .as_ref()
        .and_then(|signal| get::<Vec<u8>>(signal, "Ssid"))
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(&name).into_owned());
    Some(Primary {
        interface,
        kind,
        name: broadcast.or(saved),
        strength: signal
            .as_ref()
            .and_then(|signal| get::<u8>(signal, "Strength"))
            .map(bars),
        access_point,
    })
}

fn bars(percent: u8) -> u8 {
    match percent {
        0..=30 => 1,
        31..=55 => 2,
        56..=80 => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const WIFI: &str = "/org/freedesktop/NetworkManager/AccessPoint/7";

    #[derive(Default)]
    struct Fake(HashMap<&'static str, Vec<(String, Variant)>>);

    impl Fake {
        fn with(mut self, path: &'static str, properties: &[(&str, Variant)]) -> Self {
            let properties = properties
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()));
            self.0.insert(path, properties.collect());
            self
        }
    }

    impl Properties for Fake {
        fn all(&self, path: &str, _: &str) -> Option<VariantDict> {
            let dict = VariantDict::new(None);
            for (key, value) in self.0.get(path)? {
                dict.insert_value(key, value);
            }
            Some(dict)
        }
    }

    fn object(path: &str) -> ObjectPath {
        path.to_owned().try_into().unwrap()
    }

    fn connected(kind: &str, access_point: &str) -> Fake {
        Fake::default()
            .with(
                ROOT,
                &[("PrimaryConnection", object("/active/1").to_variant())],
            )
            .with(
                "/active/1",
                &[
                    ("Type", kind.to_variant()),
                    ("Id", "Saved name".to_variant()),
                    ("Devices", vec![object("/device/2")].to_variant()),
                    ("SpecificObject", object(access_point).to_variant()),
                ],
            )
            .with(
                "/device/2",
                &[
                    ("Interface", "wlan0".to_variant()),
                    ("IpInterface", "".to_variant()),
                ],
            )
    }

    #[test]
    fn reads_the_wifi_name_and_strength_from_its_access_point() {
        let bus = connected("802-11-wireless", WIFI).with(
            WIFI,
            &[
                ("Ssid", b"Home".to_vec().to_variant()),
                ("Strength", 72_u8.to_variant()),
            ],
        );
        assert_eq!(
            primary(&bus),
            Some(Primary {
                interface: "wlan0".into(),
                kind: Kind::Wifi,
                name: Some("Home".into()),
                strength: Some(3),
                access_point: Some(WIFI.into()),
            })
        );
    }

    #[test]
    fn leaves_out_the_strength_networkmanager_does_not_give() {
        let wifi = primary(&connected("802-11-wireless", "/")).unwrap();
        assert_eq!(
            (wifi.name.as_deref(), wifi.strength, wifi.access_point),
            (Some("Saved name"), None, None)
        );
        let wired = primary(&connected("802-3-ethernet", "/")).unwrap();
        assert_eq!((wired.kind, wired.strength), (Kind::Wired, None));
        assert_eq!(primary(&connected("gsm", "/")).unwrap().kind, Kind::Other);
    }

    #[test]
    fn has_no_connection_while_networkmanager_has_none() {
        let bus = Fake::default().with(ROOT, &[("PrimaryConnection", object("/").to_variant())]);
        assert_eq!(primary(&bus), None);
        assert_eq!(primary(&Fake::default()), None);
    }

    #[test]
    fn other_networks_nearby_wake_nothing() {
        let other = "/org/freedesktop/NetworkManager/AccessPoint/8";
        assert!(concerns(WIFI, Some(WIFI)));
        assert!(!concerns(other, Some(WIFI)));
        assert!(!concerns(other, None));
        assert!(concerns(ROOT, None));
        assert!(!concerns("/org/freedesktop/UPower", None));
    }

    #[test]
    fn reads_whether_wifi_is_on_only_with_a_wifi_device() {
        let bus = |enabled: bool, device_type: u32| {
            Fake::default()
                .with(
                    ROOT,
                    &[
                        ("Devices", vec![object("/device/2")].to_variant()),
                        ("WirelessEnabled", enabled.to_variant()),
                    ],
                )
                .with("/device/2", &[("DeviceType", device_type.to_variant())])
        };
        assert_eq!(wifi_on(&bus(true, WIFI_DEVICE)), Some(true));
        assert_eq!(wifi_on(&bus(false, WIFI_DEVICE)), Some(false));
        assert_eq!(wifi_on(&bus(true, 1)), None, "wired only");
        assert_eq!(wifi_on(&Fake::default()), None);
    }

    #[test]
    fn strength_becomes_four_bars() {
        assert_eq!(
            [0, 30, 31, 55, 56, 80, 81, 100].map(bars),
            [1, 1, 2, 2, 3, 3, 4, 4]
        );
    }
}
