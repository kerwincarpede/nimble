use std::time::{Duration, Instant};

use ::windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_ContainerId,
        Media::{
            Audio::{
                DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED, IDeviceTopology,
                IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eAll,
            },
            KernelStreaming::{
                IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0,
                KSPROPERTY_ONESHOT_DISCONNECT, KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_GET,
                KSPROPSETID_BtAudio,
            },
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ},
            Variant::VT_CLSID,
        },
    },
    core::{GUID, PCWSTR, PWSTR, Result as WinResult},
};

use super::join_com;

const SETTLES_WITHIN: Duration = Duration::from_secs(15);
const CHECK_EVERY: Duration = Duration::from_millis(250);

struct Endpoint {
    container: GUID,
    adapter: PWSTR,
    active: bool,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.adapter.0.cast_const().cast())) };
    }
}

fn enumerator() -> WinResult<IMMDeviceEnumerator> {
    join_com();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn endpoints(enumerator: &IMMDeviceEnumerator) -> WinResult<Vec<Endpoint>> {
    let states = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0);
    let devices = unsafe { enumerator.EnumAudioEndpoints(eAll, states) }?;
    let count = unsafe { devices.GetCount() }?;
    Ok((0..count)
        .filter_map(|index| endpoint(&unsafe { devices.Item(index) }.ok()?))
        .collect())
}

fn endpoint(device: &IMMDevice) -> Option<Endpoint> {
    let container = container(device)?;
    let active = unsafe { device.GetState() }.ok()? == DEVICE_STATE_ACTIVE;
    let topology: IDeviceTopology = unsafe { device.Activate(CLSCTX_ALL, None) }.ok()?;
    let adapter = unsafe { topology.GetConnector(0).ok()?.GetDeviceIdConnectedTo() }.ok()?;
    let endpoint = Endpoint {
        container,
        adapter,
        active,
    };
    let path = unsafe { adapter.to_string() }.ok()?;
    is_bluetooth(&path).then_some(endpoint)
}

fn container(device: &IMMDevice) -> Option<GUID> {
    let value = unsafe {
        device
            .OpenPropertyStore(STGM_READ)
            .ok()?
            .GetValue(&PKEY_Device_ContainerId)
            .ok()?
    };
    unsafe {
        let value = &value.Anonymous.Anonymous;
        (value.vt == VT_CLSID)
            .then(|| value.Anonymous.puuid.as_ref().copied())
            .flatten()
    }
}

fn is_bluetooth(adapter: &str) -> bool {
    adapter.to_ascii_lowercase().contains(r"\\?\bth")
}

pub(super) fn containers() -> Vec<GUID> {
    enumerator()
        .and_then(|enumerator| endpoints(&enumerator))
        .unwrap_or_default()
        .iter()
        .map(|endpoint| endpoint.container)
        .collect()
}

pub(super) fn id(container: GUID) -> String {
    format!("{container:?}")
}

fn request(enumerator: &IMMDeviceEnumerator, endpoint: &Endpoint, connected: bool) -> bool {
    let switch = if connected {
        KSPROPERTY_ONESHOT_RECONNECT
    } else {
        KSPROPERTY_ONESHOT_DISCONNECT
    };
    let property = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 {
                Set: KSPROPSETID_BtAudio,
                Id: switch.0 as u32,
                Flags: KSPROPERTY_TYPE_GET,
            },
        },
    };
    let sent = || unsafe {
        let control: IKsControl = enumerator
            .GetDevice(PCWSTR(endpoint.adapter.0))?
            .Activate(CLSCTX_ALL, None)?;
        let mut returned = 0;
        control.KsProperty(
            &property,
            size_of::<KSIDENTIFIER>() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
        )
    };
    sent().is_ok()
}

pub(in super::super) fn set_connected(device: &str, connected: bool) -> bool {
    let Ok(enumerator) = enumerator() else {
        return false;
    };
    let ours = || -> Vec<Endpoint> {
        endpoints(&enumerator)
            .unwrap_or_default()
            .into_iter()
            .filter(|endpoint| id(endpoint.container) == device)
            .collect()
    };
    let accepted = ours()
        .iter()
        .filter(|endpoint| request(&enumerator, endpoint, connected))
        .count();
    if accepted == 0 {
        return false;
    }
    let until = Instant::now() + SETTLES_WITHIN;
    loop {
        if ours().iter().any(|endpoint| endpoint.active) == connected {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(CHECK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bluetooth_audio_offers_connect() {
        assert!(is_bluetooth(
            r"{2}.\\?\bthenum#{0000110b-0000-1000-8000-00805f9b34fb}_vid#7&1"
        ));
        assert!(is_bluetooth(r"{2}.\\?\BTHHFENUM#BthHFPAudio#8"));
        assert!(!is_bluetooth(r"{2}.\\?\hdaudio#func_01&ven_10ec"));
        assert!(!is_bluetooth(r"{2}.\\?\usb#vid_046d"));
    }

    #[test]
    fn a_device_that_is_not_there_cannot_be_switched() {
        assert!(!set_connected("missing", true));
    }
}
