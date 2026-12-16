use std::{path::Path, ptr::null};

use core_foundation::{
    array::CFArray,
    base::{CFType, CFTypeRef, TCFType},
    string::{CFString, CFStringRef},
    url::CFURL,
};
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

use super::super::unread::Unread;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
}

const DOCK: &str = "com.apple.dock";
const TIMEOUT_SECONDS: f32 = 0.5;
const SUCCESS: i32 = 0;
const NO_VALUE: i32 = -25212;

fn attribute(element: &CFType, name: &str) -> Result<Option<CFType>, i32> {
    let mut value = null();
    let result = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            CFString::new(name).as_concrete_TypeRef(),
            &raw mut value,
        )
    };
    match result {
        SUCCESS if !value.is_null() => Ok(Some(unsafe { CFType::wrap_under_create_rule(value) })),
        SUCCESS | NO_VALUE => Ok(None),
        error => Err(error),
    }
}

fn children(element: &CFType) -> Vec<CFType> {
    let Some(children) = attribute(element, "AXChildren")
        .ok()
        .flatten()
        .and_then(|children| children.downcast::<CFArray>())
    else {
        return Vec::new();
    };
    let children =
        unsafe { CFArray::<CFType>::wrap_under_get_rule(children.as_concrete_TypeRef()) };
    children.iter().map(|child| (*child).clone()).collect()
}

fn dock() -> Option<CFType> {
    let apps =
        NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(DOCK));
    let pid = apps.iter().next()?.processIdentifier();
    let dock = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateApplication(pid)) };
    unsafe { AXUIElementSetMessagingTimeout(dock.as_CFTypeRef(), TIMEOUT_SECONDS) };
    Some(dock)
}

fn opens(item: &CFType, bundle: &Path) -> bool {
    attribute(item, "AXURL")
        .ok()
        .flatten()
        .and_then(|url| url.downcast::<CFURL>())
        .and_then(|url| url.to_path())
        .is_some_and(|path| path == bundle)
}

pub(super) fn unread(bundle: &Path) -> Option<Unread> {
    if !unsafe { AXIsProcessTrusted() } {
        return None;
    }
    let icon = children(&dock()?)
        .iter()
        .flat_map(children)
        .find(|item| opens(item, bundle))?;
    let label = attribute(&icon, "AXStatusLabel").ok()?;
    let label = label.and_then(|label| label.downcast::<CFString>());
    Some(Unread::on_dock(
        label.map(|label| label.to_string()).as_deref(),
    ))
}
