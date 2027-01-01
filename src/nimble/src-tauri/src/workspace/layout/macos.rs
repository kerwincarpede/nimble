use std::{
    ffi::{c_char, c_void},
    ptr,
    sync::{
        Mutex, Once, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use core_foundation::{
    array::CFArray,
    base::{CFType, CFTypeRef, TCFType},
    boolean::CFBoolean,
    string::{CFString, CFStringRef},
    uuid::{CFUUID, CFUUIDCreateString, CFUUIDRef},
};
use core_graphics::geometry::{CGPoint, CGSize};
use objc2::{MainThreadMarker, rc::autoreleasepool};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication, NSScreen,
    NSWorkspace,
};
use objc2_foundation::{NSNumber, NSRect, NSString};
use tauri::AppHandle;

use crate::runtime::action::AppId;
use crate::tiling::WindowHandle;

use super::{
    AppKitDisplay, Display, Rect, RunningApp, Screen, Window, WindowAccess, WindowKind, managed,
};

use crate::macos_ax::*;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGDisplayCreateUUIDFromDisplayID(id: u32) -> CFUUIDRef;
    fn CGDisplayRegisterReconfigurationCallback(
        callback: extern "C" fn(u32, u32, *mut c_void),
        user_info: *mut c_void,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFPreferencesAppSynchronize(application: CFStringRef) -> u8;
    fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
}

const POSITION: u32 = 1;
const SIZE: u32 = 2;
const UNSUPPORTED_ATTRIBUTE: i32 = -25205;
const NO_VALUE: i32 = -25212;
const INVALID_ELEMENT: i32 = -25202;
const NO_GEOMETRY: &str = "This window does not expose its geometry through Accessibility.";
const UNSUPPORTED_GEOMETRY: &str = "macOS returned unsupported window geometry.";

const ACCESSIBILITY: &str =
    "Allow Nimble in System Settings → Privacy & Security → Accessibility, then try again.";

const DISPLAY_REUSE: Duration = Duration::from_secs(3);

static DISPLAY_CHANGES: AtomicU64 = AtomicU64::new(0);
static WATCH_DISPLAYS: Once = Once::new();

struct Sampled {
    changes: u64,
    at: Instant,
    displays: Vec<Display>,
}

static DISPLAYS: Mutex<Option<Sampled>> = Mutex::new(None);

extern "C" fn displays_changed(_: u32, _: u32, _: *mut c_void) {
    DISPLAY_CHANGES.fetch_add(1, Ordering::SeqCst);
}

fn reusable(sampled: Option<&Sampled>, changes: u64, now: Instant) -> Option<Vec<Display>> {
    sampled
        .filter(|sampled| {
            sampled.changes == changes && now.saturating_duration_since(sampled.at) < DISPLAY_REUSE
        })
        .map(|sampled| sampled.displays.clone())
}

pub(in crate::workspace) struct Desktop(AppHandle);

impl Desktop {
    pub(in crate::workspace) fn open(app: &AppHandle) -> Result<Self, String> {
        Ok(Self(app.clone()))
    }

    pub(in crate::workspace) fn check_access(&self) -> Result<(), String> {
        if process_trusted() {
            Ok(())
        } else {
            Err(ACCESSIBILITY.into())
        }
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .runningApplications()
                .iter()
                .filter(|app| {
                    app.activationPolicy() == NSApplicationActivationPolicy::Regular
                        && !app.isTerminated()
                        && app.processIdentifier() > 0
                        && app.processIdentifier() as u32 != std::process::id()
                })
                .filter_map(|app| {
                    let id = app.bundleIdentifier()?.to_string();
                    let name = app
                        .localizedName()
                        .map(|name| name.to_string())
                        .unwrap_or_else(|| id.clone());
                    Some(RunningApp {
                        app: AppId::BundleId { id },
                        name,
                    })
                })
                .collect()
        })
    }

    pub(in crate::workspace) fn window_key(
        &self,
        (window, _, _): &(CFType, i32, String),
    ) -> Option<String> {
        matches!(read_kind(window), Ok(WindowKind::Main | WindowKind::Fixed))
            .then(|| format!("{:p}", window.as_CFTypeRef()))
    }

    pub(in crate::workspace) fn displays(&self) -> Result<Vec<Display>, String> {
        let changes = DISPLAY_CHANGES.load(Ordering::SeqCst);
        if let Some(displays) = reusable(
            DISPLAYS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref(),
            changes,
            Instant::now(),
        ) {
            return Ok(displays);
        }
        let at = Instant::now();
        let displays = self.read_displays()?;
        *DISPLAYS.lock().unwrap_or_else(PoisonError::into_inner) = Some(Sampled {
            changes,
            at,
            displays: displays.clone(),
        });
        Ok(displays)
    }

    fn read_displays(&self) -> Result<Vec<Display>, String> {
        let reclaim_bottom_dock = auto_hiding_bottom_dock();
        let (send, receive) = mpsc::sync_channel(1);
        self.0
            .run_on_main_thread(move || {
                WATCH_DISPLAYS.call_once(|| unsafe {
                    CGDisplayRegisterReconfigurationCallback(displays_changed, ptr::null_mut());
                });
                let _ = send.send(displays_on_main(reclaim_bottom_dock));
            })
            .map_err(|error| format!("Could not ask AppKit for display work areas. {error}"))?;
        receive
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "AppKit did not return the display work areas.".to_owned())?
    }
}

