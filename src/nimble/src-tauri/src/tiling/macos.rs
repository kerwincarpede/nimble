use std::{
    collections::HashMap,
    ffi::c_void,
    ptr,
    time::{Duration, Instant},
};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, CFTypeID, CFTypeRef, TCFType},
    boolean::CFBoolean,
    string::{CFString, CFStringRef},
};
use core_graphics::geometry::{CGPoint, CGSize};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};

use crate::highlight::{LayoutChange, begin_layout_change};

use super::animation::{Action, AnimationConfig, Animator};
use super::isolation::{Identity, IdentityError, Topology};
use super::{Desktop, FocusedWindowApp, Move, Observed, Rect, WindowHandle, WindowId};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetOnlineDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGRectMakeWithDictionaryRepresentation(
        dictionary: core_foundation::dictionary::CFDictionaryRef,
        rect: *mut core_graphics::geometry::CGRect,
    ) -> bool;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementPerformAction(element: CFTypeRef, action: CFStringRef) -> i32;
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementGetTypeID() -> CFTypeID;
    fn AXUIElementGetPid(element: CFTypeRef, pid: *mut i32) -> i32;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(
        element: CFTypeRef,
        attributes: CFArrayRef,
        options: u32,
        values: *mut CFArrayRef,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXUIElementIsAttributeSettable(
        element: CFTypeRef,
        attribute: CFStringRef,
        settable: *mut u8,
    ) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetTypeID() -> CFTypeID;
    fn AXValueGetType(value: CFTypeRef) -> u32;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, data: *mut c_void) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNullGetTypeID() -> CFTypeID;
}

#[repr(C)]
#[derive(Default)]
struct Psn {
    high: u32,
    low: u32,
}

type GetProcessForPid = unsafe extern "C" fn(i32, *mut Psn) -> i32;
type AxGetWindow = unsafe extern "C" fn(CFTypeRef, *mut u32) -> i32;
type SetFrontProcess = unsafe extern "C" fn(*const Psn, u32, u32) -> i32;
type PostEventRecord = unsafe extern "C" fn(*const Psn, *const u8) -> i32;

const USER_GENERATED: u32 = 0x200;

fn symbol<T>(name: &std::ffi::CStr) -> Option<T> {
    static SKYLIGHT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let handle = *SKYLIGHT.get_or_init(|| unsafe {
        libc::dlopen(
            c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight".as_ptr(),
            libc::RTLD_LAZY,
        ) as usize
    });
    let found = unsafe {
        let mut found = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        if found.is_null() && handle != 0 {
            found = libc::dlsym(handle as *mut c_void, name.as_ptr());
        }
        found
    };
    (!found.is_null()).then(|| unsafe { std::mem::transmute_copy(&found) })
}

fn window_number(element: &CFType) -> Option<u32> {
    read_window_number(element, None).ok().flatten()
}

fn read_window_number(
    element: &CFType,
    expected: Option<u32>,
) -> Result<Option<u32>, IdentityError> {
    let Some(get_window) = symbol::<AxGetWindow>(c"_AXUIElementGetWindow") else {
        return Err(IdentityError::Read(
            "The Accessibility window number API is unavailable.".into(),
        ));
    };
    let mut number = 0u32;
    let code = unsafe { get_window(element.as_CFTypeRef(), &raw mut number) };
    window_number_result(code, number, expected)
}

fn window_number_result(
    code: i32,
    number: u32,
    expected: Option<u32>,
) -> Result<Option<u32>, IdentityError> {
    match code {
        0 => Ok((number != 0).then_some(number)),
        -25205 | -25212 => Ok(None),
        API_DISABLED => Err(IdentityError::Read(ACCESSIBILITY.into())),
        _ => Err(IdentityError::Window {
            number: expected,
            reason: "macOS could not verify its window number.",
        }),
    }
}

fn front_window_number(pid: i32) -> Option<u32> {
    use core_foundation::{dictionary::CFDictionary, number::CFNumber};
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowNumber, kCGWindowOwnerPID,
    };
    let list = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let (owner, layer, number) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowNumber),
        )
    };
    let topmost = list.get_all_values().into_iter().find_map(|item| {
        if item.is_null() {
            return None;
        }
        let info: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(item.cast()) };
        let int = |key: &CFString| {
            info.find(key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
        };
        (int(&layer) == Some(0)).then(|| (int(&owner), int(&number)))
    })?;
    match topmost {
        (Some(owner), Some(number)) if owner == i64::from(pid) => u32::try_from(number).ok(),
        _ => None,
    }
}

pub(crate) fn front_window_visible(pid: i32) -> bool {
    let focused = if unsafe { AXIsProcessTrusted() } {
        let app = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateApplication(pid)) };
        set_timeout(&app)
            .ok()
            .and_then(|()| attribute(&app, "AXFocusedWindow").ok().flatten())
            .and_then(|window| window_number(&window))
    } else {
        None
    };
    focused
        .or_else(|| front_window_number(pid))
        .and_then(|number| server_window_frame(number, Some(pid)))
        .zip(display_topology().ok())
        .is_some_and(|(frame, topology)| !super::isolation::hidden(frame, &topology))
}

pub(crate) fn unhide_app(bundle_id: &str) {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;

    autoreleasepool(|_| {
        let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &NSString::from_str(bundle_id),
        );
        for app in apps.iter().filter(|app| app.isHidden()) {
            if !app.unhide()
                && let Some(path) = app.bundleURL().and_then(|url| url.path())
            {
                let _ = std::process::Command::new("/usr/bin/open")
                    .args(["-a", &path.to_string()])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
            crate::leader::wait_for(
                || !app.isHidden(),
                Duration::from_millis(250),
                Duration::from_millis(10),
            );
        }
    });
}

fn front_window(pid: i32, element: &CFType) -> bool {
    let (Some(for_pid), Some(get_window), Some(set_front), Some(post)) = (
        symbol::<GetProcessForPid>(c"GetProcessForPID"),
        symbol::<AxGetWindow>(c"_AXUIElementGetWindow"),
        symbol::<SetFrontProcess>(c"_SLPSSetFrontProcessWithOptions"),
        symbol::<PostEventRecord>(c"SLPSPostEventRecordTo"),
    ) else {
        return false;
    };
    let mut psn = Psn::default();
    let mut window = 0u32;
    unsafe {
        if for_pid(pid, &raw mut psn) != 0
            || get_window(element.as_CFTypeRef(), &raw mut window) != 0
            || set_front(&raw const psn, window, USER_GENERATED) != 0
        {
            return false;
        }
        for kind in [1u8, 2] {
            let mut event = [0u8; 0xf8];
            event[0x04] = 0xf8;
            event[0x08] = kind;
            event[0x3a] = 0x10;
            event[0x20..0x30].fill(0xff);
            event[0x3c..0x40].copy_from_slice(&window.to_ne_bytes());
            post(&raw const psn, event.as_ptr());
        }
    }
    true
}

