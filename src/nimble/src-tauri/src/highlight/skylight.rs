use std::{
    ffi::{CStr, c_void},
    sync::OnceLock,
};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    number::CFNumber,
    string::CFString,
};
use core_graphics::geometry::CGRect;

use super::Rect;

const WINDOW_CLOSE: u32 = 804;
const WINDOW_MOVE: u32 = 806;
const WINDOW_RESIZE: u32 = 807;
const WINDOW_HIDE: u32 = 816;

type Handler = unsafe extern "C" fn(u32, *mut c_void, usize, *mut c_void);
type MainConnectionId = unsafe extern "C" fn() -> i32;
type RegisterNotifyProc = unsafe extern "C" fn(Handler, u32, *mut c_void) -> i32;
type RequestNotificationsForWindows = unsafe extern "C" fn(i32, *const u32, i32) -> i32;
type GetWindowBounds = unsafe extern "C" fn(i32, u32, *mut CGRect) -> i32;
type CopySpacesForWindows = unsafe extern "C" fn(i32, i32, CFArrayRef) -> CFArrayRef;
type CopyDisplaySpaces = unsafe extern "C" fn(i32) -> CFArrayRef;
type UpdateSwitch = unsafe extern "C" fn(i32) -> i32;

struct Calls {
    main_connection: MainConnectionId,
    register: RegisterNotifyProc,
    request: RequestNotificationsForWindows,
    bounds: GetWindowBounds,
    /// Holds and releases this app's screen updates; missing on a macOS
    /// that dropped them.
    updates: Option<(UpdateSwitch, UpdateSwitch)>,
    spaces: Option<(CopySpacesForWindows, CopyDisplaySpaces)>,
}

fn calls() -> Option<&'static Calls> {
    static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
    CALLS
        .get_or_init(|| {
            let path = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
            let library =
                unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
            if library.is_null() {
                return None;
            }
            let find = |name: &CStr| {
                let found = unsafe { libc::dlsym(library, name.as_ptr()) };
                (!found.is_null()).then_some(found)
            };
            unsafe {
                Some(Calls {
                    main_connection: std::mem::transmute::<*mut c_void, MainConnectionId>(find(
                        c"SLSMainConnectionID",
                    )?),
                    register: std::mem::transmute::<*mut c_void, RegisterNotifyProc>(find(
                        c"SLSRegisterNotifyProc",
                    )?),
                    request: std::mem::transmute::<*mut c_void, RequestNotificationsForWindows>(
                        find(c"SLSRequestNotificationsForWindows")?,
                    ),
                    bounds: std::mem::transmute::<*mut c_void, GetWindowBounds>(find(
                        c"SLSGetWindowBounds",
                    )?),
                    updates: find(c"SLSDisableUpdate")
                        .zip(find(c"SLSReenableUpdate"))
                        .map(|(disable, enable)| {
                            (
                                std::mem::transmute::<*mut c_void, UpdateSwitch>(disable),
                                std::mem::transmute::<*mut c_void, UpdateSwitch>(enable),
                            )
                        }),
                    spaces: find(c"SLSCopySpacesForWindows")
                        .zip(find(c"SLSCopyManagedDisplaySpaces"))
                        .map(|(windows, displays)| {
                            (
                                std::mem::transmute::<*mut c_void, CopySpacesForWindows>(windows),
                                std::mem::transmute::<*mut c_void, CopyDisplaySpaces>(displays),
                            )
                        }),
                })
            }
        })
        .as_ref()
}

type OnChange = Box<dyn Fn(u32, Option<Rect>) + Send + Sync>;
static ON_CHANGE: OnceLock<OnChange> = OnceLock::new();

pub(super) fn start(on_change: impl Fn(u32, Option<Rect>) + Send + Sync + 'static) -> bool {
    let Some(calls) = calls() else {
        return false;
    };
    if ON_CHANGE.set(Box::new(on_change)).is_ok() {
        for event in [WINDOW_CLOSE, WINDOW_MOVE, WINDOW_RESIZE, WINDOW_HIDE] {
            unsafe { (calls.register)(on_event, event, std::ptr::null_mut()) };
        }
    }
    true
}

pub(super) fn watch(window: u32) -> bool {
    let Some(calls) = calls().filter(|_| ON_CHANGE.get().is_some()) else {
        return false;
    };
    let list = [window];
    let count = i32::from(window != 0);
    let result = unsafe { (calls.request)((calls.main_connection)(), list.as_ptr(), count) };
    result == 0 && window != 0
}

