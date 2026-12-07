use std::{fs, path::Path, sync::mpsc::Sender};

use gio::{
    BusType, DBusCallFlags, DBusConnection, DBusMessageType,
    glib::{Variant, VariantDict, variant::ObjectPath},
    prelude::*,
};

use super::{
    super::{
        desktop::Event,
        reading::power_status,
        reading_types::{Battery, BatteryHealth, Power},
    },
    dbus::{self, NO_CANCEL, Target},
};

const UPOWER: &str = "org.freedesktop.UPower";
const UPOWER_PATH: &str = "/org/freedesktop/UPower";
const DISPLAY_DEVICE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const UPOWER_CHANGES: &str = "type='signal',sender='org.freedesktop.UPower',interface='org.freedesktop.DBus.Properties',path_namespace='/org/freedesktop/UPower'";
const SYSFS: &str = "/sys/class/power_supply";
const BATTERY_TYPE: u32 = 2;

pub(in crate::bar::device) fn battery() -> Option<Battery> {
    match Upower::connect().and_then(|upower| upower.battery()) {
        Some(battery) => battery,
        None => sysfs_battery(&supplies(Path::new(SYSFS))),
    }
}

pub(in crate::bar::device) fn battery_health() -> Option<BatteryHealth> {
    Upower::connect()
        .and_then(|upower| upower.health())
        .or_else(|| sysfs_health(&supplies(Path::new(SYSFS))))
}

struct Upower(DBusConnection);

impl Upower {
    fn connect() -> Option<Self> {
        dbus::connect(BusType::System).ok().map(Self)
    }

    fn properties(&self, path: &str, interface: &str) -> Option<VariantDict> {
        let target = Target {
            name: UPOWER,
            path,
            interface: "org.freedesktop.DBus.Properties",
        };
        let reply = dbus::call(
            &self.0,
            &target,
            "GetAll",
            Some(&(interface,).to_variant()),
            DBusCallFlags::NONE,
        )
        .ok()?;
        let properties = reply.try_child_value(0)?;
        properties
            .is::<VariantDict>()
            .then(|| VariantDict::new(Some(&properties)))
    }

    fn battery(&self) -> Option<Option<Battery>> {
        let on_battery = self
            .properties(UPOWER_PATH, UPOWER)
            .and_then(|upower| get(&upower, "OnBattery"))
            .unwrap_or(false);
        let device = self.properties(DISPLAY_DEVICE, DEVICE)?;
        Some(upower_battery(&device, on_battery))
    }

    fn health(&self) -> Option<BatteryHealth> {
        let target = Target {
            name: UPOWER,
            path: UPOWER_PATH,
            interface: UPOWER,
        };
        let reply = dbus::call(
            &self.0,
            &target,
            "EnumerateDevices",
            None,
            DBusCallFlags::NONE,
        )
        .ok()?;
        let (devices,) = reply.get::<(Vec<ObjectPath>,)>()?;
        devices
            .iter()
            .filter_map(|path| self.properties(path.as_str(), DEVICE))
            .find_map(|device| upower_health(&device))
    }
}

impl Drop for Upower {
    fn drop(&mut self) {
        let _ = self.0.close_sync(NO_CANCEL);
    }
}

fn get<T: gio::glib::variant::FromVariant>(properties: &VariantDict, key: &str) -> Option<T> {
    properties
        .lookup_value(key, None)
        .and_then(|value: Variant| value.get())
}

fn is_battery(device: &VariantDict) -> bool {
    get::<u32>(device, "Type") == Some(BATTERY_TYPE)
        && get::<bool>(device, "IsPresent") != Some(false)
}

fn upower_battery(device: &VariantDict, on_battery: bool) -> Option<Battery> {
    if !is_battery(device) {
        return None;
    }
    let percent = get::<f64>(device, "Percentage")?.clamp(0.0, 100.0).round() as u8;
    let estimate = |key| get::<i64>(device, key).filter(|&seconds| seconds > 0);
    let discharging = Power::Discharging {
        minutes: estimate("TimeToEmpty").map(minutes),
    };
    let power = match get::<u32>(device, "State") {
        Some(1) => Power::Charging {
            minutes: estimate("TimeToFull").map(minutes),
        },
        Some(2 | 3 | 6) => discharging,
        Some(4) => Power::Charged,
        _ if on_battery => discharging,
        _ if percent == 100 => Power::Charged,
        _ => Power::PluggedIn,
    };
    Some(Battery { percent, power })
}

fn minutes(seconds: i64) -> u32 {
    u32::try_from((seconds + 59) / 60).unwrap_or(u32::MAX)
}

