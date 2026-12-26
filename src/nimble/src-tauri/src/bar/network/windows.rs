use std::time::Duration;

use ::windows::{
    Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
    Foundation::TypedEventHandler,
    Networking::{
        Connectivity::{
            ConnectionProfile, NetworkConnectivityLevel, NetworkInformation,
            NetworkStatusChangedEventHandler,
        },
        HostNameType,
    },
    Win32::{
        NetworkManagement::IpHelper::{
            ConvertInterfaceGuidToLuid, GetIfEntry2, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
            MIB_IF_ROW2,
        },
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{GUID, PCWSTR, w},
};

use super::{super::opt_in::Changed, Connection, Kind, speed::Counters};

const HARDWARE_INTERFACE: u8 = 1;

pub(super) const IDLE_EVERY: Option<Duration> = Some(Duration::from_secs(60));
pub(super) const READS_ON_TICK: bool = true;

pub(super) struct Native {
    token: Option<i64>,
    adapter: Option<GUID>,
    wifi: Option<WifiRadio>,
}

struct WifiRadio {
    radio: Radio,
    token: i64,
}

impl WifiRadio {
    fn follow(changed: Changed) -> Option<Self> {
        let radio = wifi_radio()?;
        let token = radio
            .StateChanged(&TypedEventHandler::new(move |_, _| {
                changed.notify();
                Ok(())
            }))
            .ok()?;
        Some(Self { radio, token })
    }
}

impl Drop for WifiRadio {
    fn drop(&mut self) {
        let _ = self.radio.RemoveStateChanged(self.token);
    }
}

fn wifi_radio() -> Option<Radio> {
    Radio::GetRadiosAsync()
        .ok()?
        .join()
        .ok()?
        .into_iter()
        .find(|radio| radio.Kind() == Ok(RadioKind::WiFi))
}

pub(super) fn set_wifi_on(on: bool) -> bool {
    let set = || -> ::windows::core::Result<bool> {
        let Some(radio) = wifi_radio() else {
            return Ok(false);
        };
        if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
            return Ok(false);
        }
        let state = if on { RadioState::On } else { RadioState::Off };
        Ok(radio.SetStateAsync(state)?.join()? == RadioAccessStatus::Allowed)
    };
    set().unwrap_or(false)
}

impl Native {
    pub fn start(changed: Changed) -> Self {
        let wifi = WifiRadio::follow(changed.clone());
        let handler = NetworkStatusChangedEventHandler::new(move |_| {
            changed.notify();
            Ok(())
        });
        Self {
            token: NetworkInformation::NetworkStatusChanged(&handler).ok(),
            adapter: None,
            wifi,
        }
    }

    pub fn connection(&mut self) -> Option<Connection> {
        self.adapter = None;
        let profile = match NetworkInformation::GetInternetConnectionProfile() {
            Ok(profile) => profile,
            Err(error) if error.code().is_ok() => match local_profile()? {
                Some(profile) => profile,
                None => return Some(Connection::offline()),
            },
            Err(_) => return None,
        };
        let adapter = profile.NetworkAdapter().ok()?;
        self.adapter = adapter.NetworkAdapterId().ok();
        let kind = kind(adapter.IanaInterfaceType().ok()?);
        Some(Connection {
            kind,
            name: profile
                .ProfileName()
                .ok()
                .map(|name| name.to_string_lossy())
                .filter(|name| !name.is_empty()),
            strength: (kind == Kind::Wifi).then(|| signal(&profile)).flatten(),
            address: self.adapter.and_then(address),
            name_access: None,
        })
    }

    pub fn wifi_on(&mut self) -> Option<bool> {
        let state = self.wifi.as_ref()?.radio.State().ok()?;
        match state {
            RadioState::On => Some(true),
            RadioState::Off => Some(false),
            _ => None,
        }
    }

    pub fn counters(&mut self) -> Option<Counters> {
        let adapter = self.adapter?;
        let row = interface_row(&adapter)?;
        Some(Counters {
            interface: format!("{adapter:?}"),
            received: row.InOctets,
            sent: row.OutOctets,
            wraps_at: None,
        })
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        if let Some(token) = self.token {
            let _ = NetworkInformation::RemoveNetworkStatusChanged(token);
        }
    }
}

fn interface_row(adapter: &GUID) -> Option<MIB_IF_ROW2> {
    let mut row = MIB_IF_ROW2::default();
    unsafe { ConvertInterfaceGuidToLuid(adapter, &mut row.InterfaceLuid) }
        .ok()
        .ok()?;
    unsafe { GetIfEntry2(&mut row) }.ok().ok()?;
    Some(row)
}