const POSITION: u32 = 1;
const SIZE: u32 = 2;
const AX_ERROR_VALUE: u32 = 5;
const API_DISABLED: i32 = -25211;
const INVALID_ELEMENT: i32 = -25202;
const CANNOT_COMPLETE: i32 = -25204;
const ATTRIBUTE_UNSUPPORTED: i32 = -25205;
const NO_VALUE: i32 = -25212;
const APP_TIMEOUT: f32 = 0.1;
const READ_TIME: Duration = Duration::from_millis(500);
const PATIENT_TIMEOUT: f32 = 1.0;
const PATIENT_TIME: Duration = Duration::from_secs(1);
const ACCESSIBILITY: &str = "Allow Nimble in System Settings → Privacy & Security → Accessibility.";

struct Known {
    pid: i32,
    element: CFType,
    id: WindowId,
    number: Option<u32>,
}

pub(super) struct AxDesktop {
    app: tauri::AppHandle,
    known: Vec<Known>,
    overlay: String,
    next: WindowId,
    last: HashMap<i32, Vec<Observed>>,
    stale: std::collections::BTreeSet<WindowId>,
    complete_snapshot: bool,
    patient_until: Option<Instant>,
    glide: std::sync::Arc<std::sync::Mutex<Glide>>,
}

const SLOW_WRITE: Duration = Duration::from_millis(40);
const FRAME: Duration = Duration::from_millis(16);

type Shared = std::sync::Arc<std::sync::Mutex<Glide>>;

#[derive(Default)]
struct Glide {
    machine: Animator,
    config: AnimationConfig,
    windows: HashMap<WindowId, Flying>,
    finished: Vec<(WindowId, Rect)>,
    running: bool,
    layout_change: Option<LayoutChange>,
}

struct Flying {
    pid: i32,
    element: CFType,
}

unsafe impl Send for Glide {}

impl Glide {
    fn begin(
        &mut self,
        id: WindowId,
        pid: i32,
        element: CFType,
        live: Rect,
        to: Rect,
        now: Instant,
    ) {
        if self
            .machine
            .retarget(id, live, to, &self.config, now)
            .is_some()
        {
            self.windows.insert(id, Flying { pid, element });
        } else {
            self.windows.remove(&id);
        }
    }

    fn stop(&mut self, id: WindowId) {
        self.machine.stop(id);
        self.windows.remove(&id);
    }

    fn run(glide: &Shared, layout_change: LayoutChange) {
        {
            let Ok(mut now) = glide.lock() else { return };
            if now.machine.is_empty() {
                return;
            }
            now.layout_change.get_or_insert(layout_change);
            if now.running {
                return;
            }
            now.running = true;
        }
        let spawned = std::thread::Builder::new()
            .name("nimble-retile-glide".into())
            .spawn({
                let glide = std::sync::Arc::clone(glide);
                move || Glide::fly(&glide)
            });
        if spawned.is_err()
            && let Ok(mut now) = glide.lock()
        {
            now.running = false;
            now.layout_change = None;
        }
    }

    fn fly(glide: &Shared) {
        loop {
            let started = Instant::now();
            let pressed = super::watch::button_down();
            let steps = {
                let Ok(mut now) = glide.lock() else { return };
                let config = now.config.clone();
                let steps = now.machine.tick(&config, started, pressed);
                if steps.is_empty() && now.machine.is_empty() {
                    now.running = false;
                    now.layout_change = None;
                    return;
                }
                steps
            };
            for step in steps {
                let Ok(mut now) = glide.lock() else { return };
                if !now.machine.current(step.id, step.generation) {
                    continue;
                }
                let Some((pid, element)) = now
                    .windows
                    .get(&step.id)
                    .map(|flying| (flying.pid, flying.element.clone()))
                else {
                    continue;
                };
                match step.action {
                    Action::Write(frame) => {
                        let wrote = Instant::now();
                        write_frame(&element, frame);
                        if wrote.elapsed() > SLOW_WRITE {
                            now.machine.jump(step.id, step.generation);
                        }
                    }
                    Action::Finish(target) => {
                        let _ = place_window(pid, &element, target);
                        if now.machine.complete(step.id, step.generation) {
                            now.windows.remove(&step.id);
                            if let Ok(Some(frame)) = eligible(&element, false) {
                                now.finished.push((step.id, frame));
                            }
                        }
                    }
                }
            }
            std::thread::sleep(FRAME.saturating_sub(started.elapsed()));
        }
    }
}

fn write_frame(element: &CFType, frame: Rect) {
    let position = CGPoint::new(f64::from(frame.x), f64::from(frame.y));
    let size = CGSize::new(f64::from(frame.width), f64::from(frame.height));
    set_geometry(element, "AXPosition", POSITION, &position);
    if settable(element, "AXSize") {
        set_geometry(element, "AXSize", SIZE, &size);
    }
}

fn reduce_motion() -> bool {
    autoreleasepool(|_| NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion())
}

unsafe impl Send for AxDesktop {}

fn set_timeout(element: &CFType) -> Result<(), String> {
    wait_up_to(element, APP_TIMEOUT)
}

fn wait_up_to(element: &CFType, seconds: f32) -> Result<(), String> {
    let result = unsafe { AXUIElementSetMessagingTimeout(element.as_CFTypeRef(), seconds) };
    (result == 0)
        .then_some(())
        .ok_or_else(|| format!("Could not set Accessibility timeout ({result})."))
}

fn attribute(element: &CFType, name: &str) -> Result<Option<CFType>, i32> {
    let name = CFString::new(name);
    let mut value = ptr::null();
    let result = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            &raw mut value,
        )
    };
    match result {
        0 if !value.is_null() => Ok(Some(unsafe { CFType::wrap_under_create_rule(value) })),
        0 | -25205 | -25212 => Ok(None),
        code => Err(code),
    }
}

fn focused_window_app(known: &[Known]) -> Option<FocusedWindowApp> {
    let system = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateSystemWide()) };
    set_timeout(&system).ok()?;
    let element = attribute(&system, "AXFocusedApplication").ok()??;
    let ax_type = unsafe { AXUIElementGetTypeID() };
    if element.type_of() != ax_type {
        return None;
    }
    set_timeout(&element).ok()?;
    let window = attribute(&element, "AXFocusedWindow").ok()??;
    if window.type_of() != ax_type {
        return None;
    }
    set_timeout(&window).ok()?;
    if flag(&window, "AXMinimized").ok()? {
        return None;
    }
    let mut pid = 0;
    if unsafe { AXUIElementGetPid(window.as_CFTypeRef(), &raw mut pid) } != 0 {
        return None;
    }
    autoreleasepool(|_| {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
        if app.isHidden() || app.isTerminated() {
            return None;
        }
        if attribute(&system, "AXFocusedApplication").ok()?? != element {
            return None;
        }
        Some(FocusedWindowApp {
            app_ids: Vec::new(),
            window: matching_window(known.iter().filter(|k| k.pid == pid), &window),
            name: app.localizedName().map(|name| name.to_string()),
            bundle_id: app.bundleIdentifier().map(|id| id.to_string()),
        })
    })
}

