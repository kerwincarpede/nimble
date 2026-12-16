mod location;
mod store;
mod wifi;

use std::time::Duration;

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
        let Some(primary) = self.store.as_ref()?.primary_interface() else {
            return Some(Connection::offline());
        };
        let addresses = addresses();
        let interface = beneath(
            &primary,
            addresses
                .iter()
                .filter(|(_, ip)| !ip.is_ipv6())
                .map(|(name, _)| name.as_str()),
        )
        .to_owned();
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

    pub fn counters(&mut self) -> Option<Counters> {
        counters(self.interface.as_deref()?)
    }
}

fn beneath<'a>(primary: &'a str, connected: impl Iterator<Item = &'a str>) -> &'a str {
    let tunnel = ["utun", "ipsec", "ppp", "tun", "tap", "feth"]
        .iter()
        .any(|prefix| primary.starts_with(prefix));
    if !tunnel {
        return primary;
    }
    connected
        .filter(|name| name.starts_with("en"))
        .min()
        .unwrap_or(primary)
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
        let connected = ["lo0", "en5", "en0", "utun4"];
        let beneath = |primary| beneath(primary, connected.into_iter());
        assert_eq!(beneath("en5"), "en5");
        assert_eq!(beneath("utun4"), "en0");
        assert_eq!(super::beneath("utun4", ["lo0"].into_iter()), "utun4");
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