fn upower_health(device: &VariantDict) -> Option<BatteryHealth> {
    if !is_battery(device) || get::<bool>(device, "PowerSupply") != Some(true) {
        return None;
    }
    let scaled = |key, scale: f64| {
        get::<f64>(device, key)
            .filter(|&value| value > 0.0)
            .map(|value| (value * scale).round() as i64)
    };
    BatteryHealth::from_readings(
        get::<i32>(device, "ChargeCycles")
            .filter(|&cycles| cycles > 0)
            .map(i64::from),
        scaled("EnergyFull", 1_000.0),
        scaled("EnergyFullDesign", 1_000.0),
        None,
        None,
        scaled("Temperature", 100.0),
    )
}

#[derive(Debug, Default)]
struct Supply {
    status: String,
    percent: Option<i64>,
    now: Option<i64>,
    full: Option<i64>,
    design: Option<i64>,
    rate: Option<i64>,
    cycles: Option<i64>,
}

fn supplies(root: &Path) -> Vec<Supply> {
    let mut folders: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    folders.sort();
    folders
        .iter()
        .filter_map(|folder| {
            let text = |file: &str| {
                fs::read_to_string(folder.join(file))
                    .ok()
                    .map(|text| text.trim().to_owned())
            };
            let number = |file: &str| text(file)?.parse::<i64>().ok();
            if text("type")? != "Battery"
                || text("scope").as_deref() == Some("Device")
                || number("present") == Some(0)
            {
                return None;
            }
            let (kind, rate) = if number("energy_full").is_some() {
                ("energy", "power_now")
            } else {
                ("charge", "current_now")
            };
            Some(Supply {
                status: text("status").unwrap_or_default(),
                percent: number("capacity"),
                now: number(&format!("{kind}_now")),
                full: number(&format!("{kind}_full")),
                design: number(&format!("{kind}_full_design")),
                rate: number(rate).map(i64::abs),
                cycles: number("cycle_count").filter(|&cycles| cycles > 0),
            })
        })
        .collect()
}

fn total(supplies: &[Supply], value: impl Fn(&Supply) -> Option<i64>) -> Option<i64> {
    supplies.iter().map(value).sum()
}

fn sysfs_battery(supplies: &[Supply]) -> Option<Battery> {
    let now = total(supplies, |supply| supply.now);
    let full = total(supplies, |supply| supply.full).filter(|&full| full > 0);
    let percent = match supplies {
        [] => return None,
        [only] if only.percent.is_some() => only.percent?,
        _ => match now.zip(full) {
            Some((now, full)) => (100.0 * now as f64 / full as f64).round() as i64,
            None => total(supplies, |supply| supply.percent)? / supplies.len() as i64,
        },
    }
    .clamp(0, 100) as u8;
    let any = |status: &str| supplies.iter().any(|supply| supply.status == status);
    let rate = total(supplies, |supply| supply.rate).filter(|&rate| rate > 0);
    let seconds = |amount: Option<i64>| {
        amount
            .zip(rate)
            .map(|(amount, rate)| 3_600.0 * amount.max(0) as f64 / rate as f64)
    };
    let charging = any("Charging");
    let until_full = seconds(full.zip(now).map(|(full, now)| full - now));
    Some(Battery {
        percent,
        power: power_status(
            charging || !any("Discharging"),
            charging,
            percent == 100 || supplies.iter().all(|supply| supply.status == "Full"),
            until_full.map(|seconds| (seconds / 60.0).ceil() as i64),
            seconds(now).unwrap_or(-1.0),
        ),
    })
}

fn sysfs_health(supplies: &[Supply]) -> Option<BatteryHealth> {
    supplies.iter().find_map(|supply| {
        BatteryHealth::from_readings(supply.cycles, supply.full, supply.design, None, None, None)
    })
}

pub(super) struct Watch(DBusConnection);