fn matching_window<'a>(
    mut known: impl Iterator<Item = &'a Known>,
    window: &CFType,
) -> Option<WindowId> {
    let number = window_number(window);
    known
        .find(|k| k.element == *window || (number.is_some() && k.number == number))
        .map(|k| k.id)
}

fn string(element: &CFType, name: &str) -> Result<Option<String>, i32> {
    Ok(attribute(element, name)?
        .and_then(|value| value.downcast::<CFString>())
        .map(|value| value.to_string()))
}

fn flag(element: &CFType, name: &str) -> Result<bool, i32> {
    Ok(attribute(element, name)?
        .and_then(|value| value.downcast::<CFBoolean>())
        .is_some_and(bool::from))
}

fn decode_geometry<T: Default>(value: Option<CFType>, kind: u32) -> Option<T> {
    let value = value?;
    let mut data = T::default();
    let read = unsafe {
        value.type_of() == AXValueGetTypeID()
            && AXValueGetValue(value.as_CFTypeRef(), kind, (&raw mut data).cast())
    };
    read.then_some(data)
}

fn geometry<T: Default>(element: &CFType, name: &str, kind: u32) -> Result<Option<T>, i32> {
    Ok(decode_geometry(attribute(element, name)?, kind))
}

fn settable(element: &CFType, name: &str) -> bool {
    let name = CFString::new(name);
    let mut settable = 0u8;
    let result = unsafe {
        AXUIElementIsAttributeSettable(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            &raw mut settable,
        )
    };
    result == 0 && settable != 0
}

fn set_geometry<T>(element: &CFType, name: &str, kind: u32, data: &T) -> i32 {
    let name = CFString::new(name);
    let value = unsafe { AXValueCreate(kind, (data as *const T).cast()) };
    if value.is_null() {
        return -1;
    }
    unsafe {
        let value = CFType::wrap_under_create_rule(value);
        AXUIElementSetAttributeValue(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            value.as_CFTypeRef(),
        )
    }
}

fn decode_batch_item(raw: CFTypeRef) -> Result<Option<CFType>, i32> {
    if raw.is_null() {
        return Ok(None);
    }
    let value = unsafe { CFType::wrap_under_get_rule(raw) };
    let kind = value.type_of();
    if kind == unsafe { CFNullGetTypeID() } {
        return Ok(None);
    }
    if kind == unsafe { AXValueGetTypeID() }
        && unsafe { AXValueGetType(value.as_CFTypeRef()) } == AX_ERROR_VALUE
    {
        let mut code = 0i32;
        if unsafe { AXValueGetValue(value.as_CFTypeRef(), AX_ERROR_VALUE, (&raw mut code).cast()) }
        {
            return match code {
                0 | ATTRIBUTE_UNSUPPORTED | NO_VALUE => Ok(None),
                other => Err(other),
            };
        }
    }
    Ok(Some(value))
}

fn batch_string(item: Result<Option<CFType>, i32>) -> Result<Option<String>, i32> {
    Ok(item?
        .and_then(|value| value.downcast::<CFString>())
        .map(|value| value.to_string()))
}

fn batch_flag(item: Result<Option<CFType>, i32>) -> Result<bool, i32> {
    Ok(item?
        .and_then(|value| value.downcast::<CFBoolean>())
        .is_some_and(bool::from))
}

fn eligible_from_batch(
    values: &[CFTypeRef],
    overlay: bool,
    mut is_settable: impl FnMut(&str) -> bool,
) -> Result<Option<Rect>, i32> {
    let role = batch_string(decode_batch_item(values[0]))?;
    if role.as_deref() != Some("AXWindow") {
        return Ok(None);
    }
    if !overlay {
        let subrole = batch_string(decode_batch_item(values[1]))?;
        if subrole.as_deref() != Some("AXStandardWindow") {
            return Ok(None);
        }
    }
    let base = if overlay { 1 } else { 2 };
    if batch_flag(decode_batch_item(values[base]))?
        || batch_flag(decode_batch_item(values[base + 1]))?
        || !is_settable("AXPosition")
        || (!overlay && !is_settable("AXSize"))
    {
        return Ok(None);
    }
    let position = decode_geometry::<CGPoint>(decode_batch_item(values[base + 2])?, POSITION);
    let size = decode_geometry::<CGSize>(decode_batch_item(values[base + 3])?, SIZE);
    Ok(position.zip(size).map(|(position, size)| Rect {
        x: position.x.round() as i32,
        y: position.y.round() as i32,
        width: size.width.round() as i32,
        height: size.height.round() as i32,
    }))
}

fn eligible_sequential(window: &CFType, overlay: bool) -> Result<Option<Rect>, i32> {
    if string(window, "AXRole")?.as_deref() != Some("AXWindow")
        || (!overlay && string(window, "AXSubrole")?.as_deref() != Some("AXStandardWindow"))
        || flag(window, "AXMinimized")?
        || flag(window, "AXFullScreen")?
        || !settable(window, "AXPosition")
        || (!overlay && !settable(window, "AXSize"))
    {
        return Ok(None);
    }
    let position = geometry::<CGPoint>(window, "AXPosition", POSITION)?;
    let size = geometry::<CGSize>(window, "AXSize", SIZE)?;
    Ok(position.zip(size).map(|(position, size)| Rect {
        x: position.x.round() as i32,
        y: position.y.round() as i32,
        width: size.width.round() as i32,
        height: size.height.round() as i32,
    }))
}

fn eligible_attributes(overlay: bool) -> CFArray<CFString> {
    if overlay {
        CFArray::from_CFTypes(&[
            CFString::from_static_string("AXRole"),
            CFString::from_static_string("AXMinimized"),
            CFString::from_static_string("AXFullScreen"),
            CFString::from_static_string("AXPosition"),
            CFString::from_static_string("AXSize"),
        ])
    } else {
        CFArray::from_CFTypes(&[
            CFString::from_static_string("AXRole"),
            CFString::from_static_string("AXSubrole"),
            CFString::from_static_string("AXMinimized"),
            CFString::from_static_string("AXFullScreen"),
            CFString::from_static_string("AXPosition"),
            CFString::from_static_string("AXSize"),
        ])
    }
}

fn eligible_with_attributes(
    window: &CFType,
    overlay: bool,
    attributes: &CFArray<CFString>,
) -> Result<Option<Rect>, i32> {
    let mut values: CFArrayRef = ptr::null();
    let result = unsafe {
        AXUIElementCopyMultipleAttributeValues(
            window.as_CFTypeRef(),
            attributes.as_concrete_TypeRef(),
            0,
            &raw mut values,
        )
    };
    if result == 0 && !values.is_null() {
        let array: CFArray<*const c_void> = unsafe { CFArray::wrap_under_create_rule(values) };
        let items = array.get_all_values();
        if items.len() == attributes.len() as usize {
            return eligible_from_batch(&items, overlay, |name| settable(window, name));
        }
        return eligible_sequential(window, overlay);
    }
    // Any failure of the batch call falls back to one-at-a-time reads, so a
    // window is judged exactly as before batching, including which errors
    // skip only that window and which stop the app's scan.
    eligible_sequential(window, overlay)
}