fn local_profile() -> Option<Option<ConnectionProfile>> {
    let mut profiles: Vec<_> = NetworkInformation::GetConnectionProfiles()
        .ok()?
        .into_iter()
        .collect();
    let links: Vec<_> = profiles.iter().map(link).collect();
    Some(best_link(&links).map(|index| profiles.swap_remove(index)))
}

struct Link {
    level: NetworkConnectivityLevel,
    kind: Kind,
    hardware: bool,
}

fn link(profile: &ConnectionProfile) -> Option<Link> {
    let level = profile.GetNetworkConnectivityLevel().ok()?;
    let adapter = profile.NetworkAdapter().ok()?;
    let row = adapter
        .NetworkAdapterId()
        .ok()
        .and_then(|id| interface_row(&id));
    Some(Link {
        level,
        kind: kind(adapter.IanaInterfaceType().ok()?),
        hardware: row
            .is_none_or(|row| row.InterfaceAndOperStatusFlags._bitfield & HARDWARE_INTERFACE != 0),
    })
}

fn best_link(links: &[Option<Link>]) -> Option<usize> {
    let mut best: Option<(i32, usize)> = None;
    for (index, link) in links.iter().enumerate() {
        let Some(link) = link else { continue };
        let physical = matches!(link.kind, Kind::Wifi | Kind::Wired) && link.hardware;
        if link.level != NetworkConnectivityLevel::None
            && physical
            && best.is_none_or(|(level, _)| link.level.0 > level)
        {
            best = Some((link.level.0, index));
        }
    }
    best.map(|(_, index)| index)
}

fn kind(interface_type: u32) -> Kind {
    match interface_type {
        IF_TYPE_IEEE80211 => Kind::Wifi,
        IF_TYPE_ETHERNET_CSMACD => Kind::Wired,
        _ => Kind::Other,
    }
}

fn signal(profile: &ConnectionProfile) -> Option<u8> {
    let bars = profile.GetSignalBars().ok()?.Value().ok()?;
    Some(bars.clamp(1, 4))
}

fn address(adapter: GUID) -> Option<String> {
    let names = NetworkInformation::GetHostNames().ok()?;
    let mut ipv6 = None;
    for name in names {
        let here = name
            .IPInformation()
            .and_then(|information| information.NetworkAdapter())
            .and_then(|found| found.NetworkAdapterId())
            .is_ok_and(|id| id == adapter);
        if !here {
            continue;
        }
        let (Ok(kind), Ok(address)) = (name.Type(), name.CanonicalName()) else {
            continue;
        };
        let address = address.to_string_lossy();
        match kind {
            HostNameType::Ipv4 if !address.starts_with("169.254.") => return Some(address),
            HostNameType::Ipv6 if !address.to_ascii_lowercase().starts_with("fe80") => {
                ipv6.get_or_insert(address);
            }
            _ => {}
        }
    }
    ipv6
}

pub(super) fn open_settings(wifi: bool) -> Result<(), String> {
    let page = if wifi {
        w!("ms-settings:network-wifi")
    } else {
        w!("ms-settings:network")
    };
    let com_initialized =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let instance = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            page,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if com_initialized {
        unsafe { CoUninitialize() };
    }
    if instance.0.addr() > 32 {
        Ok(())
    } else {
        Err("Could not open network settings.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connected_network_without_internet_is_not_offline() {
        let link = |level, kind, hardware| {
            Some(Link {
                level,
                kind,
                hardware,
            })
        };
        let unplugged = || link(NetworkConnectivityLevel::None, Kind::Wired, true);
        let virtual_switch = || link(NetworkConnectivityLevel::LocalAccess, Kind::Wired, false);
        let local = || link(NetworkConnectivityLevel::LocalAccess, Kind::Wired, true);
        let sign_in = || {
            link(
                NetworkConnectivityLevel::ConstrainedInternetAccess,
                Kind::Wifi,
                true,
            )
        };
        assert_eq!(
            best_link(&[unplugged(), virtual_switch(), None, local()]),
            Some(3)
        );
        assert_eq!(best_link(&[local(), sign_in()]), Some(1));
        assert_eq!(best_link(&[unplugged(), virtual_switch()]), None);
    }

    #[test]
    fn tells_wifi_wired_and_other_adapters_apart() {
        assert_eq!(
            [71, 6, 243, 53].map(kind),
            [Kind::Wifi, Kind::Wired, Kind::Other, Kind::Other]
        );
    }
}