impl Watch {
    pub(super) fn start(events: Sender<Event>) -> Option<Self> {
        let connection = dbus::connect(BusType::System).ok()?;
        connection.add_filter(move |_, message, incoming| {
            if incoming
                && message.message_type() == DBusMessageType::Signal
                && message
                    .path()
                    .is_some_and(|path| path.starts_with(UPOWER_PATH))
            {
                let _ = events.send(Event::Battery);
            }
            Some(message.clone())
        });
        let watch = Self(connection);
        let bus = Target {
            name: "org.freedesktop.DBus",
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
        };
        dbus::call(
            &watch.0,
            &bus,
            "AddMatch",
            Some(&(UPOWER_CHANGES,).to_variant()),
            DBusCallFlags::NONE,
        )
        .ok()?;
        Some(watch)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.0.close_sync(NO_CANCEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(state: u32, percent: f64) -> VariantDict {
        let device = VariantDict::new(None);
        device.insert("Type", BATTERY_TYPE);
        device.insert("IsPresent", true);
        device.insert("PowerSupply", true);
        device.insert("Percentage", percent);
        device.insert("State", state);
        device.insert("TimeToEmpty", 0_i64);
        device.insert("TimeToFull", 0_i64);
        device
    }

    #[test]
    fn upower_states_become_the_panel_states() {
        let power = |state, percent, on_battery| {
            upower_battery(&device(state, percent), on_battery)
                .unwrap()
                .power
        };
        assert_eq!(power(1, 50.0, false), Power::Charging { minutes: None });
        assert_eq!(power(2, 50.0, true), Power::Discharging { minutes: None });
        assert_eq!(power(4, 99.0, false), Power::Charged);
        assert_eq!(power(5, 80.0, false), Power::PluggedIn);
        assert_eq!(power(5, 100.0, false), Power::Charged);
        assert_eq!(power(0, 80.0, true), Power::Discharging { minutes: None });

        let charging = device(1, 49.6);
        charging.insert("TimeToFull", 3_601_i64);
        assert_eq!(
            upower_battery(&charging, false),
            Some(Battery {
                percent: 50,
                power: Power::Charging { minutes: Some(61) }
            })
        );
    }

    #[test]
    fn a_computer_without_a_battery_reports_none() {
        let absent = device(0, 0.0);
        absent.insert("IsPresent", false);
        assert_eq!(upower_battery(&absent, false), None);
        let ups = device(4, 100.0);
        ups.insert("Type", 3_u32);
        assert_eq!(upower_battery(&ups, false), None);
        assert_eq!(upower_health(&ups), None);

        let root = tempfile::tempdir().unwrap();
        supply(root.path(), "AC", &[("type", "Mains"), ("online", "1")]);
        supply(
            root.path(),
            "mouse",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "40")],
        );
        let supplies = supplies(root.path());
        assert_eq!(sysfs_battery(&supplies), None);
        assert_eq!(sysfs_health(&supplies), None);
        assert!(super::supplies(&root.path().join("missing")).is_empty());
    }

    #[test]
    fn upower_health_leaves_out_what_the_battery_does_not_report() {
        let battery = device(2, 50.0);
        assert_eq!(upower_health(&battery), None);
        battery.insert("EnergyFull", 45.0);
        battery.insert("EnergyFullDesign", 50.0);
        battery.insert("ChargeCycles", -1_i32);
        battery.insert("Temperature", 0.0);
        let health = upower_health(&battery).unwrap();
        assert_eq!(health.max_capacity, Some(90));
        assert_eq!(health.cycle_count, None);
        assert_eq!(health.temperature, None);
        battery.insert("ChargeCycles", 120_i32);
        assert_eq!(upower_health(&battery).unwrap().cycle_count, Some(120));
    }

    fn supply(root: &Path, name: &str, files: &[(&str, &str)]) {
        let folder = root.join(name);
        fs::create_dir(&folder).unwrap();
        for (file, text) in files {
            fs::write(folder.join(file), format!("{text}\n")).unwrap();
        }
    }

    #[test]
    fn sysfs_adds_up_two_batteries_and_estimates_the_time() {
        let root = tempfile::tempdir().unwrap();
        for (name, now, status, rate) in [
            ("BAT0", "10000000", "Discharging", "10000000"),
            ("BAT1", "20000000", "Unknown", "0"),
        ] {
            supply(
                root.path(),
                name,
                &[
                    ("type", "Battery"),
                    ("present", "1"),
                    ("status", status),
                    ("capacity", "50"),
                    ("energy_now", now),
                    ("energy_full", "20000000"),
                    ("energy_full_design", "25000000"),
                    ("power_now", rate),
                    ("cycle_count", "0"),
                ],
            );
        }
        let supplies = supplies(root.path());
        assert_eq!(
            sysfs_battery(&supplies),
            Some(Battery {
                percent: 75,
                power: Power::Discharging { minutes: Some(180) }
            })
        );
        let health = sysfs_health(&supplies).unwrap();
        assert_eq!(health.max_capacity, Some(80));
        assert_eq!(health.cycle_count, None);
    }

    #[test]
    fn sysfs_reads_a_battery_that_only_reports_charge() {
        let root = tempfile::tempdir().unwrap();
        supply(
            root.path(),
            "BAT0",
            &[
                ("type", "Battery"),
                ("status", "Charging"),
                ("capacity", "60"),
                ("charge_now", "3000000"),
                ("charge_full", "5000000"),
                ("current_now", "-1000000"),
                ("cycle_count", "42"),
            ],
        );
        let supplies = supplies(root.path());
        assert_eq!(
            sysfs_battery(&supplies),
            Some(Battery {
                percent: 60,
                power: Power::Charging { minutes: Some(120) }
            })
        );
        assert_eq!(sysfs_health(&supplies).unwrap().cycle_count, Some(42));
    }
}
