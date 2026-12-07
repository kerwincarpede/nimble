use std::{ffi::c_void, mem::size_of, ptr::null_mut, sync::mpsc::Sender};

use windows::{
    Win32::{
        Devices::DeviceAndDriverInstallation::{
            DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA,
            SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
            SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
        },
        Foundation::{CloseHandle, ERROR_SUCCESS, GENERIC_READ, GENERIC_WRITE, HANDLE},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::{
            IO::DeviceIoControl,
            Power::{
                BATTERY_INFORMATION, BATTERY_IS_SHORT_TERM, BATTERY_QUERY_INFORMATION,
                BATTERY_SYSTEM_BATTERY, BatteryInformation, CallNtPowerInformation,
                DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, GUID_DEVICE_BATTERY, GetSystemPowerStatus,
                HPOWERNOTIFY, IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_TAG,
                PowerSettingRegisterNotification, PowerSettingUnregisterNotification,
                SYSTEM_BATTERY_STATE, SYSTEM_POWER_STATUS, SystemBatteryState,
            },
            SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING},
        },
        UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK,
    },
    core::PCWSTR,
};

use super::super::{
    desktop::Event,
    reading::power_status,
    reading_types::{Battery, BatteryHealth},
};

const NO_BATTERY: u8 = 128;
const UNKNOWN: u8 = 255;
const CHARGING: u8 = 8;
const ON_BATTERY: u8 = 0;

pub(in crate::bar::device) fn battery() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    battery_from(&status, &battery_state().unwrap_or_default())
}

fn battery_state() -> Option<SYSTEM_BATTERY_STATE> {
    let mut state = SYSTEM_BATTERY_STATE::default();
    let status = unsafe {
        CallNtPowerInformation(
            SystemBatteryState,
            None,
            0,
            Some((&raw mut state).cast()),
            size_of::<SYSTEM_BATTERY_STATE>() as u32,
        )
    };
    status.is_ok().then_some(state)
}

fn battery_from(status: &SYSTEM_POWER_STATUS, state: &SYSTEM_BATTERY_STATE) -> Option<Battery> {
    if status.BatteryFlag == UNKNOWN
        || status.BatteryFlag & NO_BATTERY != 0
        || status.BatteryLifePercent == UNKNOWN
    {
        return None;
    }
    let percent = status.BatteryLifePercent.min(100);
    let remaining = match status.BatteryLifeTime {
        u32::MAX => -1.0,
        seconds => f64::from(seconds),
    };
    Some(Battery {
        percent,
        power: power_status(
            status.ACLineStatus != ON_BATTERY,
            status.BatteryFlag & CHARGING != 0,
            percent == 100,
            minutes_until_full(state),
            remaining,
        ),
    })
}

fn minutes_until_full(state: &SYSTEM_BATTERY_STATE) -> Option<i64> {
    let rate = i64::from(state.Rate.cast_signed());
    let missing = i64::from(state.MaxCapacity) - i64::from(state.RemainingCapacity);
    (rate > 0 && missing >= 0).then(|| (missing * 60 + rate - 1) / rate)
}

pub(in crate::bar::device) fn battery_health() -> Option<BatteryHealth> {
    let devices = Devices(
        unsafe {
            SetupDiGetClassDevsW(
                Some(&GUID_DEVICE_BATTERY),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            )
        }
        .ok()?,
    );
    (0..)
        .map_while(|index| devices.interface(index))
        .filter_map(|interface| battery_information(&devices.path(&interface)?))
        .find_map(|information| health_from(&information))
}

struct Devices(HDEVINFO);