pub(crate) fn screen_number(screen: &NSScreen) -> Option<u32> {
    Some(
        screen
            .deviceDescription()
            .objectForKey(&NSString::from_str("NSScreenNumber"))?
            .downcast::<NSNumber>()
            .ok()?
            .unsignedIntValue(),
    )
}

pub(crate) fn display_uuid(raw_id: u32) -> Option<String> {
    unsafe {
        let uuid = CGDisplayCreateUUIDFromDisplayID(raw_id);
        if uuid.is_null() {
            return None;
        }
        let uuid = CFUUID::wrap_under_create_rule(uuid);
        let id = CFUUIDCreateString(ptr::null(), uuid.as_concrete_TypeRef());
        if id.is_null() {
            return None;
        }
        Some(CFString::wrap_under_create_rule(id).to_string())
    }
}

fn auto_hiding_bottom_dock() -> bool {
    let domain = CFString::from_static_string("com.apple.dock");
    let domain = domain.as_concrete_TypeRef();
    if unsafe { CFPreferencesAppSynchronize(domain) } == 0 {
        return false;
    }
    let preference = |key| {
        let key = CFString::from_static_string(key);
        let value = unsafe { CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), domain) };
        (!value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) })
    };
    preference("autohide")
        .and_then(|value| value.downcast_into::<CFBoolean>())
        .is_some_and(bool::from)
        && preference("orientation").is_none_or(|value| {
            value
                .downcast_into::<CFString>()
                .is_some_and(|edge| edge == CFString::from_static_string("bottom"))
        })
}

fn display_work_area(
    desktop_top: f64,
    full: NSRect,
    visible: NSRect,
    reclaim_bottom_dock: bool,
    safe_bottom: f64,
) -> (Rect, i32) {
    let screen_bottom = (desktop_top - full.origin.y).floor() as i32;
    let reported_bottom = (desktop_top - visible.origin.y).floor() as i32;
    let bottom = if reclaim_bottom_dock {
        reported_bottom.max((desktop_top - full.origin.y - safe_bottom).floor() as i32)
    } else {
        reported_bottom
    };
    let area = Rect::from_edges(
        visible.origin.x.ceil() as i32,
        (desktop_top - visible.origin.y - visible.size.height).ceil() as i32,
        (visible.origin.x + visible.size.width).floor() as i32,
        bottom,
    );
    (area, (screen_bottom - bottom).max(0))
}

