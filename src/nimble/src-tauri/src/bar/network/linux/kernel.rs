use std::{
    fs,
    io::Read as _,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::net::UnixStream,
    },
    path::Path,
};

use super::{
    super::{
        Connection, Kind,
        address::{address_of, addresses},
        speed::Counters,
    },
    Changed, Found,
};

const INTERFACES: &str = "/sys/class/net";
const ROUTE_UP: u32 = 1;
const ETHERNET: &str = "1";
const GROUPS: i32 = libc::RTMGRP_LINK
    | libc::RTMGRP_IPV4_IFADDR
    | libc::RTMGRP_IPV4_ROUTE
    | libc::RTMGRP_IPV6_IFADDR
    | libc::RTMGRP_IPV6_ROUTE;

pub(super) fn connection() -> Option<Found> {
    let read = |path| fs::read_to_string(path).unwrap_or_default();
    let interface = default_interface(&read("/proc/net/route"), &read("/proc/net/ipv6_route"))?;
    Some(Found {
        connection: Connection {
            kind: kind(Path::new(INTERFACES), &interface),
            name: None,
            strength: None,
            address: address_of(&interface, &addresses()),
            name_access: None,
        },
        interface,
    })
}

fn default_interface(ipv4: &str, ipv6: &str) -> Option<String> {
    default_ipv4(ipv4).or_else(|| default_ipv6(ipv6))
}

fn default_ipv4(routes: &str) -> Option<String> {
    routes
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [
                interface,
                "00000000",
                _,
                flags,
                _,
                _,
                metric,
                "00000000",
                ..,
            ] = fields[..]
            else {
                return None;
            };
            let up = u32::from_str_radix(flags, 16).ok()? & ROUTE_UP != 0;
            up.then_some((metric.parse::<u32>().ok()?, interface))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, interface)| interface.to_owned())
}

fn default_ipv6(routes: &str) -> Option<String> {
    const ANY: &str = "00000000000000000000000000000000";
    routes
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [ANY, "00", _, _, _, metric, _, _, flags, interface] = fields[..] else {
                return None;
            };
            let up = u32::from_str_radix(flags, 16).ok()? & ROUTE_UP != 0;
            (up && interface != "lo").then_some((u32::from_str_radix(metric, 16).ok()?, interface))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, interface)| interface.to_owned())
}

fn kind(interfaces: &Path, interface: &str) -> Kind {
    let folder = interfaces.join(interface);
    if folder.join("wireless").exists() || folder.join("phy80211").exists() {
        return Kind::Wifi;
    }
    match fs::read_to_string(folder.join("type")) {
        Ok(kind) if kind.trim() == ETHERNET => Kind::Wired,
        _ => Kind::Other,
    }
}

pub(super) fn counters(interface: &str) -> Option<Counters> {
    let read = |name: &str| {
        fs::read_to_string(
            Path::new(INTERFACES)
                .join(interface)
                .join("statistics")
                .join(name),
        )
        .ok()?
        .trim()
        .parse()
        .ok()
    };
    Some(Counters {
        interface: interface.to_owned(),
        received: read("rx_bytes")?,
        sent: read("tx_bytes")?,
        wraps_at: None,
    })
}

pub(super) struct Watch(#[allow(dead_code)] UnixStream);

impl Watch {
    pub fn start(changed: Changed) -> Option<Self> {
        let socket = subscribe()?;
        let (keep, stop) = UnixStream::pair().ok()?;
        std::thread::Builder::new()
            .name("bar-network-events".into())
            .spawn(move || listen(socket, stop, &changed))
            .ok()?;
        Some(Self(keep))
    }
}

fn subscribe() -> Option<OwnedFd> {
    let socket = unsafe {
        libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_RAW | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            libc::NETLINK_ROUTE,
        )
    };
    if socket < 0 {
        return None;
    }
    let socket = unsafe { OwnedFd::from_raw_fd(socket) };
    let mut address: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    address.nl_family = libc::AF_NETLINK as libc::sa_family_t;
    address.nl_groups = GROUPS as u32;
    let bound = unsafe {
        libc::bind(
            socket.as_raw_fd(),
            std::ptr::from_ref(&address).cast(),
            size_of::<libc::sockaddr_nl>() as libc::socklen_t,
        )
    };
    (bound == 0).then_some(socket)
}

fn listen(socket: OwnedFd, stop: UnixStream, changed: &Changed) {
    let mut events = fs::File::from(socket);
    let mut buffer = [0; 8192];
    let watched = |fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        let mut ready = [watched(events.as_raw_fd()), watched(stop.as_raw_fd())];
        let polled = unsafe { libc::poll(ready.as_mut_ptr(), 2, -1) };
        if polled < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if ready[1].revents != 0 {
            return;
        }
        loop {
            match events.read(&mut buffer) {
                Ok(0) => return,
                Ok(_) => {}
                Err(error) if error.raw_os_error() == Some(libc::ENOBUFS) => {}
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
        changed.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n";

    #[test]
    fn the_default_route_with_the_lowest_metric_is_the_connection() {
        let routes = format!(
            "{HEADER}wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
             eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
             docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n"
        );
        assert_eq!(default_interface(&routes, "").as_deref(), Some("eth0"));
        let local =
            format!("{HEADER}docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n");
        assert_eq!(default_interface(&local, ""), None);
    }

    #[test]
    fn an_ipv6_only_connection_counts_and_the_unreachable_route_does_not() {
        let any = "0".repeat(32);
        let routes = format!(
            "{any} 00 {any} 00 fe800000000000000000000000000001 00000400 00000001 00000000 00000003 wlan0\n\
             {any} 00 {any} 00 {any} ffffffff 00000001 00000000 00200200 lo\n"
        );
        assert_eq!(default_interface(HEADER, &routes).as_deref(), Some("wlan0"));
        let unreachable = routes.lines().last().unwrap();
        assert_eq!(default_interface(HEADER, unreachable), None);
    }

    #[test]
    fn tells_wifi_wired_and_other_interfaces_apart() {
        let folder = tempfile::tempdir().unwrap();
        for (name, kind) in [("wlan0", "1"), ("eth0", "1"), ("tun0", "65534")] {
            fs::create_dir(folder.path().join(name)).unwrap();
            fs::write(folder.path().join(name).join("type"), format!("{kind}\n")).unwrap();
        }
        fs::create_dir(folder.path().join("wlan0/wireless")).unwrap();
        assert_eq!(kind(folder.path(), "wlan0"), Kind::Wifi);
        assert_eq!(kind(folder.path(), "eth0"), Kind::Wired);
        assert_eq!(kind(folder.path(), "tun0"), Kind::Other);
    }
}
