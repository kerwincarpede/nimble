use std::{
    cell::RefCell, collections::HashMap, ffi::c_void, fs, io::BufReader, path::Path,
    process::Command, ptr, time::Duration,
};

use core_foundation::{
    array::CFArray,
    base::{CFType, CFTypeID, CFTypeRef, TCFType},
    boolean::CFBoolean,
    dictionary::{CFDictionary, CFDictionaryRef},
    number::CFNumber,
    string::{CFString, CFStringRef},
};
use core_graphics::{
    display::CGDisplay,
    event::{
        CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGKeyCode, CGMouseButton, KeyCode,
    },
    event_source::{CGEventSource, CGEventSourceStateID},
    geometry::{CGPoint, CGRect, CGSize},
    window::{
        copy_window_info, kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowIsOnscreen,
        kCGWindowLayer, kCGWindowListExcludeDesktopElements, kCGWindowListOptionAll,
        kCGWindowListOptionOnScreenOnly, kCGWindowName, kCGWindowNumber, kCGWindowOwnerName,
        kCGWindowOwnerPID,
    },
};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::NSString;

use crate::session::{Frame, Image, wait_until};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementGetPid(element: CFTypeRef, pid: *mut i32) -> i32;
    fn AXUIElementGetTypeID() -> CFTypeID;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetTypeID() -> CFTypeID;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, data: *mut c_void) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNotificationCenterGetDistributedCenter() -> *const c_void;
    fn CFNotificationCenterPostNotification(
        center: *const c_void,
        name: CFStringRef,
        object: *const c_void,
        user_info: CFDictionaryRef,
        deliver_immediately: u8,
    );
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRectMakeWithDictionaryRepresentation(
        dictionary: CFDictionaryRef,
        rect: *mut CGRect,
    ) -> bool;
}

const AX_TIMEOUT: f32 = 1.0;
const CLICK_GAP: Duration = Duration::from_millis(600);
const POSITION: u32 = 1;
const SIZE: u32 = 2;
const LEFT_COMMAND_FLAG: u64 = 0x08;
const RIGHT_CONTROL_FLAG: u64 = 0x2000;
const NON_COALESCED_FLAG: u64 = 0x100;

pub struct System {
    windows: RefCell<HashMap<String, (i32, i64)>>,
}

pub fn announce_menu_bar_change() {
    let name = CFString::new("AppleInterfaceMenuBarHidingChangedNotification");
    unsafe {
        CFNotificationCenterPostNotification(
            CFNotificationCenterGetDistributedCenter(),
            name.as_concrete_TypeRef(),
            ptr::null(),
            ptr::null(),
            1,
        );
    }
}

fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let key = CFString::new(name);
    let mut value = ptr::null();
    let status = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            key.as_concrete_TypeRef(),
            &raw mut value,
        )
    };
    if status == 0 && !value.is_null() {
        Some(unsafe { CFType::wrap_under_create_rule(value) })
    } else {
        None
    }
}

fn ax_string(element: &CFType, name: &str) -> Option<String> {
    attribute(element, name)?
        .downcast::<CFString>()
        .map(|text| text.to_string())
}

fn ax_frame(element: &CFType) -> Option<Frame> {
    let position = attribute(element, "AXPosition")?;
    let size = attribute(element, "AXSize")?;
    if position.type_of() != unsafe { AXValueGetTypeID() }
        || size.type_of() != unsafe { AXValueGetTypeID() }
    {
        return None;
    }
    let mut point = CGPoint::new(0.0, 0.0);
    let mut extent = CGSize::new(0.0, 0.0);
    let ok = unsafe {
        AXValueGetValue(position.as_CFTypeRef(), POSITION, (&raw mut point).cast())
            && AXValueGetValue(size.as_CFTypeRef(), SIZE, (&raw mut extent).cast())
    };
    ok.then_some(Frame {
        x: point.x.round() as i32,
        y: point.y.round() as i32,
        width: extent.width.round() as i32,
        height: extent.height.round() as i32,
    })
}