impl Devices {
    fn interface(&self, index: u32) -> Option<SP_DEVICE_INTERFACE_DATA> {
        let mut interface = SP_DEVICE_INTERFACE_DATA {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        unsafe {
            SetupDiEnumDeviceInterfaces(self.0, None, &GUID_DEVICE_BATTERY, index, &mut interface)
        }
        .ok()?;
        Some(interface)
    }

    fn path(&self, interface: &SP_DEVICE_INTERFACE_DATA) -> Option<Vec<u16>> {
        let mut size = 0;
        let _ = unsafe {
            SetupDiGetDeviceInterfaceDetailW(self.0, interface, None, 0, Some(&mut size), None)
        };
        let header = size_of::<u32>();
        let length = (size as usize).checked_sub(header)? / size_of::<u16>();
        let mut buffer = vec![0_u32; (size as usize).div_ceil(header) + 1];
        let detail = buffer
            .as_mut_ptr()
            .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        unsafe {
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            SetupDiGetDeviceInterfaceDetailW(self.0, interface, Some(detail), size, None, None)
                .ok()?;
            let path = (&raw const (*detail).DevicePath).cast::<u16>();
            let mut path = std::slice::from_raw_parts(path, length).to_vec();
            path.push(0);
            Some(path)
        }
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

struct Device(HANDLE);

impl Drop for Device {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Device {
    fn query<I, O>(&self, code: u32, input: &I, output: &mut O) -> Option<()> {
        let mut returned = 0;
        unsafe {
            DeviceIoControl(
                self.0,
                code,
                Some((&raw const *input).cast()),
                size_of::<I>() as u32,
                Some((&raw mut *output).cast()),
                size_of::<O>() as u32,
                Some(&mut returned),
                None,
            )
        }
        .ok()
    }
}

fn battery_information(path: &[u16]) -> Option<BATTERY_INFORMATION> {
    let device = Device(
        unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .ok()?,
    );
    let mut query = BATTERY_QUERY_INFORMATION {
        InformationLevel: BatteryInformation,
        ..Default::default()
    };
    device.query(IOCTL_BATTERY_QUERY_TAG, &0_u32, &mut query.BatteryTag)?;
    let mut information = BATTERY_INFORMATION::default();
    device.query(IOCTL_BATTERY_QUERY_INFORMATION, &query, &mut information)?;
    Some(information)
}

fn health_from(information: &BATTERY_INFORMATION) -> Option<BatteryHealth> {
    if information.Capabilities & BATTERY_SYSTEM_BATTERY == 0
        || information.Capabilities & BATTERY_IS_SHORT_TERM != 0
    {
        return None;
    }
    let known = |value: u32| (value != 0 && value != u32::MAX).then_some(i64::from(value));
    BatteryHealth::from_readings(
        known(information.CycleCount),
        known(information.FullChargedCapacity),
        known(information.DesignedCapacity),
        None,
        None,
        None,
    )
}

pub(super) struct Watch {
    registrations: Vec<HPOWERNOTIFY>,
    events: *mut Sender<Event>,
}

impl Watch {
    pub(super) fn start(events: Sender<Event>) -> Self {
        let events = Box::into_raw(Box::new(events));
        let mut subscription = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(power_changed),
            Context: events.cast(),
        };
        let registrations = [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING]
            .iter()
            .filter_map(|setting| {
                let mut registration = null_mut();
                let status = unsafe {
                    PowerSettingRegisterNotification(
                        setting,
                        DEVICE_NOTIFY_CALLBACK,
                        HANDLE((&raw mut subscription).cast()),
                        &mut registration,
                    )
                };
                (status == ERROR_SUCCESS).then_some(HPOWERNOTIFY(registration as isize))
            })
            .collect();
        Self {
            registrations,
            events,
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut ended = true;
        for &registration in &self.registrations {
            ended &= unsafe { PowerSettingUnregisterNotification(registration) } == ERROR_SUCCESS;
        }
        if ended {
            drop(unsafe { Box::from_raw(self.events) });
        }
    }
}

unsafe extern "system" fn power_changed(
    context: *const c_void,
    _kind: u32,
    _setting: *const c_void,
) -> u32 {
    let events = unsafe { &*context.cast::<Sender<Event>>() };
    let _ = events.send(Event::Battery);
    ERROR_SUCCESS.0
}

#[cfg(test)]
mod tests {
    use super::{super::super::reading_types::Power, *};

    fn status(line: u8, flag: u8, percent: u8, seconds: u32) -> SYSTEM_POWER_STATUS {
        SYSTEM_POWER_STATUS {
            ACLineStatus: line,
            BatteryFlag: flag,
            BatteryLifePercent: percent,
            BatteryLifeTime: seconds,
            ..Default::default()
        }
    }

    #[test]
    fn a_computer_without_a_battery_reports_none() {
        let state = SYSTEM_BATTERY_STATE::default();
        for status in [
            status(1, NO_BATTERY, UNKNOWN, u32::MAX),
            status(1, UNKNOWN, 50, u32::MAX),
            status(1, 0, UNKNOWN, u32::MAX),
        ] {
            assert_eq!(battery_from(&status, &state), None);
        }
    }

    #[test]
    fn windows_states_become_the_panel_states() {
        let state = SYSTEM_BATTERY_STATE {
            MaxCapacity: 50_000,
            RemainingCapacity: 30_000,
            Rate: 10_000,
            ..Default::default()
        };
        let power = |status| battery_from(&status, &state).unwrap().power;
        assert_eq!(
            power(status(0, 0, 60, 3_600)),
            Power::Discharging { minutes: Some(60) }
        );
        assert_eq!(
            power(status(0, 0, 60, u32::MAX)),
            Power::Discharging { minutes: None }
        );
        assert_eq!(
            power(status(1, CHARGING, 60, u32::MAX)),
            Power::Charging { minutes: Some(120) }
        );
        assert_eq!(power(status(1, 1, 100, u32::MAX)), Power::Charged);
        assert_eq!(power(status(1, 1, 80, u32::MAX)), Power::PluggedIn);
        let unknown = SYSTEM_BATTERY_STATE {
            Rate: 0x8000_0000,
            ..state
        };
        assert_eq!(minutes_until_full(&unknown), None);
    }

    #[test]
    fn battery_health_leaves_out_what_is_not_reported_and_skips_a_ups() {
        let battery = BATTERY_INFORMATION {
            Capabilities: BATTERY_SYSTEM_BATTERY,
            DesignedCapacity: 50_000,
            FullChargedCapacity: 45_000,
            ..Default::default()
        };
        let health = health_from(&battery).unwrap();
        assert_eq!(health.max_capacity, Some(90));
        assert_eq!(health.cycle_count, None);
        let ups = BATTERY_INFORMATION {
            Capabilities: BATTERY_SYSTEM_BATTERY | BATTERY_IS_SHORT_TERM,
            ..battery
        };
        assert_eq!(health_from(&ups), None);
    }
}