fn full_bounds(desktop_top: f64, full: NSRect) -> Rect {
    Rect::from_edges(
        full.origin.x.floor() as i32,
        (desktop_top - full.origin.y - full.size.height).floor() as i32,
        (full.origin.x + full.size.width).ceil() as i32,
        (desktop_top - full.origin.y).ceil() as i32,
    )
}

fn displays_on_main(reclaim_bottom_dock: bool) -> Result<Vec<Display>, String> {
    let marker = MainThreadMarker::new().ok_or("Display work areas need the macOS main thread.")?;
    let screens = NSScreen::screens(marker);
    let primary = screens
        .firstObject()
        .ok_or("No macOS displays are available.")?;
    let desktop_top = primary.frame().size.height;
    let displays: Vec<Display> = screens
        .iter()
        .enumerate()
        .filter_map(|(index, screen)| {
            let raw_id = screen_number(&screen)?;
            let id = display_uuid(raw_id)?;
            let safe_bottom = if reclaim_bottom_dock && objc2::available!(macos = 12.0) {
                screen.safeAreaInsets().bottom
            } else {
                0.0
            };
            let (work_area, system_bottom_inset) = display_work_area(
                desktop_top,
                screen.frame(),
                screen.visibleFrame(),
                reclaim_bottom_dock,
                safe_bottom,
            );
            Some(Display {
                id,
                name: screen.localizedName().to_string(),
                work_area,
                primary: index == 0,
                former_name: None,
                screen: Screen {
                    built_in: core_graphics::display::CGDisplay::new(raw_id).is_builtin(),
                    resolution: Some((
                        screen.frame().size.width as i32,
                        screen.frame().size.height as i32,
                    )),
                    bounds: Some(full_bounds(desktop_top, screen.frame())),
                },
                app_kit: Some(AppKitDisplay {
                    index,
                    built_in: core_graphics::display::CGDisplay::new(raw_id).is_builtin(),
                    system_bottom_inset,
                }),
            })
        })
        .collect();
    if displays.is_empty() {
        return Err("No macOS display work areas could be read.".into());
    }
    Ok(displays)
}

fn ax_error(code: i32) -> String {
    if code == -25211 {
        return ACCESSIBILITY.into();
    }
    format!(
        "macOS Accessibility could not read or place the window (error {code}). Check the app's window controls."
    )
}

fn skips_window(error: &str) -> bool {
    error == ax_error(INVALID_ELEMENT) || error == NO_GEOMETRY || error == UNSUPPORTED_GEOMETRY
}

fn attribute(element: &CFType, name: &str) -> Result<Option<CFType>, String> {
    match copy_attribute(element, &CFString::new(name)) {
        (0, Some(value)) => Ok(Some(value)),
        (0 | UNSUPPORTED_ATTRIBUTE | NO_VALUE, _) => Ok(None),
        (code, _) => Err(ax_error(code)),
    }
}

fn string(element: &CFType, name: &str) -> Result<Option<String>, String> {
    Ok(attribute(element, name)?
        .and_then(|value| value.downcast::<CFString>())
        .map(|value| value.to_string()))
}

fn ax_geometry<T: Default>(element: &CFType, name: &str, kind: u32) -> Result<T, String> {
    let value = attribute(element, name)?.ok_or(NO_GEOMETRY)?;
    let mut data = T::default();
    if unsafe {
        value.type_of() == AXValueGetTypeID()
            && AXValueGetValue(value.as_CFTypeRef(), kind, (&raw mut data).cast())
    } {
        Ok(data)
    } else {
        Err(UNSUPPORTED_GEOMETRY.into())
    }
}

fn frame(element: &CFType) -> Result<Rect, String> {
    let position = ax_geometry::<CGPoint>(element, "AXPosition", POSITION)?;
    let size = ax_geometry::<CGSize>(element, "AXSize", SIZE)?;
    Ok(Rect {
        x: position.x.round() as i32,
        y: position.y.round() as i32,
        width: size.width.round() as i32,
        height: size.height.round() as i32,
    })
}

