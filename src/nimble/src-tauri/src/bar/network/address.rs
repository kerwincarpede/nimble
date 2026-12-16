use std::{
    ffi::CStr,
    net::{Ipv4Addr, Ipv6Addr},
};

pub(super) fn addresses() -> Vec<(String, std::net::IpAddr)> {
    let mut first = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut next = first;
    while let Some(entry) = unsafe { next.as_ref() } {
        next = entry.ifa_next;
        let Some(address) = (unsafe { entry.ifa_addr.as_ref() }) else {
            continue;
        };
        let ip = match i32::from(address.sa_family) {
            libc::AF_INET => {
                let address =
                    unsafe { entry.ifa_addr.cast::<libc::sockaddr_in>().read_unaligned() };
                Ipv4Addr::from(address.sin_addr.s_addr.to_ne_bytes()).into()
            }
            libc::AF_INET6 => {
                let address =
                    unsafe { entry.ifa_addr.cast::<libc::sockaddr_in6>().read_unaligned() };
                Ipv6Addr::from(address.sin6_addr.s6_addr).into()
            }
            _ => continue,
        };
        let name = unsafe { CStr::from_ptr(entry.ifa_name) };
        found.push((name.to_string_lossy().into_owned(), ip));
    }
    unsafe { libc::freeifaddrs(first) };
    found
}

pub(super) fn address_of(
    interface: &str,
    addresses: &[(String, std::net::IpAddr)],
) -> Option<String> {
    let usable = || {
        addresses
            .iter()
            .filter(|(name, _)| name == interface)
            .map(|(_, address)| address)
    };
    usable()
        .find(|address| matches!(address, std::net::IpAddr::V4(ip) if !ip.is_link_local()))
        .or_else(|| {
            usable().find(
                |address| matches!(address, std::net::IpAddr::V6(ip) if !ip.is_unicast_link_local()),
            )
        })
        .map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_ipv4_and_leaves_out_addresses_that_reach_nothing() {
        let list: Vec<(String, std::net::IpAddr)> = [
            ("en0", "fe80::1"),
            ("en0", "2001:db8::7"),
            ("en0", "192.168.1.20"),
            ("en5", "169.254.3.4"),
            ("en5", "2001:db8::9"),
            ("en7", "fe80::2"),
        ]
        .map(|(name, ip)| (name.to_owned(), ip.parse().unwrap()))
        .to_vec();
        assert_eq!(address_of("en0", &list).as_deref(), Some("192.168.1.20"));
        assert_eq!(address_of("en5", &list).as_deref(), Some("2001:db8::9"));
        assert_eq!(address_of("en7", &list), None);
        assert_eq!(address_of("en9", &list), None);
    }

    #[test]
    fn reads_the_loopback_address_of_this_computer() {
        assert!(addresses().iter().any(|(_, ip)| ip.is_loopback()));
    }
}
