use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::{Mutex, Once, mpsc::Sender},
};

use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::PROPERTYKEY,
        Media::Audio::{
            AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole,
            Endpoints::{
                IAudioEndpointVolume, IAudioEndpointVolumeCallback,
                IAudioEndpointVolumeCallback_Impl,
            },
            IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
            MMDeviceEnumerator, eConsole, eMultimedia, eRender,
        },
        System::Com::{
            CLSCTX_ALL, CoCreateInstance, CoIncrementMTAUsage, CoTaskMemFree, STGM_READ,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{
        GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Result as WinResult,
        implement, w,
    },
};

use super::super::{
    desktop::Event,
    reading::DeviceError,
    reading_types::{Audio, OutputChoice},
};

const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
const SHELL_SUCCESS: isize = 32;

#[repr(C)]
struct PolicyConfigVtable {
    _unknown: IUnknown_Vtbl,
    _format_and_property_methods: [usize; 10],
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
}

fn enumerator() -> Option<IMMDeviceEnumerator> {
    static COM: Once = Once::new();
    COM.call_once(|| {
        let _ = unsafe { CoIncrementMTAUsage() };
    });
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()
}

fn default_device(enumerator: &IMMDeviceEnumerator) -> Option<IMMDevice> {
    unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()
}

fn endpoint_id(device: &IMMDevice) -> Option<String> {
    unsafe {
        let id = device.GetId().ok()?;
        let text = id.to_string().ok();
        CoTaskMemFree(Some(id.0.cast_const().cast()));
        text
    }
}

fn name(device: &IMMDevice) -> Option<String> {
    let value = unsafe {
        device
            .OpenPropertyStore(STGM_READ)
            .ok()?
            .GetValue(&PKEY_Device_FriendlyName)
            .ok()?
    };
    Some(value.to_string()).filter(|name| !name.is_empty())
}

fn number_for(endpoint: &str) -> u32 {
    static KNOWN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap();
    let index = known
        .iter()
        .position(|id| id == endpoint)
        .unwrap_or_else(|| {
            known.push(endpoint.to_owned());
            known.len() - 1
        });
    index as u32 + 1
}

pub(in crate::bar::device) struct Output {
    id: u32,
    device: IMMDevice,
}

impl Output {
    pub(in crate::bar::device) fn current() -> Option<Self> {
        let device = default_device(&enumerator()?)?;
        Some(Self {
            id: number_for(&endpoint_id(&device)?),
            device,
        })
    }

    pub(in crate::bar::device) fn id(&self) -> u32 {
        self.id
    }

    fn control(&self) -> Option<IAudioEndpointVolume> {
        unsafe { self.device.Activate(CLSCTX_ALL, None) }.ok()
    }

    pub(in crate::bar::device) fn read(&self) -> Audio {
        let control = self.control();
        let volume = control
            .as_ref()
            .and_then(|control| unsafe { control.GetMasterVolumeLevelScalar() }.ok())
            .filter(|volume| volume.is_finite())
            .map(|volume| (volume.clamp(0.0, 1.0) * 100.0).round() as u8);
        let muted = control
            .as_ref()
            .and_then(|control| unsafe { control.GetMute() }.ok())
            .map(|muted| muted.as_bool());
        Audio {
            output_id: self.id,
            name: name(&self.device),
            volume,
            volume_settable: volume.is_some(),
            muted,
            mute_settable: muted.is_some(),
        }
    }

    pub(in crate::bar::device) fn set_volume(&self, scalar: f32) -> Result<(), DeviceError> {
        self.write("volume", |control| unsafe {
            control.SetMasterVolumeLevelScalar(scalar, null())
        })
    }

    pub(in crate::bar::device) fn set_muted(&self, muted: bool) -> Result<(), DeviceError> {
        self.write("mute", |control| unsafe { control.SetMute(muted, null()) })
    }

    fn write(
        &self,
        name: &'static str,
        change: impl FnOnce(&IAudioEndpointVolume) -> WinResult<()>,
    ) -> Result<(), DeviceError> {
        let control = self.control().ok_or(DeviceError::NoControl(name))?;
        change(&control).map_err(|_| DeviceError::WriteFailed(name))
    }
}

fn active_devices() -> Option<Vec<(String, IMMDevice)>> {
    let enumerator = enumerator()?;
    unsafe {
        let devices = enumerator
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .ok()?;
        Some(
            (0..devices.GetCount().ok()?)
                .filter_map(|index| {
                    let device = devices.Item(index).ok()?;
                    Some((endpoint_id(&device)?, device))
                })
                .collect(),
        )
    }
}

pub(in crate::bar::device) fn outputs() -> Vec<OutputChoice> {
    active_devices()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(endpoint, device)| {
            Some(OutputChoice {
                id: number_for(&endpoint),
                name: name(&device)?,
            })
        })
        .collect()
}