fn eligible(window: &CFType, overlay: bool) -> Result<Option<Rect>, i32> {
    let attributes = eligible_attributes(overlay);
    eligible_with_attributes(window, overlay, &attributes)
}

struct App {
    pid: i32,
    bundle_id: Option<String>,
    name: String,
    hidden: bool,
    overlay: bool,
}

pub(super) fn app_pids() -> Vec<i32> {
    running_apps("").into_iter().map(|app| app.pid).collect()
}

fn running_apps(overlay: &str) -> Vec<App> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter_map(|app| {
                let pid = app.processIdentifier();
                if app.isTerminated() || pid <= 0 || pid as u32 == std::process::id() {
                    return None;
                }
                let bundle_id = app.bundleIdentifier().map(|id| id.to_string());
                let name = app
                    .localizedName()
                    .map(|name| name.to_string())
                    .or_else(|| bundle_id.clone())
                    .unwrap_or_default();
                let overlay = !overlay.is_empty()
                    && (name.eq_ignore_ascii_case(overlay)
                        || bundle_id.as_deref() == Some(overlay));
                if !overlay && app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                    return None;
                }
                Some(App {
                    pid,
                    name,
                    bundle_id,
                    hidden: app.isHidden(),
                    overlay,
                })
            })
            .collect()
    })
}

impl AxDesktop {
    pub(super) fn new(app: tauri::AppHandle) -> Self {
        Self {
            app,
            known: Vec::new(),
            overlay: String::new(),
            next: 0,
            last: HashMap::new(),
            stale: Default::default(),
            complete_snapshot: false,
            patient_until: None,
            glide: Default::default(),
        }
    }

    fn identify(&mut self, pid: i32, element: CFType) -> WindowId {
        if let Some(known) = self
            .known
            .iter()
            .find(|known| known.pid == pid && known.element == element)
        {
            return known.id;
        }
        self.next += 1;
        let number = window_number(&element);
        self.known.push(Known {
            pid,
            element,
            id: self.next,
            number,
        });
        self.next
    }

    fn read_app(&mut self, app: &App, deadline: Instant) -> Result<Vec<Observed>, i32> {
        let element = unsafe {
            let element = AXUIElementCreateApplication(app.pid);
            if element.is_null() {
                return Ok(Vec::new());
            }
            let element = CFType::wrap_under_create_rule(element);
            AXUIElementSetMessagingTimeout(element.as_CFTypeRef(), APP_TIMEOUT);
            element
        };
        let Some(windows) =
            attribute(&element, "AXWindows")?.and_then(|value| value.downcast::<CFArray>())
        else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        let mut identified = Vec::new();
        let mut listed = Vec::new();
        let attributes = eligible_attributes(app.overlay);
        for window in windows.get_all_values() {
            if Instant::now() >= deadline {
                return Err(CANNOT_COMPLETE);
            }
            let window = unsafe {
                if window.is_null() {
                    continue;
                }
                let value = CFType::wrap_under_get_rule(window);
                if value.type_of() != AXUIElementGetTypeID() {
                    continue;
                }
                AXUIElementSetMessagingTimeout(value.as_CFTypeRef(), APP_TIMEOUT);
                value
            };
            listed.push(window.clone());
            match eligible_with_attributes(&window, app.overlay, &attributes) {
                Ok(Some(frame)) => identified.push((window, frame)),
                Ok(None) => {}
                Err(INVALID_ELEMENT) => {}
                Err(code) => return Err(code),
            }
        }
        self.known.retain(|known| {
            known.pid != app.pid
                || listed.contains(&known.element)
                || !matches!(attribute(&known.element, "AXRole"), Err(INVALID_ELEMENT))
        });
        for (window, frame) in identified {
            let id = self.identify(app.pid, window);
            found.push(Observed {
                app_ids: Vec::new(),
                id,
                bundle_id: app.bundle_id.clone(),
                app_name: app.name.clone(),
                frame,
            });
        }
        Ok(found)
    }
}

fn process_start(pid: i32) -> Result<Option<(u64, u64)>, String> {
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let count = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if count == size {
        let info = unsafe { info.assume_init() };
        return Ok(Some((info.pbi_start_tvsec, info.pbi_start_tvusec)));
    }
    if unsafe { libc::kill(pid, 0) } == -1
        && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    {
        return Ok(None);
    }
    Err("Could not verify the original app process.".into())
}

fn server_has_window(number: u32) -> Option<bool> {
    use core_graphics::window::{create_window_list, kCGNullWindowID, kCGWindowListOptionAll};
    let numbers = create_window_list(kCGWindowListOptionAll, kCGNullWindowID)?;
    (!numbers.is_empty()).then(|| numbers.iter().any(|candidate| *candidate == number))
}

type NumberedWindow<T> = Result<(T, Option<u32>, Option<String>), IdentityError>;

fn match_number<T>(
    identity: &Identity,
    windows: impl Iterator<Item = NumberedWindow<T>>,
    server: impl FnOnce(u32) -> Option<bool>,
) -> Result<Option<T>, IdentityError> {
    let mut found = None;
    let mut conflict = false;
    for window in windows {
        let (element, number, identifier) = window?;
        if number == Some(identity.number) {
            conflict |= identifier.as_deref().unwrap_or_default() != identity.identifier;
            conflict |= found.replace(element).is_some();
        } else if number.is_none() {
            conflict = true;
        }
    }
    if !conflict {
        if found.is_some() {
            return Ok(found);
        }
        match server(identity.number) {
            Some(false) => return Ok(None),
            None => {
                return Err(IdentityError::Read(
                    "Could not read the window server's window list.".into(),
                ));
            }
            Some(true) => {}
        }
    }
    Err(identity.refusal("The original window could not be identified."))
}

fn in_original_process<T>(
    identity: &Identity,
    mut start: impl FnMut(i32) -> Result<Option<(u64, u64)>, String>,
    lookup: impl FnOnce() -> Result<Option<T>, IdentityError>,
) -> Result<Option<T>, IdentityError> {
    if start(identity.pid)? != Some(identity.started) {
        return Ok(None);
    }
    let window = lookup()?;
    if start(identity.pid)? != Some(identity.started) {
        return Ok(None);
    }
    Ok(window)
}

fn identity_window(
    identity: &Identity,
    patient: bool,
) -> Result<Option<(CFType, Rect)>, IdentityError> {
    if !unsafe { AXIsProcessTrusted() } {
        return Err(IdentityError::Read(ACCESSIBILITY.into()));
    }
    in_original_process(identity, process_start, || {
        eligible_identity_window(identity, patient)
    })
}

