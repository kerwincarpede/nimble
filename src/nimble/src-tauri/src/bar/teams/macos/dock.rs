use std::path::Path;

use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    string::CFString,
    url::CFURL,
};
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

use super::super::unread::Unread;

use crate::macos_ax::*;

const DOCK: &str = "com.apple.dock";
const TIMEOUT_SECONDS: f32 = 0.5;
const SUCCESS: i32 = 0;
const NO_VALUE: i32 = -25212;

fn attribute(element: &CFType, name: &str) -> Result<Option<CFType>, i32> {
    match copy_attribute(element, &CFString::new(name)) {
        (SUCCESS, Some(value)) => Ok(Some(value)),
        (SUCCESS | NO_VALUE, _) => Ok(None),
        (error, _) => Err(error),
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
    let dock = application_element(pid)?;
    set_messaging_timeout(&dock, TIMEOUT_SECONDS);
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
    if !process_trusted() {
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