pub(in crate::bar::device) fn choose_output(id: u32) -> Result<(), DeviceError> {
    let (endpoint, _) = active_devices()
        .unwrap_or_default()
        .into_iter()
        .find(|(endpoint, _)| number_for(endpoint) == id)
        .ok_or(DeviceError::OutputGone)?;
    change_or_open_settings(
        || set_default_endpoint(&HSTRING::from(endpoint)).is_ok(),
        open_sound_settings,
    )
}

fn change_or_open_settings(
    change: impl FnOnce() -> bool,
    open_settings: impl FnOnce() -> bool,
) -> Result<(), DeviceError> {
    if change() || open_settings() {
        Ok(())
    } else {
        Err(DeviceError::WriteFailed("output"))
    }
}

fn set_default_endpoint(endpoint: &HSTRING) -> WinResult<()> {
    unsafe {
        let client: IUnknown = CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
        let mut policy = null_mut();
        client.query(&POLICY_CONFIG, &mut policy).ok()?;
        let policy = IUnknown::from_raw(policy);
        let vtable = *policy.as_raw().cast::<*const PolicyConfigVtable>();
        for role in [eConsole, eMultimedia] {
            ((*vtable).set_default_endpoint)(policy.as_raw(), PCWSTR(endpoint.as_ptr()), role)
                .ok()?;
        }
    }
    Ok(())
}

fn open_sound_settings() -> bool {
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:sound"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    result.0 as isize > SHELL_SUCCESS
}

#[implement(IMMNotificationClient)]
struct DeviceEvents(Sender<Event>);

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> WinResult<()> {
        let _ = self.0.send(Event::Audio);
        let _ = self.0.send(Event::Outputs);
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> WinResult<()> {
        let _ = self.0.send(Event::Outputs);
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> WinResult<()> {
        let _ = self.0.send(Event::Outputs);
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> WinResult<()> {
        let _ = self.0.send(Event::Audio);
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, key: &PROPERTYKEY) -> WinResult<()> {
        if *key == PKEY_Device_FriendlyName {
            let _ = self.0.send(Event::Audio);
        }
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEvents(Sender<Event>);

impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> WinResult<()> {
        let _ = self.0.send(Event::Audio);
        Ok(())
    }
}

struct Followed {
    endpoint: String,
    control: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Drop for Followed {
    fn drop(&mut self) {
        let _ = unsafe { self.control.UnregisterControlChangeNotify(&self.callback) };
    }
}

pub(super) struct Watch {
    enumerator: IMMDeviceEnumerator,
    devices: IMMNotificationClient,
    events: Sender<Event>,
    output: Option<Followed>,
}

impl Watch {
    pub(super) fn start(events: Sender<Event>) -> Option<Self> {
        let enumerator = enumerator()?;
        let devices: IMMNotificationClient = DeviceEvents(events.clone()).into();
        unsafe { enumerator.RegisterEndpointNotificationCallback(&devices) }.ok()?;
        let mut watch = Self {
            enumerator,
            devices,
            events,
            output: None,
        };
        watch.follow_output();
        Some(watch)
    }

    pub(super) fn follow_output(&mut self) {
        let device = default_device(&self.enumerator);
        let endpoint = device.as_ref().and_then(endpoint_id);
        if self.output.as_ref().map(|output| &output.endpoint) == endpoint.as_ref() {
            return;
        }
        self.output = None;
        if let (Some(device), Some(endpoint)) = (device, endpoint) {
            self.output = follow(&device, endpoint, &self.events);
        }
    }
}

fn follow(device: &IMMDevice, endpoint: String, events: &Sender<Event>) -> Option<Followed> {
    unsafe {
        let control: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let callback: IAudioEndpointVolumeCallback = VolumeEvents(events.clone()).into();
        control.RegisterControlChangeNotify(&callback).ok()?;
        Some(Followed {
            endpoint,
            control,
            callback,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.devices)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_sound_settings_only_when_windows_refuses_the_change() {
        assert_eq!(change_or_open_settings(|| true, || unreachable!()), Ok(()));
        assert_eq!(change_or_open_settings(|| false, || true), Ok(()));
        assert_eq!(
            change_or_open_settings(|| false, || false),
            Err(DeviceError::WriteFailed("output"))
        );
    }

    #[test]
    fn an_output_keeps_its_number() {
        let first = number_for("test-endpoint-a");
        let second = number_for("test-endpoint-b");
        assert_ne!(first, second);
        assert_eq!(number_for("test-endpoint-a"), first);
    }

    #[test]
    fn choosing_an_unknown_output_changes_nothing() {
        assert_eq!(choose_output(u32::MAX), Err(DeviceError::OutputGone));
    }
}