fn regular_app_pids() -> Vec<i32> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| {
                !app.isTerminated()
                    && app.activationPolicy() == NSApplicationActivationPolicy::Regular
                    && app.processIdentifier() > 0
            })
            .map(|app| app.processIdentifier())
            .collect()
    })
}

fn window_info(options: u32) -> Vec<CFDictionary<CFString, CFType>> {
    let Some(list) = copy_window_info(
        options | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    ) else {
        return Vec::new();
    };
    list.get_all_values()
        .into_iter()
        .filter(|raw| !raw.is_null())
        .map(|raw| unsafe { CFDictionary::wrap_under_get_rule(raw.cast()) })
        .collect()
}

fn window_string(info: &CFDictionary<CFString, CFType>, key: CFStringRef) -> Option<String> {
    let key = unsafe { CFString::wrap_under_get_rule(key) };
    info.find(&key)
        .and_then(|value| value.downcast::<CFString>())
        .map(|text| text.to_string())
}

fn window_frame(info: &CFDictionary<CFString, CFType>) -> Option<Frame> {
    let bounds = unsafe { CFString::wrap_under_get_rule(kCGWindowBounds) };
    let dict = info.find(&bounds)?.downcast::<CFDictionary>()?;
    let mut rect = CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(0.0, 0.0));
    unsafe { CGRectMakeWithDictionaryRepresentation(dict.as_concrete_TypeRef(), &raw mut rect) }
        .then_some(Frame {
            x: rect.origin.x.round() as i32,
            y: rect.origin.y.round() as i32,
            width: rect.size.width.round() as i32,
            height: rect.size.height.round() as i32,
        })
}

fn window_number(info: &CFDictionary<CFString, CFType>, key: CFStringRef) -> Option<i64> {
    let key = unsafe { CFString::wrap_under_get_rule(key) };
    info.find(&key)?.downcast::<CFNumber>()?.to_i64()
}

fn window_identity(info: &CFDictionary<CFString, CFType>) -> Option<(i32, i64)> {
    let pid = i32::try_from(window_number(info, unsafe { kCGWindowOwnerPID })?).ok()?;
    Some((pid, window_number(info, unsafe { kCGWindowNumber })?))
}

fn focused_ax() -> Option<(i32, Option<CFType>)> {
    let raw = unsafe { AXUIElementCreateSystemWide() };
    if raw.is_null() {
        return None;
    }
    let root = unsafe { CFType::wrap_under_create_rule(raw) };
    unsafe { AXUIElementSetMessagingTimeout(root.as_CFTypeRef(), AX_TIMEOUT) };
    let app = attribute(&root, "AXFocusedApplication")?;
    let mut pid = 0;
    (unsafe { AXUIElementGetPid(app.as_CFTypeRef(), &raw mut pid) } == 0)
        .then(|| (pid, attribute(&app, "AXFocusedWindow")))
}

fn active_fixture(pid: i32) -> bool {
    autoreleasepool(|_| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .is_some_and(|app| app.isActive() && !app.isHidden() && !app.isTerminated())
    })
}

fn find_ax_window(title: &str, server: Option<(i32, Frame)>) -> Option<(i32, CFType)> {
    let mut pids = regular_app_pids();
    if let Some((pid, _)) = server {
        pids.retain(|value| *value != pid);
        pids.insert(0, pid);
    }
    for pid in pids {
        let app = unsafe {
            let raw = AXUIElementCreateApplication(pid);
            if raw.is_null() {
                continue;
            }
            let element = CFType::wrap_under_create_rule(raw);
            AXUIElementSetMessagingTimeout(element.as_CFTypeRef(), AX_TIMEOUT);
            element
        };
        let Some(windows) = attribute(&app, "AXWindows").and_then(|v| v.downcast::<CFArray>())
        else {
            continue;
        };
        for raw in windows.get_all_values() {
            if raw.is_null() {
                continue;
            }
            let window = unsafe { CFType::wrap_under_get_rule(raw) };
            if window.type_of() != unsafe { AXUIElementGetTypeID() } {
                continue;
            }
            unsafe { AXUIElementSetMessagingTimeout(window.as_CFTypeRef(), AX_TIMEOUT) };
            if ax_string(&window, "AXTitle").as_deref() == Some(title)
                || server.is_some_and(|(owner, frame)| {
                    owner == pid
                        && ax_frame(&window).is_some_and(|observed| observed.near(frame, 3))
                })
            {
                return Some((pid, window));
            }
        }
    }
    None
}