fn eligible_identity_window(
    identity: &Identity,
    patient: bool,
) -> Result<Option<(CFType, Rect)>, IdentityError> {
    let eligible_app = autoreleasepool(|_| {
        objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(identity.pid)
            .is_some_and(|app| {
                !app.isHidden()
                    && !app.isTerminated()
                    && app
                        .bundleIdentifier()
                        .is_some_and(|bundle| bundle.to_string() == identity.bundle_id)
            })
    });
    if !eligible_app {
        return Err(
            identity.refusal("The original app is not currently eligible for Workspace recovery.")
        );
    }
    let unavailable =
        || IdentityError::Read("Could not read the original app's Accessibility windows.".into());
    let (timeout, time) = if patient {
        (PATIENT_TIMEOUT, PATIENT_TIME)
    } else {
        (APP_TIMEOUT, READ_TIME)
    };
    let deadline = Instant::now() + time;
    let element = unsafe {
        let element = AXUIElementCreateApplication(identity.pid);
        if element.is_null() {
            return Err(unavailable());
        }
        CFType::wrap_under_create_rule(element)
    };
    wait_up_to(&element, timeout)?;
    let windows = attribute(&element, "AXWindows")
        .map_err(|_| unavailable())?
        .and_then(|value| value.downcast::<CFArray>())
        .ok_or_else(unavailable)?;
    let candidates = windows.get_all_values().into_iter().map(|raw| {
        if Instant::now() >= deadline || raw.is_null() {
            return Err(unavailable());
        }
        let element = unsafe { CFType::wrap_under_get_rule(raw) };
        if element.type_of() != unsafe { AXUIElementGetTypeID() } {
            return Err(unavailable());
        }
        wait_up_to(&element, timeout)?;
        let identifier = string(&element, "AXIdentifier").map_err(|_| unavailable())?;
        let number = read_window_number(&element, Some(identity.number))?;
        Ok((element, number, identifier))
    });
    let Some(element) = match_number(identity, candidates, server_has_window)? else {
        return Ok(None);
    };
    let frame = eligible(&element, false)
        .map_err(|_| unavailable())?
        .ok_or_else(|| {
            identity.refusal("The original window is minimised, fullscreen or otherwise protected.")
        })?;
    Ok(Some((element, frame)))
}

fn display_topology() -> Result<Topology, String> {
    let mut displays = [0; 32];
    let mut count = 0;
    let result =
        unsafe { CGGetOnlineDisplayList(displays.len() as u32, displays.as_mut_ptr(), &mut count) };
    if result != 0 || count == 0 || count as usize >= displays.len() {
        return Err("Could not read every connected display.".into());
    }
    let mut topology = Vec::new();
    for &id in &displays[..count as usize] {
        let display = core_graphics::display::CGDisplay::new(id);
        if !display.is_active()
            || display.mirrors_display() != 0
            || (display.is_in_hw_mirror_set() && display.primary_display() != id)
        {
            continue;
        }
        let bounds = display.bounds();
        let x = bounds.origin.x.floor() as i32;
        let y = bounds.origin.y.floor() as i32;
        let right = (bounds.origin.x + bounds.size.width).ceil() as i32;
        let bottom = (bounds.origin.y + bounds.size.height).ceil() as i32;
        if right <= x || bottom <= y {
            return Err("A connected display has invalid bounds.".into());
        }
        topology.push((
            id,
            Rect {
                x,
                y,
                width: right - x,
                height: bottom - y,
            },
        ));
    }
    if topology.is_empty() {
        return Err("No drawable display is available for desk recovery.".into());
    }
    topology.sort_unstable_by_key(|&(id, _)| id);
    Ok(topology)
}