fn flag(element: &CFType, name: &str) -> Result<bool, String> {
    Ok(attribute(element, name)?
        .and_then(|value| value.downcast::<CFBoolean>())
        .is_some_and(bool::from))
}

fn window_kind(subrole: Option<&str>, minimised: bool, movable: bool) -> WindowKind {
    if minimised {
        WindowKind::Minimised
    } else if subrole.is_some_and(|subrole| subrole != "AXStandardWindow") {
        WindowKind::Other
    } else if movable {
        WindowKind::Main
    } else {
        WindowKind::Fixed
    }
}

fn read_kind(window: &CFType) -> Result<WindowKind, String> {
    let movable = flag(window, "AXFullScreen").unwrap_or(false)
        || (settable(window, "AXPosition").unwrap_or(true)
            && settable(window, "AXSize").unwrap_or(true));
    Ok(window_kind(
        string(window, "AXSubrole")?.as_deref(),
        flag(window, "AXMinimized")?,
        movable,
    ))
}

fn settable(element: &CFType, name: &str) -> Result<bool, String> {
    match attribute_settable(element, &CFString::new(name)) {
        Ok(settable) => Ok(settable),
        Err(UNSUPPORTED_ATTRIBUTE) => Ok(false),
        Err(code) => Err(ax_error(code)),
    }
}

fn set_geometry<T>(element: &CFType, name: &str, kind: u32, data: &T) -> Result<(), String> {
    let attribute = CFString::new(name);
    let value = unsafe { AXValueCreate(kind, (data as *const T).cast()) };
    if value.is_null() {
        return Err("The requested window geometry could not be prepared.".into());
    }
    let value = unsafe { CFType::wrap_under_create_rule(value) };
    let result = set_attribute(element, &attribute, &value);
    if result == 0 {
        Ok(())
    } else {
        Err(ax_error(result))
    }
}

impl WindowAccess for Desktop {
    fn capture_assignment(
        &self,
        (element, _, _): &Self::Handle,
    ) -> (super::CapturedAssignment, Option<Rect>) {
        managed::capture(&WindowHandle::new(element.clone()))
    }

    fn routes_desks(&self) -> bool {
        true
    }

    fn app_identity(&self, app: &AppId) -> super::WindowIdentity {
        app_identity(app)
    }

    fn hidden_by_nimble(&self, (window, _, _): &Self::Handle) -> bool {
        crate::tiling::macos::window_number(window)
            .is_some_and(|number| crate::manager::hidden_window_number(number.into()))
    }

    fn kind(&self, (window, _, _): &Self::Handle) -> WindowKind {
        read_kind(window).unwrap_or(WindowKind::Other)
    }

    fn connected_displays(&self) -> Option<Vec<Display>> {
        self.displays().ok()
    }

    fn unhide_app(&self, app: &AppId) {
        if let AppId::BundleId { id } = app {
            crate::tiling::macos::unhide_app(id);
        }
    }

    fn window_identity(&self, (_, pid, _): &Self::Handle, _app: &AppId) -> super::WindowIdentity {
        autoreleasepool(|_| {
            let Some(running) = NSRunningApplication::runningApplicationWithProcessIdentifier(*pid)
            else {
                return super::WindowIdentity::default();
            };
            super::WindowIdentity {
                app: running
                    .bundleIdentifier()
                    .map(|id| AppId::BundleId { id: id.to_string() }),
                app_name: running.localizedName().map(|name| name.to_string()),
                wm_class: None,
            }
        })
    }

    fn desk_note(&self, desk: Option<&str>) -> Option<String> {
        managed::note(desk)
    }

    fn send_to_desk(&self, (element, pid, _): &Self::Handle, desk: &str) -> Result<(), String> {
        managed::send(*pid, &WindowHandle::new(element.clone()), desk)
    }

    fn order_desk(&self, desk: &str, windows: &[Self::Handle]) -> Result<(), String> {
        let windows: Vec<_> = windows
            .iter()
            .map(|(element, pid, _)| (*pid, WindowHandle::new(element.clone())))
            .collect();
        managed::order(desk, &windows)
    }