fn key_code(key: &str) -> Result<CGKeyCode, String> {
    Ok(match key {
        "F9" => KeyCode::F9,
        "F10" => KeyCode::F10,
        "Escape" => KeyCode::ESCAPE,
        "A" | "a" => KeyCode::ANSI_A,
        "H" | "h" => KeyCode::ANSI_H,
        "K" | "k" => KeyCode::ANSI_K,
        "L" | "l" => KeyCode::ANSI_L,
        "O" | "o" => KeyCode::ANSI_O,
        "S" | "s" => KeyCode::ANSI_S,
        "T" | "t" => KeyCode::ANSI_T,
        _ => return Err(format!("The macOS desktop tests cannot press {key}.")),
    })
}

fn event_source() -> Result<CGEventSource, String> {
    CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
        .map_err(|()| "macOS could not create a CGEventSource.".into())
}

fn post_key(code: CGKeyCode, down: bool, flags: CGEventFlags) -> Result<(), String> {
    let source = event_source()?;
    let event = CGEvent::new_keyboard_event(source, code, down)
        .map_err(|()| "macOS could not create a keyboard event.".to_owned())?;
    event.set_flags(flags);
    event.post(CGEventTapLocation::HID);
    Ok(())
}

fn post_flags(code: CGKeyCode, flags: CGEventFlags) -> Result<(), String> {
    let source = event_source()?;
    let event = CGEvent::new_keyboard_event(source, code, true)
        .map_err(|()| "macOS could not create a modifier event.".to_owned())?;
    event.set_type(CGEventType::FlagsChanged);
    event.set_flags(flags);
    event.post(CGEventTapLocation::HID);
    Ok(())
}

fn post_mouse(kind: CGEventType, x: i32, y: i32, flags: CGEventFlags) -> Result<(), String> {
    let source = event_source()?;
    let event = CGEvent::new_mouse_event(
        source,
        kind,
        CGPoint::new(f64::from(x), f64::from(y)),
        CGMouseButton::Left,
    )
    .map_err(|()| "macOS could not create a mouse event.".to_owned())?;
    event.set_flags(flags);
    event.post(CGEventTapLocation::HID);
    Ok(())
}

fn decode_png(path: &Path) -> Result<Image, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::STRIP_16 | png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "Screenshot PNG size overflowed.".to_owned())?;
    let mut data = vec![0u8; size];
    let info = reader
        .next_frame(&mut data)
        .map_err(|error| error.to_string())?;
    let bytes = &data[..info.buffer_size()];
    let rgb = match info.color_type {
        png::ColorType::Rgb => bytes.to_vec(),
        png::ColorType::Rgba => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
        png::ColorType::Grayscale => bytes.iter().flat_map(|&v| [v, v, v]).collect(),
        png::ColorType::GrayscaleAlpha => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[0], pixel[0]])
            .collect(),
        other => return Err(format!("Unsupported screenshot colour type {other:?}.")),
    };
    let display = CGDisplay::main();
    let logical_width = display.bounds().size.width.round().max(1.0) as u32;
    let scale = (info.width / logical_width).max(1);
    Ok(Image {
        width: info.width,
        height: info.height,
        scale,
        rgb,
    })
}

impl System {
    pub fn open() -> Result<Self, String> {
        if !unsafe { AXIsProcessTrusted() } {
            return Err(
                "macOS Accessibility permission is not granted for the desktop tests.".into(),
            );
        }
        if !unsafe { CGPreflightPostEventAccess() } {
            return Err(
                "macOS refused the desktop harness permission to post input events.".into(),
            );
        }
        if !unsafe { CGPreflightScreenCaptureAccess() } {
            return Err(
                "macOS Screen Recording permission is not granted for the desktop tests.".into(),
            );
        }
        Ok(Self {
            windows: RefCell::new(HashMap::new()),
        })
    }