impl Desktop for AxDesktop {
    fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        self.known
            .iter()
            .map(|known| (known.id, WindowHandle::new(known.element.clone())))
            .collect()
    }

    fn identify(&mut self, pid: i32, window: &WindowHandle) -> Result<WindowId, String> {
        let element = window
            .native::<CFType>()
            .ok_or("Window identity is unavailable.")?;
        Ok(AxDesktop::identify(self, pid, element.clone()))
    }

    fn isolation_topology(&self) -> Result<Topology, String> {
        display_topology()
    }

    fn recovery_topology(&self) -> Result<Topology, String> {
        display_topology()
    }

    fn fresh_isolation_snapshot(&self) -> bool {
        self.complete_snapshot
    }

    fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
        let unavailable = |number| IdentityError::Window {
            number,
            reason: "This window has no recoverable Accessibility identity.",
        };
        let known = self
            .known
            .iter()
            .find(|known| known.id == id)
            .ok_or_else(|| unavailable(None))?;
        let unavailable = || unavailable(known.number);
        let started = process_start(known.pid)?.ok_or_else(unavailable)?;
        let identifier = string(&known.element, "AXIdentifier")
            .map_err(|code| format!("Could not read the Accessibility identifier ({code})."))?
            .unwrap_or_default();
        let bundle_id = autoreleasepool(|_| {
            objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(known.pid)
                .and_then(|app| app.bundleIdentifier())
                .map(|id| id.to_string())
        })
        .ok_or_else(unavailable)?;
        let number = read_window_number(&known.element, known.number)?.ok_or_else(unavailable)?;
        let unavailable = || IdentityError::Window {
            number: Some(number),
            reason: "This window has no recoverable Accessibility identity.",
        };
        if known.number.is_some_and(|original| original != number) {
            return Err(unavailable());
        }
        match server_has_window(number) {
            Some(true) => {}
            Some(false) => return Err(unavailable()),
            None => {
                return Err(IdentityError::Read(
                    "Could not read the window server's window list.".into(),
                ));
            }
        }
        Ok(Identity {
            pid: known.pid,
            started,
            bundle_id,
            identifier,
            number,
        })
    }

    fn resolve_isolation(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        loop {
            let patient = self
                .patient_until
                .is_some_and(|until| Instant::now() < until);
            match identity_window(identity, patient) {
                Err(IdentityError::Read(_)) if patient => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                found => {
                    return Ok(found?
                        .map(|(element, frame)| (self.identify(identity.pid, element), frame)));
                }
            }
        }
    }

    fn isolation_window_visible(&self, identity: &Identity, topology: &Topology) -> bool {
        server_window_frame(identity.number, Some(identity.pid))
            .is_some_and(|frame| !super::isolation::hidden(frame, topology))
    }

    fn complete_windows(&mut self) -> Result<Vec<Observed>, String> {
        let deadline = Instant::now() + PATIENT_TIME;
        loop {
            let windows = self.windows()?;
            if self.complete_snapshot {
                self.patient_until = Some(Instant::now() + 2 * PATIENT_TIME);
                return Ok(windows);
            }
            if Instant::now() >= deadline {
                return Ok(windows);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        self.complete_snapshot = false;
        if !unsafe { AXIsProcessTrusted() } {
            return Err(ACCESSIBILITY.into());
        }
        let deadline = Instant::now() + READ_TIME;
        let apps = running_apps(&self.overlay);
        self.known
            .retain(|known| apps.iter().any(|app| app.pid == known.pid));
        let mut last = HashMap::new();
        let mut out = Vec::new();
        self.stale.clear();
        let mut complete = true;
        for app in apps.iter().filter(|app| !app.hidden) {
            let read = if Instant::now() < deadline {
                self.read_app(app, deadline)
            } else {
                Err(CANNOT_COMPLETE)
            };
            let windows = match read {
                Ok(windows) => windows,
                Err(API_DISABLED) => return Err(ACCESSIBILITY.into()),
                Err(_) => {
                    complete = false;
                    let cached = self.last.get(&app.pid).cloned().unwrap_or_default();
                    self.stale.extend(cached.iter().map(|w| w.id));
                    cached
                }
            };
            out.extend(windows.iter().cloned());
            last.insert(app.pid, windows);
        }
        self.last = last;
        self.complete_snapshot = complete;
        Ok(out)
    }

    fn finished_glides(&mut self) -> Vec<(WindowId, Rect)> {
        self.glide
            .lock()
            .map(|mut glide| std::mem::take(&mut glide.finished))
            .unwrap_or_default()
    }

    fn gliding(&self) -> std::collections::BTreeSet<WindowId> {
        self.glide
            .lock()
            .map(|glide| glide.windows.keys().copied().collect())
            .unwrap_or_default()
    }

    fn stale(&self) -> std::collections::BTreeSet<WindowId> {
        self.stale.clone()
    }

    fn known_ids(&self) -> Option<std::collections::BTreeSet<WindowId>> {
        Some(self.known.iter().map(|w| w.id).collect())
    }

    fn set_overlay(&mut self, overlay: &str) {
        if self.overlay != overlay {
            self.overlay = overlay.to_owned();
            self.last.clear();
        }
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
        let known = self
            .known
            .iter()
            .find(|k| k.id == id)
            .ok_or("The window has closed.")?;
        autoreleasepool(|_| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(known.pid)
                .ok_or("The application has closed.")?;
            if !front_window(known.pid, &known.element) {
                #[allow(deprecated)]
                app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
            }
            let raised = unsafe {
                AXUIElementSetAttributeValue(
                    known.element.as_CFTypeRef(),
                    CFString::new("AXMain").as_concrete_TypeRef(),
                    CFBoolean::true_value().as_CFTypeRef(),
                );
                AXUIElementPerformAction(
                    known.element.as_CFTypeRef(),
                    CFString::new("AXRaise").as_concrete_TypeRef(),
                )
            };
            if raised == API_DISABLED {
                return Err(ACCESSIBILITY.into());
            }
            let deadline = Instant::now() + Duration::from_millis(350);
            while self.focused().ok() != Some(id) {
                if Instant::now() >= deadline {
                    return Err("The requested window did not receive focus.".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(())
        })
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        let known = self
            .known
            .iter()
            .find(|k| k.id == id)
            .ok_or("The window has closed.")?;
        if front_window(known.pid, &known.element) {
            let deadline = Instant::now() + Duration::from_millis(200);
            while Instant::now() < deadline
                && autoreleasepool(|_| {
                    NSWorkspace::sharedWorkspace()
                        .frontmostApplication()
                        .map(|app| app.processIdentifier())
                }) != Some(known.pid)
            {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let result = unsafe {
            AXUIElementPerformAction(
                known.element.as_CFTypeRef(),
                CFString::new("AXRaise").as_concrete_TypeRef(),
            )
        };
        match result {
            0 => Ok(()),
            API_DISABLED => Err(ACCESSIBILITY.into()),
            _ => Err("The window did not rise.".into()),
        }
    }

    fn focused(&self) -> Result<WindowId, String> {
        let system = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateSystemWide()) };
        set_timeout(&system)?;
        if let Some(app) = attribute(&system, "AXFocusedApplication").ok().flatten() {
            set_timeout(&app)?;
            for name in ["AXFocusedWindow", "AXMainWindow"] {
                if let Some(id) = attribute(&app, name)
                    .ok()
                    .flatten()
                    .and_then(|window| matching_window(self.known.iter(), &window))
                {
                    return Ok(id);
                }
            }
        }
        let pid = autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| app.processIdentifier())
        })
        .ok_or("No focused application.")?;
        let number = front_window_number(pid).ok_or("No focused window.")?;
        self.known
            .iter()
            .find(|k| k.pid == pid && k.number == Some(number))
            .map(|k| k.id)
            .ok_or_else(|| "Focus an eligible visible window first.".into())
    }
    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        focused_window_app(&self.known)
    }
    fn focus_owner(&self) -> Option<super::FocusOwner> {
        use objc2_app_kit::NSApplicationActivationPolicy;
        let app = autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
                .map(|app| app.processIdentifier())
                .filter(|pid| u32::try_from(*pid) != Ok(std::process::id()))
        })?;
        let element = unsafe { AXUIElementCreateApplication(app) };
        if element.is_null() {
            return None;
        }
        let element = unsafe { CFType::wrap_under_create_rule(element) };
        set_timeout(&element).ok()?;
        let window = attribute(&element, "AXFocusedWindow")
            .ok()
            .flatten()
            .and_then(|window| {
                matching_window(self.known.iter().filter(|known| known.pid == app), &window)
            });
        Some(super::FocusOwner { app, window })
    }
    fn app_shown(&self, pid: i32) -> bool {
        autoreleasepool(|_| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .is_some_and(|app| !app.isHidden() && !app.isTerminated())
        })
    }
    fn pointer(&self) -> Option<(i32, i32)> {
        pointer_position()
    }
    fn button_down(&self) -> bool {
        super::watch::button_down()
    }
    fn window_number(&self, id: WindowId) -> Option<u32> {
        self.known.iter().find(|k| k.id == id)?.number
    }
    fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
        use core_graphics::window::{
            create_window_list, kCGNullWindowID, kCGWindowListOptionOnScreenOnly,
        };
        let numbers: HashMap<_, _> = candidates
            .iter()
            .filter_map(|&id| Some((self.window_number(id)?, id)))
            .collect();
        if numbers.is_empty() {
            return None;
        }
        let order = create_window_list(kCGWindowListOptionOnScreenOnly, kCGNullWindowID)?;
        order
            .iter()
            .find_map(|number| numbers.get(&*number).copied())
    }
    fn drag_frame(&self, id: WindowId) -> Option<Rect> {
        self.window_number(id)
            .and_then(server_frame)
            .or_else(|| self.live_frame(id).ok())
    }
    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        let known = self
            .known
            .iter()
            .find(|k| k.id == id)
            .ok_or("Window closed.")?;
        let visible = autoreleasepool(|_| {
            objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(known.pid)
                .is_some_and(|app| !app.isHidden() && !app.isTerminated())
        });
        if !visible {
            return Err("Window is no longer visible.".into());
        }
        eligible(&known.element, false)
            .ok()
            .flatten()
            .ok_or("Could not confirm the window's current frame.".into())
    }
    fn close(&self, id: WindowId) -> Result<(), String> {
        let known = self
            .known
            .iter()
            .find(|k| k.id == id)
            .ok_or("Window closed.")?;
        let button = attribute(&known.element, "AXCloseButton")
            .ok()
            .flatten()
            .ok_or("Window has no close button.")?;
        set_timeout(&button)?;
        let result = unsafe {
            AXUIElementPerformAction(
                button.as_CFTypeRef(),
                CFString::new("AXPress").as_concrete_TypeRef(),
            )
        };
        (result == 0)
            .then_some(())
            .ok_or_else(|| "Window refused to close.".into())
    }
    fn apply(&mut self, moves: &[Move]) {
        let _layout_change = (!moves.is_empty()).then(|| begin_layout_change(&self.app));
        let _ = self.place(moves);
    }

    fn layout_change(&self) -> Option<LayoutChange> {
        Some(begin_layout_change(&self.app))
    }

    fn place(&mut self, moves: &[Move]) -> Result<(), String> {
        let mut error = None;
        for m in moves {
            let Some(known) = self.known.iter().find(|known| known.id == m.id) else {
                continue;
            };
            let mut guard = self.glide.lock().ok();
            if let Some(glide) = guard.as_mut() {
                glide.stop(m.id);
            }
            if let Some(declined) = place_window(known.pid, &known.element, m.frame)? {
                error = Some(declined);
            }
        }
        error.map_or(Ok(()), Err)
    }

    fn apply_animated(&mut self, moves: &[Move], animation: &AnimationConfig) {
        if moves.is_empty() {
            return;
        }
        if !animation.enabled() || reduce_motion() {
            self.apply(moves);
            return;
        }
        let layout_change = begin_layout_change(&self.app);
        let now = Instant::now();
        let mut instant = Vec::new();
        for m in moves {
            let Some(known) = self.known.iter().find(|known| known.id == m.id) else {
                continue;
            };
            let Ok(Some(live)) = eligible(&known.element, false) else {
                instant.push(*m);
                continue;
            };
            let Ok(mut glide) = self.glide.lock() else {
                instant.push(*m);
                continue;
            };
            glide.config = animation.clone();
            glide.begin(m.id, known.pid, known.element.clone(), live, m.frame, now);
        }
        if !instant.is_empty() {
            self.apply(&instant);
        }
        Glide::run(&self.glide, layout_change);
    }
}

