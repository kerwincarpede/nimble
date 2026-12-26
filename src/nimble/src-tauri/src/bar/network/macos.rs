mod location;
mod store;
mod wifi;

use std::{net::IpAddr, time::Duration};

use objc2::rc::autoreleasepool;

use super::{
    super::opt_in::Changed,
    Connection, Kind,
    address::{address_of, addresses},
    speed::Counters,
};
use crate::runtime::{
    action::{Platform, Target},
    executor::{Launcher, SystemLauncher, opener},
};

pub(super) use location::ask as ask_for_location;
pub(super) use wifi::set_power as set_wifi_on;

pub(super) const IDLE_EVERY: Option<Duration> = None;
pub(super) const READS_ON_TICK: bool = true;

pub(super) struct Native {
    store: Option<store::Store>,
    wifi: Option<wifi::Client>,
    interface: Option<String>,
}

impl Native {
    pub fn start(changed: Changed) -> Self {
        autoreleasepool(|_| Self {
            store: store::Store::start(changed.clone()),
            wifi: wifi::Client::start(changed),
            interface: None,
        })
    }

    pub fn connection(&mut self) -> Option<Connection> {
        autoreleasepool(|_| self.read())
    }

    fn read(&mut self) -> Option<Connection> {
        self.interface = None;
        let store = self.store.as_ref()?;
        let Some(primary) = store.primary_interface() else {
            return Some(Connection::offline());
        };
        let addresses = addresses();
        let interface = if is_tunnel(&primary) {
            beneath(&store.ranked_interfaces(), &addresses).unwrap_or(primary)
        } else {
            primary
        };
        let signal = self
            .wifi
            .as_ref()
            .and_then(|client| client.signal(&interface));
        let address = address_of(&interface, &addresses);
        let connection = match signal {
            Some(signal) => Connection {
                kind: Kind::Wifi,
                name_access: location::name_access(signal.name.is_some()),
                name: signal.name,
                strength: signal.rssi.and_then(bars),
                address,
            },
            None => Connection {
                kind: if interface.starts_with("en") || interface.starts_with("bridge") {
                    Kind::Wired
                } else {
                    Kind::Other
                },
                name: store::display_name(&interface),
                strength: None,
                address,
                name_access: None,
            },
        };
        self.interface = Some(interface);
        Some(connection)
    }

    pub fn wifi_on(&mut self) -> Option<bool> {
        autoreleasepool(|_| self.wifi.as_ref()?.power())
    }

    pub fn counters(&mut self) -> Option<Counters> {
        counters(self.interface.as_deref()?)
    }
}

fn is_tunnel(interface: &str) -> bool {
    ["utun", "ipsec", "ppp", "tun", "tap", "feth"]
        .iter()
        .any(|prefix| interface.starts_with(prefix))
}

fn beneath(ranked: &[String], addresses: &[(String, IpAddr)]) -> Option<String> {
    let connected = |name: &&String| {
        (name.starts_with("en") || name.starts_with("bridge"))
            && address_of(name, addresses).is_some()
    };
    ranked
        .iter()
        .find(connected)
        .or_else(|| {
            addresses
                .iter()
                .map(|(name, _)| name)
                .filter(|name| name.starts_with("en"))
                .filter(connected)
                .min()
        })
        .cloned()
}

fn bars(rssi: isize) -> Option<u8> {
    match rssi {
        0.. => None,
        -55..0 => Some(4),
        -67..-55 => Some(3),
        -75..-67 => Some(2),
        _ => Some(1),
    }
}

fn counters(interface: &str) -> Option<Counters> {
    let name = std::ffi::CString::new(interface).ok()?;
    let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
    if index == 0 {
        return None;
    }
    let mut query = [
        libc::CTL_NET,
        libc::PF_ROUTE,
        0,
        0,
        libc::NET_RT_IFLIST2,
        i32::try_from(index).ok()?,
    ];
    let mut length = 0;
    let mut read = |buffer: *mut libc::c_void, length: &mut usize| unsafe {
        libc::sysctl(
            query.as_mut_ptr(),
            query.len() as libc::c_uint,
            buffer,
            length,
            std::ptr::null_mut(),
            0,
        ) == 0
    };
    if !read(std::ptr::null_mut(), &mut length) {
        return None;
    }
    let mut buffer = vec![0_u8; length];
    if !read(buffer.as_mut_ptr().cast(), &mut length) || length < size_of::<libc::if_msghdr2>() {
        return None;
    }
    let message = unsafe { buffer.as_ptr().cast::<libc::if_msghdr2>().read_unaligned() };
    if i32::from(message.ifm_type) != libc::RTM_IFINFO2 {
        return None;
    }
    let data = message.ifm_data;
    Some(Counters {
        interface: interface.to_owned(),
        received: data.ifi_ibytes,
        sent: data.ifi_obytes,
        wraps_at: Some(1 << 32),
    })
}

pub(super) fn open_settings(wifi: bool) -> Result<(), String> {
    let page = if wifi {
        "com.apple.wifi-settings-extension"
    } else {
        "com.apple.Network-Settings.extension"
    };
    let target = Target::Url {
        url: format!("x-apple.systempreferences:{page}"),
    };
    let (program, args) =
        opener(Platform::Macos, &target).ok_or("Could not open network settings.")?;
    SystemLauncher.spawn_detached(&program, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vpn_shows_the_connection_it_runs_over() {
        assert!(is_tunnel("utun4"));
        assert!(!is_tunnel("en5"));
        let addresses: Vec<(String, IpAddr)> = [
            ("lo0", "127.0.0.1"),
            ("en0", "192.168.1.20"),
            ("en3", "169.254.3.4"),
            ("en3", "fe80::1"),
            ("en5", "10.0.0.4"),
            ("utun4", "10.8.0.2"),
        ]
        .map(|(name, ip)| (name.to_owned(), ip.parse().unwrap()))
        .to_vec();
        let beneath = |ranked: &[&str]| {
            let ranked: Vec<String> = ranked.iter().map(ToString::to_string).collect();
            beneath(&ranked, &addresses)
        };
        assert_eq!(
            beneath(&["utun4", "en3", "en5", "en0"]).as_deref(),
            Some("en5"),
            "the system's order wins, past an address that reaches nothing"
        );
        assert_eq!(beneath(&[]).as_deref(), Some("en0"));
        assert_eq!(super::beneath(&[], &addresses[2..4]), None);
    }

    #[test]
    fn signal_becomes_four_bars_and_none_without_a_reading() {
        assert_eq!(
            [0, -40, -55, -60, -70, -90].map(bars),
            [None, Some(4), Some(4), Some(3), Some(2), Some(1)]
        );
    }

    #[test]
    fn reads_the_counters_of_this_mac() {
        assert!(counters("lo0").is_some());
        assert!(counters("missing0").is_none());
    }
}
