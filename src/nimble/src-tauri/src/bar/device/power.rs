use std::{ffi::c_void, ptr::null_mut};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, CFTypeRef, TCFType},
    boolean::CFBoolean,
    dictionary::{CFDictionary, CFDictionaryRef},
    number::CFNumber,
    runloop::{CFRunLoopSource, CFRunLoopSourceRef},
    string::{CFString, CFStringRef},
};

use super::{
    awake::{Assertion, AwakeError},
    reading::power_status,
    reading_types::{Battery, BatteryHealth},
};

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
    fn IOPSCopyPowerSourcesList(info: CFTypeRef) -> CFArrayRef;
    fn IOPSGetPowerSourceDescription(info: CFTypeRef, source: CFTypeRef) -> CFDictionaryRef;
    fn IOPSGetTimeRemainingEstimate() -> f64;
    fn IOPSNotificationCreateRunLoopSource(
        callback: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) -> CFRunLoopSourceRef;
    fn IOPMAssertionCreateWithName(
        kind: CFStringRef,
        level: u32,
        name: CFStringRef,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
    fn IOServiceMatching(name: *const std::ffi::c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(main_port: u32, matching: *mut c_void) -> u32;
    fn IORegistryEntryCreateCFProperties(
        entry: u32,
        properties: *mut CFDictionaryRef,
        allocator: *const c_void,
        options: u32,
    ) -> i32;
    fn IOObjectRelease(object: u32) -> i32;
}

pub(super) struct DisplayAssertion(Option<u32>);

impl DisplayAssertion {
    pub(super) fn acquire() -> Result<Self, AwakeError> {
        const ASSERTION_LEVEL_ON: u32 = 255;
        let kind = CFString::new("PreventUserIdleDisplaySleep");
        let name = CFString::new("Nimble: Keep the display awake");
        let mut id = 0;
        let result = unsafe {
            IOPMAssertionCreateWithName(
                kind.as_concrete_TypeRef(),
                ASSERTION_LEVEL_ON,
                name.as_concrete_TypeRef(),
                &mut id,
            )
        };
        if result == 0 {
            Ok(Self(Some(id)))
        } else {
            Err(AwakeError::Acquire(result))
        }
    }
}

impl Assertion for DisplayAssertion {
    fn release(&mut self) -> Result<(), AwakeError> {
        if let Some(id) = self.0 {
            let result = unsafe { IOPMAssertionRelease(id) };
            if result != 0 {
                return Err(AwakeError::Release(result));
            }
            self.0 = None;
        }
        Ok(())
    }
}

impl Drop for DisplayAssertion {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

pub(super) fn notification_source(callback: extern "C" fn(*mut c_void)) -> Option<CFRunLoopSource> {
    let source = unsafe { IOPSNotificationCreateRunLoopSource(callback, null_mut()) };
    (!source.is_null()).then(|| unsafe { CFRunLoopSource::wrap_under_create_rule(source) })
}

pub(super) fn battery_health() -> Option<BatteryHealth> {
    internal_battery(|description| parse_battery_health(description, smart_battery().as_ref()))
}

fn parse_battery_health(
    description: &CFDictionary<CFString, CFType>,
    smart: Option<&CFDictionary<CFString, CFType>>,
) -> Option<BatteryHealth> {
    let text = |key| {
        description
            .find(CFString::new(key))
            .and_then(|value| value.downcast::<CFString>())
            .map(|text| text.to_string())
    };
    let health = text("BatteryHealth");
    let health_condition = text("BatteryHealthCondition");
    let nested = smart
        .and_then(|smart| smart.find(CFString::new("BatteryData")))
        .and_then(|value| value.downcast::<CFDictionary>())
        .map(|untyped| unsafe {
            CFDictionary::<CFString, CFType>::wrap_under_get_rule(untyped.as_concrete_TypeRef())
        });
    let read = |dictionary: Option<&CFDictionary<CFString, CFType>>, key: &str| {
        dictionary?
            .find(CFString::new(key))
            .and_then(|value| value.downcast::<CFNumber>())?
            .to_i64()
    };
    BatteryHealth::from_registry(
        |key| read(smart, key),
        |key| read(nested.as_ref(), key),
        health.as_deref(),
        health_condition.as_deref(),
    )
}

fn smart_battery() -> Option<CFDictionary<CFString, CFType>> {
    let service =
        unsafe { IOServiceGetMatchingService(0, IOServiceMatching(c"AppleSmartBattery".as_ptr())) };
    if service == 0 {
        return None;
    }
    let mut properties: CFDictionaryRef = std::ptr::null();
    let status =
        unsafe { IORegistryEntryCreateCFProperties(service, &mut properties, null_mut(), 0) };
    unsafe { IOObjectRelease(service) };
    (status == 0 && !properties.is_null())
        .then(|| unsafe { CFDictionary::wrap_under_create_rule(properties) })
}

fn is_internal_battery(description: &CFDictionary<CFString, CFType>) -> bool {
    let kind = description
        .find(CFString::new("Type"))
        .and_then(|value| value.downcast::<CFString>());
    let present = description
        .find(CFString::new("Is Present"))
        .and_then(|value| value.downcast::<CFBoolean>())
        .map(bool::from);
    kind.as_ref() == Some(&CFString::new("InternalBattery")) && present != Some(false)
}

fn internal_battery<T>(read: impl Fn(&CFDictionary<CFString, CFType>) -> Option<T>) -> Option<T> {
    let info = unsafe { IOPSCopyPowerSourcesInfo() };
    if info.is_null() {
        return None;
    }
    let info = unsafe { CFType::wrap_under_create_rule(info) };
    let list = unsafe { IOPSCopyPowerSourcesList(info.as_CFTypeRef()) };
    if list.is_null() {
        return None;
    }
    let list = unsafe { CFArray::<CFType>::wrap_under_create_rule(list) };
    list.iter().find_map(|source| {
        let description =
            unsafe { IOPSGetPowerSourceDescription(info.as_CFTypeRef(), source.as_CFTypeRef()) };
        if description.is_null() {
            return None;
        }
        let description =
            unsafe { CFDictionary::<CFString, CFType>::wrap_under_get_rule(description) };
        if !is_internal_battery(&description) {
            return None;
        }
        read(&description)
    })
}

fn parse_battery(
    description: &CFDictionary<CFString, CFType>,
    time_remaining_seconds: f64,
) -> Option<Battery> {
    if !is_internal_battery(description) {
        return None;
    }
    let text = |key| {
        description
            .find(CFString::new(key))
            .and_then(|value| value.downcast::<CFString>())
    };
    let number = |key| {
        description
            .find(CFString::new(key))
            .and_then(|value| value.downcast::<CFNumber>())?
            .to_i64()
    };
    let boolean = |key| {
        description
            .find(CFString::new(key))
            .and_then(|value| value.downcast::<CFBoolean>())
            .map(bool::from)
    };
    let max = number("Max Capacity").filter(|max| *max > 0)?;
    let charge = number("Current Capacity")?.clamp(0, max);
    let percent = (100.0 * charge as f64 / max as f64).round() as u8;
    let on_ac = text("Power Source State").as_ref() == Some(&CFString::new("AC Power"));
    let charged = boolean("Is Charged").unwrap_or(percent == 100);
    Some(Battery {
        percent,
        power: power_status(
            on_ac,
            boolean("Is Charging").unwrap_or(false),
            charged,
            number("Time to Full Charge"),
            if on_ac { -1.0 } else { time_remaining_seconds },
        ),
    })
}

pub(super) fn battery() -> Option<Battery> {
    internal_battery(|description| {
        let on_ac = description
            .find(CFString::new("Power Source State"))
            .and_then(|value| value.downcast::<CFString>())
            .as_ref()
            == Some(&CFString::new("AC Power"));
        let remaining = if on_ac {
            -1.0
        } else {
            unsafe { IOPSGetTimeRemainingEstimate() }
        };
        parse_battery(description, remaining)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::device::reading_types::{Condition, Power};

    fn dict(entries: Vec<(&str, CFType)>) -> CFDictionary<CFString, CFType> {
        let pairs: Vec<(CFString, CFType)> = entries
            .into_iter()
            .map(|(k, v)| (CFString::new(k), v))
            .collect();
        CFDictionary::from_CFType_pairs(&pairs)
    }

    #[test]
    fn parses_simulated_battery_and_health_readings() {
        let discharging = dict(vec![
            ("Type", CFString::new("InternalBattery").as_CFType()),
            ("Is Present", CFBoolean::true_value().as_CFType()),
            ("Current Capacity", CFNumber::from(64i64).as_CFType()),
            ("Max Capacity", CFNumber::from(100i64).as_CFType()),
            (
                "Power Source State",
                CFString::new("Battery Power").as_CFType(),
            ),
            ("Is Charging", CFBoolean::false_value().as_CFType()),
            ("Is Charged", CFBoolean::false_value().as_CFType()),
        ]);
        let reading = parse_battery(&discharging, 5400.0).unwrap();
        assert_eq!(reading.percent, 64);
        assert_eq!(reading.power, Power::Discharging { minutes: Some(90) });

        let charging = dict(vec![
            ("Type", CFString::new("InternalBattery").as_CFType()),
            ("Is Present", CFBoolean::true_value().as_CFType()),
            ("Current Capacity", CFNumber::from(80i64).as_CFType()),
            ("Max Capacity", CFNumber::from(100i64).as_CFType()),
            ("Power Source State", CFString::new("AC Power").as_CFType()),
            ("Is Charging", CFBoolean::true_value().as_CFType()),
            ("Is Charged", CFBoolean::false_value().as_CFType()),
            ("Time to Full Charge", CFNumber::from(45i64).as_CFType()),
        ]);
        let reading = parse_battery(&charging, -1.0).unwrap();
        assert_eq!(reading.percent, 80);
        assert_eq!(reading.power, Power::Charging { minutes: Some(45) });

        let ups = dict(vec![
            ("Type", CFString::new("UPS").as_CFType()),
            ("Is Present", CFBoolean::true_value().as_CFType()),
            ("Current Capacity", CFNumber::from(100i64).as_CFType()),
            ("Max Capacity", CFNumber::from(100i64).as_CFType()),
        ]);
        assert!(parse_battery(&ups, -1.0).is_none());

        let health_desc = dict(vec![
            ("Type", CFString::new("InternalBattery").as_CFType()),
            ("Is Present", CFBoolean::true_value().as_CFType()),
            ("BatteryHealth", CFString::new("Good").as_CFType()),
        ]);
        let smart = dict(vec![
            ("DesignCapacity", CFNumber::from(5000i64).as_CFType()),
            ("AppleRawMaxCapacity", CFNumber::from(4600i64).as_CFType()),
            ("CycleCount", CFNumber::from(120i64).as_CFType()),
        ]);
        let health = parse_battery_health(&health_desc, Some(&smart)).unwrap();
        assert_eq!(health.max_capacity, Some(92));
        assert_eq!(health.cycle_count, Some(120));
        assert_eq!(health.condition, Some(Condition::Normal));
    }
}