fn place_window(pid: i32, element: &CFType, frame: Rect) -> Result<Option<String>, String> {
    let mut error = None;
    let position = CGPoint::new(f64::from(frame.x), f64::from(frame.y));
    let size = CGSize::new(f64::from(frame.width), f64::from(frame.height));
    let app = unsafe {
        let app = AXUIElementCreateApplication(pid);
        (!app.is_null()).then(|| {
            let app = CFType::wrap_under_create_rule(app);
            AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), APP_TIMEOUT);
            app
        })
    };
    let enhanced = app
        .as_ref()
        .filter(|app| flag(app, "AXEnhancedUserInterface").unwrap_or(false));
    let enhance = |on: bool| {
        if let Some(app) = enhanced {
            unsafe {
                AXUIElementSetAttributeValue(
                    app.as_CFTypeRef(),
                    CFString::new("AXEnhancedUserInterface").as_concrete_TypeRef(),
                    CFBoolean::from(on).as_CFTypeRef(),
                );
            }
        }
    };
    enhance(false);
    let resizable = settable(element, "AXSize");
    let resize = |size: &CGSize| {
        if resizable {
            set_geometry(element, "AXSize", SIZE, size)
        } else {
            0
        }
    };
    resize(&size);
    let mut reposition = set_geometry(element, "AXPosition", POSITION, &position);
    let mut resized = resize(&size);
    if resizable
        && let Ok(Some(now)) = geometry::<CGSize>(element, "AXSize", SIZE)
        && now.height > size.height + 2.0
    {
        resize(&CGSize::new(now.width, (size.height / 2.0).round()));
        resized = resize(&size);
        reposition = set_geometry(element, "AXPosition", POSITION, &position);
    }
    enhance(true);
    for code in [resized, reposition] {
        match code {
            0 | INVALID_ELEMENT => {}
            API_DISABLED => return Err(ACCESSIBILITY.into()),
            _ => {
                error = Some(format!(
                    "An application declined window placement (AX {code})."
                ))
            }
        }
    }
    Ok(error)
}

fn cg_window_frame(
    info: &core_foundation::dictionary::CFDictionary<CFString, CFType>,
    key: &CFString,
) -> Option<Rect> {
    use core_foundation::dictionary::CFDictionary;
    use core_graphics::geometry::CGRect;
    let bounds = info.find(key)?.downcast::<CFDictionary>()?;
    let mut frame = CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(0.0, 0.0));
    unsafe { CGRectMakeWithDictionaryRepresentation(bounds.as_concrete_TypeRef(), &raw mut frame) }
        .then(|| Rect {
            x: frame.origin.x.round() as i32,
            y: frame.origin.y.round() as i32,
            width: frame.size.width.round() as i32,
            height: frame.size.height.round() as i32,
        })
}

pub(super) fn server_frame(number: u32) -> Option<Rect> {
    server_window_frame(number, None)
}

fn server_window_frame(number: u32, visible_owner: Option<i32>) -> Option<Rect> {
    use core_foundation::{dictionary::CFDictionary, number::CFNumber};
    use core_graphics::window::{
        copy_window_info, kCGWindowBounds, kCGWindowIsOnscreen, kCGWindowListOptionIncludingWindow,
        kCGWindowOwnerPID,
    };
    let list = copy_window_info(kCGWindowListOptionIncludingWindow, number)?;
    let item = *list.get(0)?;
    if item.is_null() {
        return None;
    }
    let info: CFDictionary<CFString, CFType> =
        unsafe { CFDictionary::wrap_under_get_rule(item.cast()) };
    if let Some(pid) = visible_owner {
        let owner = unsafe { CFString::wrap_under_get_rule(kCGWindowOwnerPID) };
        let onscreen = unsafe { CFString::wrap_under_get_rule(kCGWindowIsOnscreen) };
        if info.find(&owner)?.downcast::<CFNumber>()?.to_i64()? != i64::from(pid)
            || !bool::from(info.find(&onscreen)?.downcast::<CFBoolean>()?)
        {
            return None;
        }
    }
    let key = unsafe { CFString::wrap_under_get_rule(kCGWindowBounds) };
    cg_window_frame(&info, &key)
}

pub(super) fn zone_reference_windows(area: Rect) -> Vec<super::zone_overlay::ZoneReferenceWindow> {
    use core_foundation::{dictionary::CFDictionary, number::CFNumber};
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer,
        kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
    };

    let apps: HashMap<_, _> = running_apps("")
        .into_iter()
        .filter(|app| !app.hidden)
        .map(|app| (i64::from(app.pid), app.name))
        .collect();
    let Some(list) = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    ) else {
        return Vec::new();
    };
    let (owner, layer, bounds) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowBounds),
        )
    };
    list.get_all_values()
        .into_iter()
        .filter_map(|item| {
            if item.is_null() {
                return None;
            }
            let info: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_get_rule(item.cast()) };
            let int = |key: &CFString| info.find(key)?.downcast::<CFNumber>()?.to_i64();
            if int(&layer)? != 0 {
                return None;
            }
            let app = apps.get(&int(&owner)?)?.clone();
            let frame = cg_window_frame(&info, &bounds)?;
            let overlap = (frame.x + frame.width).min(area.x + area.width) - frame.x.max(area.x);
            let height = (frame.y + frame.height).min(area.y + area.height) - frame.y.max(area.y);
            (overlap >= 32 && height >= 32)
                .then_some(super::zone_overlay::ZoneReferenceWindow { app, frame })
        })
        .take(128)
        .collect()
}

