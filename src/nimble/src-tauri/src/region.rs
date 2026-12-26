use serde::Serialize;
use tauri::{Runtime, plugin::TauriPlugin};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
struct Region {
    twelve_hour: bool,
    decimal: String,
    group: String,
}

impl Region {
    fn script(&self) -> Option<String> {
        let region = serde_json::to_string(self).ok()?;
        Some(format!("window.nimbleRegion = {region};"))
    }
}

pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    let plugin = tauri::plugin::Builder::new("region");
    match current().and_then(|region| region.script()) {
        Some(script) => plugin.js_init_script(script),
        None => plugin,
    }
    .build()
}

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
fn uses_twelve_hours(pattern: &str) -> bool {
    pattern
        .split('\'')
        .step_by(2)
        .any(|fields| fields.contains(['h', 'K']))
}

#[cfg(not(target_os = "macos"))]
fn current() -> Option<Region> {
    None
}

#[cfg(target_os = "macos")]
fn current() -> Option<Region> {
    macos::current()
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ptr::null;

    use core_foundation::{
        base::{CFType, CFTypeRef, TCFType},
        string::{CFString, CFStringRef},
    };

    use super::{Region, uses_twelve_hours};

    const NO_STYLE: isize = 0;
    const SHORT_STYLE: isize = 1;
    const DECIMAL_STYLE: isize = 1;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFNumberFormatterDecimalSeparator: CFStringRef;
        static kCFNumberFormatterGroupingSeparator: CFStringRef;
        fn CFLocaleCopyCurrent() -> CFTypeRef;
        fn CFDateFormatterCreate(
            allocator: CFTypeRef,
            locale: CFTypeRef,
            date_style: isize,
            time_style: isize,
        ) -> CFTypeRef;
        fn CFDateFormatterGetFormat(formatter: CFTypeRef) -> CFStringRef;
        fn CFNumberFormatterCreate(
            allocator: CFTypeRef,
            locale: CFTypeRef,
            style: isize,
        ) -> CFTypeRef;
        fn CFNumberFormatterCopyProperty(formatter: CFTypeRef, key: CFStringRef) -> CFTypeRef;
    }

    pub(super) fn current() -> Option<Region> {
        let locale = owned(unsafe { CFLocaleCopyCurrent() })?;
        let times = owned(unsafe {
            CFDateFormatterCreate(null(), locale.as_CFTypeRef(), NO_STYLE, SHORT_STYLE)
        })?;
        let pattern = unsafe { CFDateFormatterGetFormat(times.as_CFTypeRef()) };
        if pattern.is_null() {
            return None;
        }
        let pattern = unsafe { CFString::wrap_under_get_rule(pattern) }.to_string();
        let numbers = owned(unsafe {
            CFNumberFormatterCreate(null(), locale.as_CFTypeRef(), DECIMAL_STYLE)
        })?;
        let separator = |key| {
            owned(unsafe { CFNumberFormatterCopyProperty(numbers.as_CFTypeRef(), key) })?
                .downcast::<CFString>()
                .map(|text| text.to_string())
        };
        Some(Region {
            twelve_hour: uses_twelve_hours(&pattern),
            decimal: separator(unsafe { kCFNumberFormatterDecimalSeparator })?,
            group: separator(unsafe { kCFNumberFormatterGroupingSeparator })?,
        })
    }

    fn owned(value: CFTypeRef) -> Option<CFType> {
        (!value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) })
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn reads_the_region_of_this_mac() {
            assert!(!super::current().unwrap().decimal.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_pattern_says_whether_the_clock_has_twelve_hours() {
        assert_eq!(
            [
                "h:mm a",
                "K:mm a",
                "Bh:mm",
                "HH:mm",
                "HH 'h' mm",
                "H:mm 'ч'."
            ]
            .map(uses_twelve_hours),
            [true, true, true, false, false, false]
        );
    }

    #[test]
    fn every_page_starts_with_the_region_the_system_uses() {
        let region = Region {
            twelve_hour: false,
            decimal: ",".into(),
            group: "’".into(),
        };
        assert_eq!(
            region.script().unwrap(),
            r#"window.nimbleRegion = {"twelveHour":false,"decimal":",","group":"’"};"#
        );
    }
}