    fn select_desk(&self, desk: &str) -> Result<(), String> {
        managed::select(desk)
    }

    fn set_desk_layout(&self, desk: &str, mode: crate::tiling::tree::Mode) -> Result<(), String> {
        managed::set_layout(desk, mode)
    }

    fn focus_visible(&self) {
        crate::manager::focus_visible_after_bench();
    }

    fn manages_desks(&self) -> bool {
        managed::available()
    }

    fn place_bench_frame(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        managed::place(window.1, &WindowHandle::new(window.0.clone()), rect, || {
            self.place(window, app, rect)
        })
    }

    type Handle = (CFType, i32, String);

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        let AppId::BundleId { id } = app else {
            return Err("A macOS window needs a bundle ID.".into());
        };
        autoreleasepool(|_| {
            let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(
                &NSString::from_str(id),
            );
            let mut result = Vec::new();
            let deadline = Instant::now() + Duration::from_millis(750);
            for app in apps.iter() {
                let pid = app.processIdentifier();
                if pid <= 0 || pid as u32 == std::process::id() {
                    continue;
                }
                let Some(element) = application_element(pid) else {
                    continue;
                };
                let status = set_messaging_timeout(&element, 0.25);
                if status != 0 {
                    return Err(ax_error(status));
                }
                let Some(windows) =
                    attribute(&element, "AXWindows")?.and_then(|value| value.downcast::<CFArray>())
                else {
                    continue;
                };
                for window in windows.get_all_values() {
                    if Instant::now() >= deadline {
                        return Err(
                            "macOS did not finish reading the application's windows in time."
                                .into(),
                        );
                    }
                    let window = unsafe {
                        if window.is_null() {
                            continue;
                        }
                        let value = CFType::wrap_under_get_rule(window);
                        if value.type_of() != element_type_id() {
                            continue;
                        }
                        value
                    };
                    let read = || -> Result<Option<(Rect, String)>, String> {
                        if string(&window, "AXRole")?
                            .as_deref()
                            .is_some_and(|role| role != "AXWindow")
                        {
                            return Ok(None);
                        }
                        let bounds = frame(&window)?;
                        let title = string(&window, "AXTitle")?.unwrap_or_default();
                        Ok(Some((bounds, title)))
                    };
                    let (bounds, title) = match read() {
                        Ok(Some(entry)) => entry,
                        Ok(None) => continue,
                        Err(error) if skips_window(&error) => continue,
                        Err(error) => return Err(error),
                    };
                    result.push(Window {
                        frame: bounds,
                        handle: (window, pid, title.clone()),
                        title,
                    });
                }
            }
            Ok(result)
        })
    }

    fn place(
        &self,
        (window, pid, title): &Self::Handle,
        _: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        if string(window, "AXTitle")?.unwrap_or_default() != *title {
            return Err(super::WINDOW_CHANGED.into());
        }
        if flag(window, "AXMinimized")? || flag(window, "AXFullScreen")? {
            return Err(
                "Leave full screen or restore the minimised window, then run the Bench again."
                    .into(),
            );
        }
        if !settable(window, "AXPosition")? || !settable(window, "AXSize")? {
            return Err(
                "This app does not allow its window to be moved and resized through Accessibility."
                    .into(),
            );
        }
        let position = CGPoint::new(f64::from(rect.x), f64::from(rect.y));
        let resize = |rect: Rect| {
            let size = CGSize::new(f64::from(rect.width), f64::from(rect.height));
            set_geometry(window, "AXSize", SIZE, &size)?;
            set_geometry(window, "AXPosition", POSITION, &position)
        };
        crate::tiling::macos::with_enhanced_off(*pid, || {
            set_geometry(window, "AXPosition", POSITION, &position)?;
            resize(rect)?;
            match super::one_step_smaller(frame(window)?, rect) {
                Some(smaller) => resize(smaller),
                None => Ok(()),
            }
        })?;
        if super::settled_near(frame(window)?, rect) {
            Ok(())
        } else {
            Err(
                "The window did not accept the requested position or size. Check its minimum size."
                    .into(),
            )
        }
    }

    fn focus(&self, (window, pid, title): &Self::Handle, _: &AppId) -> Result<(), String> {
        if string(window, "AXTitle")?.unwrap_or_default() != *title {
            return Err("The window changed before it could be focused.".into());
        }
        autoreleasepool(|_| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(*pid)
                .ok_or("The application has closed.")?;
            if flag(window, "AXMinimized").unwrap_or(false) {
                set_attribute(
                    window,
                    &CFString::new("AXMinimized"),
                    &CFBoolean::false_value().as_CFType(),
                );
            }
            set_attribute(
                window,
                &CFString::new("AXMain"),
                &CFBoolean::true_value().as_CFType(),
            );
            let raised = perform_action(window, &CFString::new("AXRaise"));
            if raised != 0 {
                return Err(ax_error(raised));
            }
            if !app.activateWithOptions(NSApplicationActivationOptions::empty()) {
                return Err("The application declined to focus this window.".into());
            }
            Ok(())
        })
    }
}