    fn server_frame(&self, title: &str) -> Option<(i32, Frame)> {
        let list = window_info(kCGWindowListOptionAll);
        if let Some((id, frame)) = list.iter().find_map(|info| {
            (window_string(info, unsafe { kCGWindowName }).as_deref() == Some(title))
                .then(|| Some((window_identity(info)?, window_frame(info)?)))?
        }) {
            self.windows.borrow_mut().insert(title.to_owned(), id);
            return Some((id.0, frame));
        }
        let id = self.windows.borrow().get(title).copied()?;
        list.iter().find_map(|info| {
            (window_identity(info) == Some(id)).then(|| Some((id.0, window_frame(info)?)))?
        })
    }

    /// Whether the window server has listed this window by its title. Until it
    /// has, the suite can't tell the window from others of the same app.
    pub fn identified(&self, title: &str) -> bool {
        self.server_frame(title).is_some()
    }

    pub fn fullscreen(&self, title: &str) -> Result<bool, String> {
        let (_, window) = find_ax_window(title, self.server_frame(title))
            .ok_or_else(|| format!("macOS did not expose {title} through Accessibility."))?;
        attribute(&window, "AXFullScreen")
            .and_then(|value| value.downcast::<CFBoolean>())
            .map(bool::from)
            .ok_or_else(|| format!("macOS did not report fullscreen state for {title}."))
    }

    pub fn display_bounds(&self) -> Frame {
        let bounds = CGDisplay::main().bounds();
        Frame {
            x: bounds.origin.x.round() as i32,
            y: bounds.origin.y.round() as i32,
            width: bounds.size.width.round() as i32,
            height: bounds.size.height.round() as i32,
        }
    }

    pub fn frame(&self, title: &str) -> Result<Option<Frame>, String> {
        Ok(self
            .server_frame(title)
            .map(|(_, frame)| frame)
            .or_else(|| find_ax_window(title, None).and_then(|(_, window)| ax_frame(&window))))
    }

    pub fn set_frame(&self, title: &str, target: Frame) -> Result<(), String> {
        let mut found = None;
        wait_until(&format!("Accessibility exposes {title}"), || {
            found = find_ax_window(title, self.server_frame(title));
            Ok(found.is_some())
        })?;
        let (_, window) = found.ok_or("No accessible test window.")?;
        let point = CGPoint::new(f64::from(target.x), f64::from(target.y));
        let size = CGSize::new(f64::from(target.width), f64::from(target.height));
        unsafe {
            let pos = AXValueCreate(POSITION, (&raw const point).cast());
            let ext = AXValueCreate(SIZE, (&raw const size).cast());
            if pos.is_null() || ext.is_null() {
                return Err("macOS could not allocate AXValue for window frame.".into());
            }
            let pos = CFType::wrap_under_create_rule(pos);
            let ext = CFType::wrap_under_create_rule(ext);
            let moved = AXUIElementSetAttributeValue(
                window.as_CFTypeRef(),
                CFString::new("AXPosition").as_concrete_TypeRef(),
                pos.as_CFTypeRef(),
            );
            let sized = AXUIElementSetAttributeValue(
                window.as_CFTypeRef(),
                CFString::new("AXSize").as_concrete_TypeRef(),
                ext.as_CFTypeRef(),
            );
            if moved != 0 || sized != 0 {
                return Err(format!(
                    "macOS refused to move or resize {title} (AXPosition={moved}, AXSize={sized})."
                ));
            }
        }
        Ok(())
    }

    pub fn shown(&self, title: &str) -> Result<bool, String> {
        Ok(self.visible_frame(title, 1, 1).is_some())
    }