pub(super) fn bounds(window: u32) -> Option<Rect> {
    let calls = calls()?;
    let mut frame = CGRect::default();
    let result = unsafe { (calls.bounds)((calls.main_connection)(), window, &raw mut frame) };
    let rect = Rect {
        x: frame.origin.x,
        y: frame.origin.y,
        width: frame.size.width,
        height: frame.size.height,
    };
    (result == 0 && rect.width > 0.0 && rect.height > 0.0).then_some(rect)
}

pub(super) fn exists(window: u32) -> bool {
    calls().is_none_or(|calls| {
        let mut frame = CGRect::default();
        unsafe { (calls.bounds)((calls.main_connection)(), window, &raw mut frame) == 0 }
    })
}

fn copied_array(array: CFArrayRef) -> Option<CFArray<CFType>> {
    (!array.is_null()).then(|| unsafe { CFArray::wrap_under_create_rule(array) })
}

fn spaces_of(window: u32) -> Option<Vec<i64>> {
    const EVERY_SPACE: i32 = 7;
    let calls = calls()?;
    let (of_windows, _) = calls.spaces?;
    let windows = CFArray::from_CFTypes(&[CFNumber::from(i64::from(window))]);
    let spaces = copied_array(unsafe {
        of_windows(
            (calls.main_connection)(),
            EVERY_SPACE,
            windows.as_concrete_TypeRef(),
        )
    })?;
    spaces
        .iter()
        .map(|space| space.downcast::<CFNumber>()?.to_i64())
        .collect()
}

fn current_spaces() -> Option<Vec<i64>> {
    let calls = calls()?;
    let (_, of_displays) = calls.spaces?;
    let displays = copied_array(unsafe { of_displays((calls.main_connection)()) })?;
    let value = |entry: &CFType, name: &str| {
        let entry = entry.downcast::<CFDictionary>()?;
        let entry: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(entry.as_concrete_TypeRef()) };
        entry.find(CFString::new(name)).map(|value| value.clone())
    };
    displays
        .iter()
        .map(|display| {
            value(&value(&display, "Current Space")?, "id64")?
                .downcast::<CFNumber>()?
                .to_i64()
        })
        .collect()
}

pub(crate) fn on_another_space(window: u32) -> bool {
    match spaces_of(window) {
        None => true,
        Some(spaces) if spaces.is_empty() => false,
        Some(spaces) => current_spaces()
            .is_none_or(|current| !spaces.iter().any(|space| current.contains(space))),
    }
}

/// Runs `body` with this app's screen updates held, so every window and
/// layer change it makes reaches the screen in the same frame.
pub(super) fn without_updates<T>(body: impl FnOnce() -> T) -> T {
    let Some((calls, (disable, enable))) =
        calls().and_then(|calls| calls.updates.map(|updates| (calls, updates)))
    else {
        return body();
    };
    struct Held(UpdateSwitch, i32);
    impl Drop for Held {
        fn drop(&mut self) {
            unsafe { (self.0)(self.1) };
        }
    }
    let connection = unsafe { (calls.main_connection)() };
    unsafe { disable(connection) };
    let _held = Held(enable, connection);
    body()
}

fn event_window(data: *const c_void, length: usize) -> Option<u32> {
    if data.is_null() || length < size_of::<u32>() {
        return None;
    }
    Some(unsafe { data.cast::<u32>().read_unaligned() })
}

unsafe extern "C" fn on_event(event: u32, data: *mut c_void, length: usize, _context: *mut c_void) {
    let Some(window) = event_window(data, length) else {
        return;
    };
    let Some(on_change) = ON_CHANGE.get() else {
        return;
    };
    if matches!(event, WINDOW_CLOSE | WINDOW_HIDE) {
        on_change(window, None);
    } else if let Some(rect) = bounds(window) {
        on_change(window, Some(rect));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_names_its_window_first() {
        let payload: [u32; 2] = [2464, 9];
        assert_eq!(
            event_window(payload.as_ptr().cast(), size_of_val(&payload)),
            Some(2464)
        );
        assert_eq!(event_window(payload.as_ptr().cast(), 2), None);
        assert_eq!(event_window(std::ptr::null(), 8), None);
    }

    #[test]
    fn a_window_the_server_does_not_know_no_longer_exists() {
        assert!(!exists(u32::MAX));
    }

    #[test]
    fn a_window_on_no_space_is_not_on_another_one() {
        assert!(!on_another_space(u32::MAX));
    }

    #[test]
    fn the_window_server_s_calls_are_found_on_this_mac() {
        assert!(calls().is_some_and(|calls| calls.updates.is_some() && calls.spaces.is_some()));
    }
}