pub(in crate::workspace) fn focused_app() -> Option<String> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| app.bundleIdentifier())
            .map(|id| id.to_string())
    })
}

pub(in crate::workspace) fn window_manager_conflict() -> Option<String> {
    let aerospace = autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .any(|app| {
                app.bundleIdentifier()
                    .is_some_and(|id| id.to_string() == "bobko.aerospace")
            })
    });
    if aerospace {
        return Some("AeroSpace".into());
    }
    match yabai_running() {
        Some(true) => Some("yabai".into()),
        Some(false) => None,
        None => Some("Cannot determine whether yabai is running".into()),
    }
}

fn yabai_running() -> Option<bool> {
    let count = unsafe { libc::proc_listallpids(ptr::null_mut(), 0) };
    if count <= 0 {
        return None;
    }
    let mut pids: Vec<libc::pid_t> = vec![0; count as usize + 64];
    let bytes = i32::try_from(pids.len() * std::mem::size_of::<libc::pid_t>()).ok()?;
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    if count <= 0 {
        return None;
    }
    let uid = unsafe { libc::geteuid() };
    Some(
        pids.iter()
            .take(count as usize)
            .any(|&pid| pid > 0 && process_named(pid, uid, "yabai")),
    )
}

fn process_named(pid: libc::pid_t, uid: libc::uid_t, name: &str) -> bool {
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let read = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if read != size {
        return false;
    }
    let info = unsafe { info.assume_init() };
    info.pbi_uid == uid && command_is(&info.pbi_comm, name)
}

fn command_is(command: &[c_char], name: &str) -> bool {
    let command = command
        .iter()
        .take_while(|&&byte| byte != 0)
        .map(|&byte| byte as u8);
    command.eq(name.bytes())
}

pub(super) fn app_identity(app: &AppId) -> super::WindowIdentity {
    let AppId::BundleId { id } = app else {
        return super::WindowIdentity::default();
    };
    autoreleasepool(|_| {
        let query = NSString::from_str(id);
        let running_name = NSRunningApplication::runningApplicationsWithBundleIdentifier(&query)
            .iter()
            .find_map(|entry| entry.localizedName().map(|name| name.to_string()));
        let app_name = running_name.or_else(|| {
            let url =
                NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&query)?;
            let path = url.path()?.to_string();
            crate::workspace::apps::bundle_name(std::path::Path::new(&path))
        });
        super::WindowIdentity {
            app: Some(app.clone()),
            app_name,
            wm_class: None,
        }
    })
}