    pub fn visible_frame(&self, title: &str, min_width: i32, min_height: i32) -> Option<Frame> {
        let list = copy_window_info(
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
            kCGNullWindowID,
        )?;
        let (name_key, onscreen_key, alpha_key, bounds_key, layer_key) = unsafe {
            (
                CFString::wrap_under_get_rule(kCGWindowName),
                CFString::wrap_under_get_rule(kCGWindowIsOnscreen),
                CFString::wrap_under_get_rule(kCGWindowAlpha),
                CFString::wrap_under_get_rule(kCGWindowBounds),
                CFString::wrap_under_get_rule(kCGWindowLayer),
            )
        };
        for raw in list.get_all_values() {
            if raw.is_null() {
                continue;
            }
            let info: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_get_rule(raw.cast()) };
            let name = info
                .find(&name_key)
                .and_then(|value| value.downcast::<CFString>())
                .map(|text| text.to_string());
            if name.as_deref() != Some(title) {
                continue;
            }
            let onscreen = info
                .find(&onscreen_key)
                .and_then(|value| value.downcast::<CFBoolean>())
                .is_none_or(bool::from);
            let alpha = info
                .find(&alpha_key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_f64())
                .unwrap_or(1.0);
            let layer = info
                .find(&layer_key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
                .unwrap_or(0);
            let mut rect = CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(0.0, 0.0));
            let has_bounds = info
                .find(&bounds_key)
                .and_then(|value| value.downcast::<CFDictionary>())
                .is_some_and(|dict| unsafe {
                    CGRectMakeWithDictionaryRepresentation(
                        dict.as_concrete_TypeRef(),
                        &raw mut rect,
                    )
                });
            if onscreen
                && alpha > 0.05
                && layer >= 0
                && has_bounds
                && rect.size.width >= f64::from(min_width)
                && rect.size.height >= f64::from(min_height)
            {
                return Some(Frame {
                    x: rect.origin.x.round() as i32,
                    y: rect.origin.y.round() as i32,
                    width: rect.size.width.round() as i32,
                    height: rect.size.height.round() as i32,
                });
            }
        }
        None
    }

    pub fn focused(&self) -> Result<String, String> {
        let ax = focused_ax();
        let visible = window_info(kCGWindowListOptionOnScreenOnly);
        let windows = self.windows.borrow();
        let name_of = |id| {
            windows
                .iter()
                .find_map(|(name, &known)| (known == id).then(|| name.clone()))
                .unwrap_or_default()
        };
        if let Some((pid, Some(window))) = &ax {
            if let Some(title) = ax_string(window, "AXTitle")
                && windows.get(&title).is_some_and(|id| id.0 == *pid)
            {
                return Ok(title);
            }
            if let Some(frame) = ax_frame(window)
                && let Some(id) = visible.iter().find_map(|info| {
                    let id = window_identity(info)?;
                    (id.0 == *pid && window_frame(info)?.near(frame, 3)).then_some(id)
                })
            {
                return Ok(name_of(id));
            }
        }
        Ok(visible
            .into_iter()
            .find_map(|info| {
                let id = window_identity(&info)?;
                if window_number(&info, unsafe { kCGWindowLayer })? != 0
                    || !ax
                        .as_ref()
                        .map_or_else(|| active_fixture(id.0), |(pid, _)| *pid == id.0)
                {
                    return None;
                }
                Some(name_of(id))
            })
            .unwrap_or_default())
    }

    pub fn frontmost_bundle_id(&self) -> Option<String> {
        autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()?
                .bundleIdentifier()
                .map(|id| id.to_string())
        })
    }

    pub fn has_dock_icon(&self, pid: i32) -> bool {
        autoreleasepool(|_| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .is_some_and(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        })
    }

    pub fn bring_forward(&self, pid: i32) -> Result<(), String> {
        let raw = unsafe { AXUIElementCreateApplication(pid) };
        if raw.is_null() {
            return Err(format!("Accessibility has no app with process {pid}."));
        }
        let app = unsafe { CFType::wrap_under_create_rule(raw) };
        let answer = unsafe {
            AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), AX_TIMEOUT);
            AXUIElementSetAttributeValue(
                app.as_CFTypeRef(),
                CFString::new("AXFrontmost").as_concrete_TypeRef(),
                CFBoolean::true_value().as_CFTypeRef(),
            )
        };
        wait_until(&format!("process {pid} is the front app"), || {
            let front = autoreleasepool(|_| {
                NSWorkspace::sharedWorkspace()
                    .frontmostApplication()
                    .map(|app| app.processIdentifier())
            });
            if front == Some(pid) {
                Ok(true)
            } else {
                Err(format!(
                    "Front process: {front:?}, AXFrontmost answered {answer}."
                ))
            }
        })
    }

    pub fn is_process_hidden(&self, pid: i32) -> bool {
        autoreleasepool(|_| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .is_some_and(|app| app.isHidden())
        })
    }

    pub fn normal_windows(&self, pid: i32) -> usize {
        window_info(kCGWindowListOptionOnScreenOnly)
            .iter()
            .filter(|info| {
                window_number(info, unsafe { kCGWindowLayer }) == Some(0)
                    && window_identity(info).is_some_and(|(owner, _)| owner == pid)
            })
            .count()
    }

    pub fn is_app_hidden(&self, bundle_id: &str) -> bool {
        autoreleasepool(|_| {
            let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(
                &NSString::from_str(bundle_id),
            );
            !apps.is_empty() && apps.iter().all(|app| app.isHidden())
        })
    }

    pub fn hide_app(&self, bundle_id: &str, hide: bool) -> Result<(), String> {
        autoreleasepool(|_| {
            for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(
                &NSString::from_str(bundle_id),
            ) {
                if hide {
                    app.hide();
                } else {
                    app.unhide();
                }
            }
        });
        wait_until(&format!("{bundle_id} is hidden: {hide}"), || {
            Ok(self.is_app_hidden(bundle_id) == hide)
        })
    }

    pub fn on_screen(&self, owner: &str, title: &str) -> Option<Frame> {
        window_info(kCGWindowListOptionOnScreenOnly)
            .iter()
            .find(|info| {
                window_string(info, unsafe { kCGWindowOwnerName }).as_deref() == Some(owner)
                    && window_string(info, unsafe { kCGWindowName })
                        .is_some_and(|name| name.starts_with(title))
            })
            .and_then(window_frame)
    }

    pub fn menu_bar_visible(&self) -> bool {
        let display = self.display_bounds();
        window_info(kCGWindowListOptionOnScreenOnly)
            .iter()
            .any(|info| {
                window_number(info, unsafe { kCGWindowLayer }) == Some(24)
                    && window_string(info, unsafe { kCGWindowOwnerName }).as_deref()
                        == Some("Window Server")
                    && window_frame(info).is_some_and(|frame| {
                        frame.y <= display.y
                            && frame.y + frame.height > display.y + 4
                            && frame.x < display.x + display.width
                            && frame.x + frame.width > display.x
                    })
            })
    }

    pub fn pointer(&self) -> Result<(i32, i32), String> {
        let at = CGEvent::new(event_source()?)
            .map_err(|()| "macOS could not read the pointer.".to_owned())?
            .location();
        Ok((at.x.round() as i32, at.y.round() as i32))
    }

    pub fn pointer_away_from_bar(&self) -> Result<(), String> {
        let area = self.display_bounds();
        post_mouse(
            CGEventType::MouseMoved,
            area.x + area.width / 2,
            area.y + area.height / 2,
            CGEventFlags::empty(),
        )
    }

    pub fn describe_windows(&self) -> String {
        let mut out = Vec::new();
        for info in window_info(kCGWindowListOptionOnScreenOnly).iter().take(35) {
            out.push(format!(
                "owner={:?}, title={:?}, id={:?}, layer={:?}, frame={:?}",
                window_string(info, unsafe { kCGWindowOwnerName }),
                window_string(info, unsafe { kCGWindowName }),
                window_identity(info),
                window_number(info, unsafe { kCGWindowLayer }),
                window_frame(info)
            ));
        }
        out.join("; ")
    }

    pub fn click(&self, point: (i32, i32)) -> Result<(), String> {
        self.press(point)?;
        std::thread::sleep(Duration::from_millis(40));
        self.lift(point)
    }

    /// Moves to the point and holds the mouse button down there.
    pub fn press(&self, (x, y): (i32, i32)) -> Result<(), String> {
        post_mouse(CGEventType::MouseMoved, x, y, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(150));
        post_mouse(CGEventType::LeftMouseDown, x, y, CGEventFlags::empty())
    }

    pub fn lift(&self, (x, y): (i32, i32)) -> Result<(), String> {
        post_mouse(CGEventType::LeftMouseUp, x, y, CGEventFlags::empty())
    }

    /// The titles of the test windows on screen, front to back.
    pub fn stacking(&self) -> Result<Vec<String>, String> {
        let known = self.windows.borrow();
        Ok(window_info(kCGWindowListOptionOnScreenOnly)
            .iter()
            .filter_map(window_identity)
            .filter_map(|id| {
                known
                    .iter()
                    .find_map(|(title, window)| (*window == id).then(|| title.clone()))
            })
            .collect())
    }

    pub fn focus(&self, title: &str) -> Result<(), String> {
        let (_, frame) = self
            .server_frame(title)
            .ok_or_else(|| format!("The WindowServer did not expose {title}."))?;
        self.click((frame.x + frame.width / 2, frame.y + 60))?;
        wait_until(&format!("{title} has focus"), || {
            let focused = self.focused()?;
            if focused == title {
                Ok(true)
            } else {
                Err(format!(
                    "Frontmost fixture: {focused:?}, app: {:?}",
                    self.frontmost_bundle_id()
                ))
            }
        })
        .map_err(|error| {
            format!(
                "{error} On-screen windows, front to back: {}",
                self.describe_windows()
            )
        })
    }

    pub fn tap(&self, key: &str) -> Result<(), String> {
        let code = key_code(key)?;
        post_key(code, true, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(35));
        post_key(code, false, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(35));
        Ok(())
    }

    pub fn hold(&self, key: &str, duration: Duration) -> Result<(), String> {
        let code = key_code(key)?;
        post_key(code, true, CGEventFlags::empty())?;
        std::thread::sleep(duration);
        Ok(())
    }

    pub fn release(&self, key: &str) -> Result<(), String> {
        let code = key_code(key)?;
        post_key(code, false, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(35));
        Ok(())
    }

    pub fn command(&self, key: &str) -> Result<(), String> {
        let code = key_code(key)?;
        let command = CGEventFlags::CGEventFlagCommand;
        post_flags(KeyCode::COMMAND, command)?;
        post_key(code, true, command)?;
        std::thread::sleep(Duration::from_millis(35));
        post_key(code, false, command)?;
        post_flags(KeyCode::COMMAND, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(35));
        Ok(())
    }

    pub fn control_option(&self, key: &str) -> Result<(), String> {
        let code = key_code(key)?;
        let control = CGEventFlags::CGEventFlagControl;
        let flags = control | CGEventFlags::CGEventFlagAlternate;
        post_flags(KeyCode::CONTROL, control)?;
        post_flags(KeyCode::OPTION, flags)?;
        post_key(code, true, flags)?;
        std::thread::sleep(Duration::from_millis(35));
        post_key(code, false, flags)?;
        post_flags(KeyCode::OPTION, control)?;
        post_flags(KeyCode::CONTROL, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(35));
        Ok(())
    }

    pub fn hyper_chord(&self, key: &str) -> Result<(), String> {
        let code = key_code(key)?;
        let rctrl = CGEventFlags::from_bits_retain(
            CGEventFlags::CGEventFlagControl.bits() | RIGHT_CONTROL_FLAG | NON_COALESCED_FLAG,
        );
        post_flags(KeyCode::RIGHT_CONTROL, rctrl)?;
        std::thread::sleep(Duration::from_millis(40));
        post_key(code, true, rctrl)?;
        std::thread::sleep(Duration::from_millis(40));
        post_key(code, false, rctrl)?;
        std::thread::sleep(Duration::from_millis(40));
        post_flags(KeyCode::RIGHT_CONTROL, CGEventFlags::empty())?;
        std::thread::sleep(Duration::from_millis(40));
        Ok(())
    }

    pub fn drag(
        &self,
        from: (i32, i32),
        to: (i32, i32),
        command_held: bool,
        mut on_hover: impl FnMut() -> Result<(), String>,
    ) -> Result<(), String> {
        let flags = if command_held {
            CGEventFlags::from_bits_retain(
                CGEventFlags::CGEventFlagCommand.bits() | LEFT_COMMAND_FLAG | NON_COALESCED_FLAG,
            )
        } else {
            CGEventFlags::empty()
        };
        post_mouse(
            CGEventType::MouseMoved,
            from.0,
            from.1,
            CGEventFlags::empty(),
        )?;
        std::thread::sleep(CLICK_GAP);
        if command_held {
            post_flags(KeyCode::COMMAND, flags)?;
            std::thread::sleep(Duration::from_millis(40));
        }
        post_mouse(CGEventType::LeftMouseDown, from.0, from.1, flags)?;
        std::thread::sleep(Duration::from_millis(150));
        for nudge in 1..=6 {
            post_mouse(
                CGEventType::LeftMouseDragged,
                from.0 + nudge * (to.0 - from.0).signum(),
                from.1 + nudge,
                flags,
            )?;
            std::thread::sleep(Duration::from_millis(50));
        }
        let steps = 14;
        for step in 1..=steps {
            let x = from.0 + (to.0 - from.0) * step / steps;
            let y = from.1 + (to.1 - from.1) * step / steps;
            post_mouse(CGEventType::LeftMouseDragged, x, y, flags)?;
            std::thread::sleep(Duration::from_millis(25));
        }
        std::thread::sleep(Duration::from_millis(220));
        let hover_result = on_hover();
        post_mouse(CGEventType::LeftMouseUp, to.0, to.1, flags)?;
        std::thread::sleep(Duration::from_millis(40));
        if command_held {
            post_flags(KeyCode::COMMAND, CGEventFlags::empty())?;
            std::thread::sleep(Duration::from_millis(40));
        }
        hover_result
    }

    pub fn resize_with_move_key(
        &self,
        from: (i32, i32),
        path: &[(i32, i32)],
        mut after: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<(), String> {
        let keys = CGEventFlags::CGEventFlagControl
            | CGEventFlags::CGEventFlagAlternate
            | CGEventFlags::CGEventFlagShift
            | CGEventFlags::from_bits_retain(NON_COALESCED_FLAG);
        post_mouse(
            CGEventType::MouseMoved,
            from.0,
            from.1,
            CGEventFlags::empty(),
        )?;
        std::thread::sleep(CLICK_GAP);
        post_mouse(CGEventType::LeftMouseDown, from.0, from.1, keys)?;
        std::thread::sleep(Duration::from_millis(150));
        let mut at = from;
        let mut follow = || {
            for (index, &to) in path.iter().enumerate() {
                let steps = 10;
                for step in 1..=steps {
                    let x = at.0 + (to.0 - at.0) * step / steps;
                    let y = at.1 + (to.1 - at.1) * step / steps;
                    post_mouse(CGEventType::LeftMouseDragged, x, y, keys)?;
                    std::thread::sleep(Duration::from_millis(20));
                }
                at = to;
                after(index)?;
            }
            Ok(())
        };
        let followed = follow();
        post_mouse(CGEventType::LeftMouseUp, at.0, at.1, keys)?;
        std::thread::sleep(Duration::from_millis(40));
        followed
    }

    pub fn capture(&self) -> Result<Image, String> {
        let temp = tempfile::Builder::new()
            .prefix("nimble-macos-shot-")
            .suffix(".png")
            .tempfile()
            .map_err(|error| error.to_string())?;
        self.capture_to(temp.path())?;
        decode_png(temp.path())
    }

    /// Saves a screenshot to `path` and returns it decoded.
    pub fn capture_kept(&self, path: &Path) -> Result<Image, String> {
        self.capture_to(path)?;
        decode_png(path)
    }

    pub fn capture_to(&self, path: &Path) -> Result<(), String> {
        let status = Command::new("/usr/sbin/screencapture")
            .args(["-x", "-t", "png"])
            .arg(path)
            .status()
            .map_err(|error| format!("Could not run screencapture. {error}"))?;
        if !status.success() {
            return Err(format!("screencapture exited with {status}."));
        }
        Ok(())
    }
}