pub(crate) fn pointer_position() -> Option<(i32, i32)> {
    use core_graphics::event::CGEvent;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let at = CGEvent::new(source).ok()?.location();
    Some((at.x.round() as i32, at.y.round() as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(identifier: &str) -> Identity {
        Identity {
            pid: 17,
            started: (5, 6),
            bundle_id: "org.test.App".into(),
            identifier: identifier.into(),
            number: 42,
        }
    }

    #[test]
    fn window_number_read_errors_distinguish_an_unverifiable_window_from_permission_loss() {
        assert!(matches!(
            window_number_result(CANNOT_COMPLETE, 0, Some(42)),
            Err(IdentityError::Window {
                number: Some(42),
                ..
            })
        ));
        assert!(matches!(
            window_number_result(API_DISABLED, 0, Some(42)),
            Err(IdentityError::Read(reason)) if reason == ACCESSIBILITY
        ));
    }

    #[test]
    fn shared_identifiers_match_by_number_in_either_order() {
        for identifier in ["FinderWindow", "_NS:31"] {
            let key = key(identifier);
            for numbers in [[41, 42], [42, 41]] {
                let elements = numbers
                    .into_iter()
                    .map(|n| Ok(((n, "Untitled"), Some(n), Some(identifier.into()))));
                assert_eq!(
                    match_number(&key, elements, |_| unreachable!()).unwrap(),
                    Some((42, "Untitled"))
                );
            }
        }
    }

    #[test]
    fn only_complete_agreement_can_identify_or_retire_a_window() {
        let key = key("_NS:31");
        let lookup = |rows: &[(Option<u32>, &str)], server| {
            match_number(
                &key,
                rows.iter().map(|&(n, id)| Ok(((), n, Some(id.into())))),
                |_| server,
            )
        };
        assert!(lookup(&[(Some(42), "another")], Some(false)).is_err());
        assert!(lookup(&[(Some(42), "_NS:31"); 2], Some(true)).is_err());
        assert!(lookup(&[(None, "_NS:31")], Some(false)).is_err());
        assert!(lookup(&[(Some(41), "_NS:31")], Some(true)).is_err());
        assert!(lookup(&[], None).is_err());
        assert_eq!(lookup(&[(Some(41), "_NS:31")], Some(false)).unwrap(), None);
        let error = IdentityError::Read("AX read failed".into());
        assert!(matches!(
            match_number(
                &key,
                [Ok(((), Some(42), Some("_NS:31".into()))), Err(error)].into_iter(),
                |_| unreachable!()
            ),
            Err(IdentityError::Read(_))
        ));
    }

    #[test]
    fn a_window_without_an_identifier_matches_by_number_alone() {
        let key = key("");
        let rows = |identifiers: [Option<&str>; 2]| {
            [41, 42]
                .into_iter()
                .zip(identifiers)
                .map(|(n, id)| Ok((n, Some(n), id.map(String::from))))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            match_number(&key, rows([None, None]).into_iter(), |_| unreachable!()).unwrap(),
            Some(42)
        );
        assert_eq!(
            match_number(&key, rows([None, Some("")]).into_iter(), |_| unreachable!()).unwrap(),
            Some(42)
        );
        assert!(
            match_number(&key, rows([None, Some("Main")]).into_iter(), |_| Some(true)).is_err()
        );
    }

    #[test]
    fn a_reused_pid_never_resolves_the_old_window() {
        let key = key("FinderWindow");
        let reused = Some((10, 0));
        assert_eq!(
            in_original_process::<()>(&key, |_| Ok(reused), || unreachable!()).unwrap(),
            None
        );
        let mut starts = [Some(key.started), reused].into_iter();
        assert_eq!(
            in_original_process(&key, |_| Ok(starts.next().unwrap()), || Ok(Some(42))).unwrap(),
            None
        );
    }

    #[test]
    fn batched_eligibility_matches_sequential_rules_and_error_short_circuiting() {
        let make_ax_val = |kind: u32, data: *const c_void| unsafe {
            CFType::wrap_under_create_rule(AXValueCreate(kind, data))
        };
        let point = CGPoint::new(10.4, 20.6);
        let size = CGSize::new(800.2, 600.8);
        let pos_val = make_ax_val(POSITION, (&raw const point).cast());
        let size_val = make_ax_val(SIZE, (&raw const size).cast());
        let unsupported_code = ATTRIBUTE_UNSUPPORTED;
        let unsupported = make_ax_val(AX_ERROR_VALUE, (&raw const unsupported_code).cast());
        let api_disabled_code = API_DISABLED;
        let api_disabled = make_ax_val(AX_ERROR_VALUE, (&raw const api_disabled_code).cast());
        let role_window = CFString::new("AXWindow").as_CFType();
        let role_button = CFString::new("AXButton").as_CFType();
        let subrole_std = CFString::new("AXStandardWindow").as_CFType();
        let subrole_dialog = CFString::new("AXDialog").as_CFType();
        let f = CFBoolean::false_value().as_CFType();
        let t = CFBoolean::true_value().as_CFType();

        let standard = [
            role_window.as_CFTypeRef(),
            subrole_std.as_CFTypeRef(),
            f.as_CFTypeRef(),
            unsupported.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(
            eligible_from_batch(&standard, false, |_| true),
            Ok(Some(Rect {
                x: 10,
                y: 21,
                width: 800,
                height: 601,
            }))
        );
        assert_eq!(
            eligible_from_batch(&standard, false, |attr| attr != "AXSize"),
            Ok(None)
        );

        let overlay = [
            role_window.as_CFTypeRef(),
            f.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(
            eligible_from_batch(&overlay, true, |attr| attr == "AXPosition"),
            Ok(Some(Rect {
                x: 10,
                y: 21,
                width: 800,
                height: 601,
            }))
        );

        let dialog = [
            role_window.as_CFTypeRef(),
            subrole_dialog.as_CFTypeRef(),
            f.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(eligible_from_batch(&dialog, false, |_| true), Ok(None));

        let minimized = [
            role_window.as_CFTypeRef(),
            subrole_std.as_CFTypeRef(),
            t.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(eligible_from_batch(&minimized, false, |_| true), Ok(None));

        let short_circuited = [
            role_button.as_CFTypeRef(),
            api_disabled.as_CFTypeRef(),
            api_disabled.as_CFTypeRef(),
            api_disabled.as_CFTypeRef(),
            ptr::null(),
            ptr::null(),
        ];
        assert_eq!(
            eligible_from_batch(&short_circuited, false, |_| unreachable!()),
            Ok(None)
        );

        let errored = [
            role_window.as_CFTypeRef(),
            subrole_std.as_CFTypeRef(),
            api_disabled.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(
            eligible_from_batch(&errored, false, |_| true),
            Err(API_DISABLED)
        );
    }
}