pub(in crate::workspace) fn last_app() -> Option<(String, String)> {
    use core_foundation::number::CFNumber;
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
    };
    let own = i64::from(std::process::id());
    let list = crate::macos_windows::WindowList::copy(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let (owner, layer) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowLayer),
        )
    };
    let mut seen = Vec::new();
    for info in list.entries() {
        let int = |key: &CFString| {
            info.find(key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
        };
        let Some(pid) = int(&owner) else { continue };
        if int(&layer) != Some(0) || pid == own || seen.contains(&pid) {
            continue;
        }
        seen.push(pid);
        let Ok(pid) = i32::try_from(pid) else {
            continue;
        };
        let found = autoreleasepool(|_| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
            let id = app.bundleIdentifier()?.to_string();
            let name = app
                .localizedName()
                .map_or_else(|| id.clone(), |name| name.to_string());
            Some((name, id))
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reclaims_the_bottom_reservation_only_for_an_auto_hiding_bottom_dock() {
        use objc2_foundation::{NSPoint, NSSize};
        let full = NSRect::new(NSPoint::new(-2056.0, -60.0), NSSize::new(2056.0, 1329.0));
        let visible = NSRect::new(NSPoint::new(-2048.0, 3.0), NSSize::new(2048.0, 1228.0));
        let (reserved, inset) = display_work_area(1329.0, full, visible, false, 0.0);
        assert_eq!(inset, 63);
        assert_eq!(reserved, Rect::from_edges(-2048, 98, 0, 1326));
        let (reclaimed, inset) = display_work_area(1329.0, full, visible, true, 0.0);
        assert_eq!(inset, 0);
        assert_eq!(reclaimed, Rect::from_edges(-2048, 98, 0, 1389));
        let (safe, inset) = display_work_area(1329.0, full, visible, true, 4.0);
        assert_eq!(inset, 4);
        assert_eq!(safe, Rect::from_edges(-2048, 98, 0, 1385));
    }

    #[test]
    fn display_reads_are_reused_until_macos_reports_a_change_or_they_age() {
        let now = Instant::now();
        let sampled = Sampled {
            changes: 4,
            at: now,
            displays: Vec::new(),
        };
        assert_eq!(reusable(Some(&sampled), 4, now), Some(Vec::new()));
        assert_eq!(reusable(Some(&sampled), 5, now), None);
        assert_eq!(reusable(Some(&sampled), 4, now + DISPLAY_REUSE), None);
        assert_eq!(reusable(None, 4, now), None);
    }

    #[test]
    fn the_yabai_check_reads_processes_without_starting_one() {
        let name = |text: &str| {
            let mut command: [c_char; 16] = [0; 16];
            for (slot, byte) in command.iter_mut().zip(text.bytes()) {
                *slot = byte as c_char;
            }
            command
        };
        assert!(command_is(&name("yabai"), "yabai"));
        assert!(!command_is(&name("yabai-helper"), "yabai"));
        assert!(!command_is(&name("yaba"), "yabai"));
        assert!(yabai_running().is_some());
        assert!(!process_named(
            std::process::id() as libc::pid_t,
            unsafe { libc::geteuid() },
            "yabai"
        ));
    }

    #[test]
    fn a_palette_a_minimised_window_and_a_fixed_one_are_not_the_main_window() {
        let standard = Some("AXStandardWindow");
        assert_eq!(window_kind(standard, false, true), WindowKind::Main);
        assert_eq!(window_kind(None, false, true), WindowKind::Main);
        assert_eq!(window_kind(standard, false, false), WindowKind::Fixed);
        assert_eq!(window_kind(standard, true, true), WindowKind::Minimised);
        for subrole in ["AXFloatingWindow", "AXDialog", "AXUnknown"] {
            assert_eq!(window_kind(Some(subrole), false, true), WindowKind::Other);
        }
    }

    #[test]
    fn skips_only_closed_or_geometry_less_windows() {
        assert!(skips_window(&ax_error(INVALID_ELEMENT)));
        assert!(skips_window(NO_GEOMETRY));
        assert!(skips_window(UNSUPPORTED_GEOMETRY));
        assert!(!skips_window(&ax_error(-25204)));
        assert!(!skips_window(&ax_error(-25211)));
        assert!(!skips_window(
            "macOS did not finish reading the application's windows in time."
        ));
    }
}
