use std::{
    collections::{BTreeMap, HashMap},
    convert::Infallible,
    ffi::c_void,
    time::{Duration, Instant},
};

use core_foundation::{
    array::CFArray,
    base::{CFType, CFTypeID, CFTypeRef, TCFType},
    boolean::CFBoolean,
    string::CFString,
};
use core_graphics::geometry::{CGPoint, CGSize};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::NSString;

use crate::backoff::{self, Rest, SystemClock};
use crate::highlight::{LayoutChange, begin_layout_change};

use super::animation::AnimationConfig;
use super::glide::{Glider, Glides};
use super::isolation::{Identity, IdentityError, ParkedWindow, TabChange, Topology};
use super::pointer::Corner;
use super::{Desktop, FocusedWindowApp, Move, Observed, Rect, WindowHandle, WindowId, WindowKind};

unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

const OWN_WINDOW_WAIT: Duration = Duration::from_millis(250);

struct MainJob(Box<dyn FnOnce()>);

unsafe impl Send for MainJob {}

extern "C" fn run_main_job(context: *mut c_void) {
    let job = unsafe { Box::from_raw(context.cast::<MainJob>()) };
    (job.0)();
}

fn own_element(element: &CFType) -> bool {
    if !crate::main_window::prefers_managed() {
        return false;
    }
    element_pid(element).is_ok_and(|pid| pid.unsigned_abs() == std::process::id())
}

fn ax_write(element: &CFType, write: impl FnOnce() -> i32 + 'static) -> i32 {
    if !own_element(element) || objc2::MainThreadMarker::new().is_some() {
        return write();
    }
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let job = Box::new(MainJob(Box::new(move || {
        let _ = sender.send(write());
    })));
    unsafe {
        dispatch_async_f(
            std::ptr::addr_of!(_dispatch_main_q),
            Box::into_raw(job).cast(),
            run_main_job,
        );
    }
    receiver
        .recv_timeout(OWN_WINDOW_WAIT)
        .unwrap_or(CANNOT_COMPLETE)
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> core_foundation::dictionary::CFDictionaryRef;
    fn CGGetOnlineDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGRectMakeWithDictionaryRepresentation(
        dictionary: core_foundation::dictionary::CFDictionaryRef,
        rect: *mut core_graphics::geometry::CGRect,
    ) -> bool;
}

use crate::macos_ax::*;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNullGetTypeID() -> CFTypeID;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
}

/// A key or modifier went down in the last half second; held keys repeat,
/// so they count too.
fn key_pressed_lately() -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    const KEY_DOWN: u32 = 10;
    const FLAGS_CHANGED: u32 = 12;
    [KEY_DOWN, FLAGS_CHANGED].into_iter().any(|kind| {
        let since = unsafe { CGEventSourceSecondsSinceLastEventType(HID_SYSTEM_STATE, kind) };
        since < 0.5
    })
}

const POINTER_LAYER: i64 = i32::MAX as i64 - 17;

struct Listed {
    layer: Option<i64>,
    owner: Option<i64>,
    number: Option<i64>,
    transparent: bool,
}

fn front_under((x, y): (i32, i32)) -> Option<Listed> {
    use core_foundation::number::CFNumber;
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer,
        kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowNumber,
        kCGWindowOwnerPID,
    };
    let list = crate::macos_windows::WindowList::copy(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let (layer, owner, number, bounds, alpha) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowNumber),
            CFString::wrap_under_get_rule(kCGWindowBounds),
            CFString::wrap_under_get_rule(kCGWindowAlpha),
        )
    };
    let under_pointer = list
        .entries()
        .filter(|info| cg_window_frame(info, &bounds).is_some_and(|frame| frame.contains(x, y)))
        .map(|info| {
            let number_at = |key: &CFString| {
                info.find(key)
                    .and_then(|value| value.downcast::<CFNumber>())
            };
            let int = |key: &CFString| number_at(key).and_then(|value| value.to_i64());
            Listed {
                layer: int(&layer),
                owner: int(&owner),
                number: int(&number),
                transparent: number_at(&alpha).and_then(|value| value.to_f64()) == Some(0.0),
            }
        });
    front_window_of(
        under_pointer,
        i64::from(std::process::id()),
        crate::leader::panel::is_click_through,
    )
}

fn front_window_of(
    under_pointer: impl IntoIterator<Item = Listed>,
    nimble: i64,
    click_through: impl Fn(i64) -> bool,
) -> Option<Listed> {
    under_pointer.into_iter().find(|window| {
        let clicks_pass_through =
            window.owner == Some(nimble) && window.number.is_some_and(&click_through);
        window.layer != Some(POINTER_LAYER) && !window.transparent && !clicks_pass_through
    })
}

fn held_by(front: Option<&Listed>, nimble: i64) -> super::pointer::Holds {
    super::pointer::Holds {
        surface: front.is_some_and(|window| {
            window.layer.is_some_and(|layer| layer != 0) || window.owner == Some(nimble)
        }),
        ..Default::default()
    }
}

fn covers_tile(
    front: Option<&Listed>,
    managed: impl FnOnce(&Listed) -> bool,
    clicks_reach_tile: impl FnOnce() -> bool,
) -> bool {
    front.is_some_and(|window| !managed(window)) && !clicks_reach_tile()
}

fn may_be_managed(window: &Listed, known: impl IntoIterator<Item = (i32, Option<u32>)>) -> bool {
    known.into_iter().any(|(pid, number)| {
        window.owner == Some(i64::from(pid))
            && number.is_none_or(|number| window.number == Some(i64::from(number)))
    })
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

struct Symbols {
    for_pid: Option<GetProcessForPid>,
    get_window: Option<AxGetWindow>,
    set_front: Option<SetFrontProcess>,
    post: Option<PostEventRecord>,
}

fn symbols() -> &'static Symbols {
    static SYMBOLS: std::sync::OnceLock<Symbols> = std::sync::OnceLock::new();
    SYMBOLS.get_or_init(|| Symbols {
        for_pid: symbol::<GetProcessForPid>(c"GetProcessForPID"),
        get_window: symbol::<AxGetWindow>(c"_AXUIElementGetWindow"),
        set_front: symbol::<SetFrontProcess>(c"_SLPSSetFrontProcessWithOptions"),
        post: symbol::<PostEventRecord>(c"SLPSPostEventRecordTo"),
    })
}

pub(crate) fn window_number(element: &CFType) -> Option<u32> {
    read_window_number(element, None).ok().flatten()
}

fn read_window_number(
    element: &CFType,
    expected: Option<u32>,
) -> Result<Option<u32>, IdentityError> {
    let Some(get_window) = symbols().get_window else {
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

fn sibling_number(read: Result<Option<u32>, IdentityError>) -> Result<Option<u32>, IdentityError> {
    match read {
        Err(IdentityError::Window { .. }) => Ok(None),
        read => read,
    }
}

type Session = core_foundation::dictionary::CFDictionary<CFString, CFType>;

fn session_flag(session: &Session, name: &str) -> Option<bool> {
    let value = session.find(CFString::new(name))?;
    value.downcast::<CFBoolean>().map(bool::from).or_else(|| {
        let number = value.downcast::<core_foundation::number::CFNumber>()?;
        number.to_i64().map(|number| number != 0)
    })
}

fn current_session() -> Option<Session> {
    let session = unsafe { CGSessionCopyCurrentDictionary() };
    (!session.is_null()).then(|| unsafe { Session::wrap_under_create_rule(session) })
}

pub(crate) fn another_account_in_front() -> bool {
    switched_out(current_session().as_ref())
}

fn switched_out(session: Option<&Session>) -> bool {
    session.and_then(|session| session_flag(session, "kCGSSessionOnConsoleKey")) == Some(false)
}

fn session_away() -> bool {
    let session = current_session();
    let flag = |name: &str| session_flag(session.as_ref()?, name);
    away(
        flag("CGSSessionScreenIsLocked"),
        flag("kCGSSessionOnConsoleKey"),
        core_graphics::display::CGDisplay::main().is_asleep(),
    )
}

fn away(locked: Option<bool>, on_console: Option<bool>, display_asleep: bool) -> bool {
    locked == Some(true) || on_console == Some(false) || display_asleep
}

struct SendElement(CFType);

unsafe impl Send for SendElement {}

fn on_screen_windows() -> Option<Vec<(u32, Rect)>> {
    use core_foundation::number::CFNumber;
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowNumber,
    };
    let list = crate::macos_windows::WindowList::copy(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let (layer, number, bounds) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowNumber),
            CFString::wrap_under_get_rule(kCGWindowBounds),
        )
    };
    let windows = list.entries().filter_map(|info| {
        let int = |key: &CFString| {
            info.find(key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
        };
        if int(&layer) != Some(0) {
            return None;
        }
        let number = u32::try_from(int(&number)?).ok()?;
        let frame = cg_window_frame(&info, &bounds)?;
        Some((number, frame))
    });
    Some(windows.collect())
}

fn rects_intersect(a: Rect, b: Rect) -> bool {
    i64::from(a.x) < i64::from(b.x) + i64::from(b.width)
        && i64::from(b.x) < i64::from(a.x) + i64::from(a.width)
        && i64::from(a.y) < i64::from(b.y) + i64::from(b.height)
        && i64::from(b.y) < i64::from(a.y) + i64::from(a.height)
}

fn windows_needing_raise(
    ids: &[WindowId],
    focus: Option<WindowId>,
    numbers: &HashMap<WindowId, u32>,
    on_screen: &[(u32, Rect)],
) -> Vec<WindowId> {
    let mut order = on_screen.to_vec();
    let mut needed = Vec::new();
    for (index, &id) in ids.iter().enumerate() {
        let Some(&number) = numbers.get(&id) else {
            needed.push(id);
            continue;
        };
        let Some(pos) = order.iter().position(|&(candidate, _)| candidate == number) else {
            needed.push(id);
            continue;
        };
        let (_, frame) = order[pos];
        let allowed_above = |other: u32| {
            ids[index + 1..]
                .iter()
                .chain(focus.iter())
                .any(|later| numbers.get(later) == Some(&other))
        };
        let obscured = order[..pos]
            .iter()
            .any(|&(other, bounds)| !allowed_above(other) && rects_intersect(bounds, frame));
        if obscured {
            needed.push(id);
            let moved = order.remove(pos);
            order.insert(0, moved);
        }
    }
    needed
}

fn front_window_number_in(pid: i32, windows: &[FrontWindow]) -> Option<u32> {
    match windows.first()? {
        (Some(owner), Some(number)) if *owner == i64::from(pid) => u32::try_from(*number).ok(),
        _ => None,
    }
}

fn front_window_number(pid: i32) -> Option<u32> {
    front_window_number_in(pid, &front_windows()?)
}

type FrontWindow = (Option<i64>, Option<i64>);

fn frontmost_known(
    pid: i32,
    windows: &[FrontWindow],
    known: impl Fn(u32) -> Option<WindowId>,
) -> Option<WindowId> {
    windows
        .iter()
        .filter(|(owner, _)| *owner == Some(i64::from(pid)))
        .find_map(|(_, number)| known(u32::try_from((*number)?).ok()?))
}

fn front_windows() -> Option<Vec<FrontWindow>> {
    use core_foundation::number::CFNumber;
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowNumber, kCGWindowOwnerPID,
    };
    let list = crate::macos_windows::WindowList::copy(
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
    let windows = list.entries().filter_map(|info| {
        let int = |key: &CFString| {
            info.find(key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
        };
        (int(&layer) == Some(0)).then(|| (int(&owner), int(&number)))
    });
    Some(windows.collect())
}

pub(crate) fn has_window_on_screen(pid: i32) -> bool {
    front_windows().is_none_or(|windows| {
        windows
            .iter()
            .any(|(owner, _)| *owner == Some(i64::from(pid)))
    })
}

pub(crate) fn front_window_visible(pid: i32) -> bool {
    let focused = if process_trusted() {
        application_element(pid)
            .filter(|app| set_timeout(app).is_ok())
            .and_then(|app| attribute(&app, "AXFocusedWindow").ok().flatten())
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

pub(crate) fn app_put_away(bundle_id: &str) -> bool {
    autoreleasepool(|_| {
        NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
            bundle_id,
        ))
        .iter()
        .any(|app| {
            put_away(app.isHidden(), || {
                has_minimised_window(app.processIdentifier())
            })
        })
    })
}

fn put_away(hidden: bool, minimised: impl FnOnce() -> bool) -> bool {
    hidden || minimised()
}

fn has_minimised_window(pid: i32) -> bool {
    if !process_trusted() {
        return false;
    }
    let Some(element) = application_element(pid).filter(|app| set_timeout(app).is_ok()) else {
        return false;
    };
    let Ok(Some(windows)) = attribute(&element, "AXWindows") else {
        return false;
    };
    windows.downcast::<CFArray>().is_some_and(|windows| {
        windows
            .get_all_values()
            .into_iter()
            .filter(|window| !window.is_null())
            .map(|window| unsafe { CFType::wrap_under_get_rule(window) })
            .any(|window| set_timeout(&window).is_ok() && flag(&window, "AXMinimized") == Ok(true))
    })
}

pub(crate) fn unhide_app(bundle_id: &str) {
    autoreleasepool(|_| {
        let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &NSString::from_str(bundle_id),
        );
        for app in apps.iter().filter(|app| app.isHidden()) {
            if !crate::leader::toggle::turns_hidden(false, || app.unhide(), || app.isHidden())
                && let Some(path) = app.bundleURL().and_then(|url| url.path())
            {
                let _ = std::process::Command::new("/usr/bin/open")
                    .args(["-a", &path.to_string()])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }
    });
}

fn front_window(pid: i32, element: &CFType, cached_number: Option<u32>) -> bool {
    let symbols = symbols();
    let (Some(for_pid), Some(set_front), Some(post)) =
        (symbols.for_pid, symbols.set_front, symbols.post)
    else {
        return false;
    };
    let mut psn = Psn::default();
    let mut window = cached_number.unwrap_or(0);
    unsafe {
        if for_pid(pid, &raw mut psn) != 0 {
            return false;
        }
        if window == 0 {
            let Some(get_window) = symbols.get_window else {
                return false;
            };
            if get_window(element.as_CFTypeRef(), &raw mut window) != 0 || window == 0 {
                return false;
            }
        }
        if set_front(&raw const psn, window, USER_GENERATED) != 0 {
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
/// How long a Bench waits for windows to stop moving before it switches Workspaces.
const SETTLE: Rest = Rest {
    hold: Duration::from_millis(60),
    limit: Duration::from_millis(600),
    poll: Duration::from_millis(15),
};
const ACCESSIBILITY: &str = "Allow Nimble in System Settings → Privacy & Security → Accessibility.";

struct Known<E = CFType> {
    pid: i32,
    element: E,
    id: WindowId,
    number: Option<u32>,
    settable: bool,
}

fn adopt<E>(
    known: &mut BTreeMap<WindowId, Known<E>>,
    pid: i32,
    element: E,
    number: Option<u32>,
) -> Result<WindowId, E> {
    let same = known
        .values_mut()
        .find(|known| number.is_some() && known.pid == pid && known.number == number);
    match same {
        Some(known) => {
            known.element = element;
            known.settable = false;
            Ok(known.id)
        }
        None => Err(element),
    }
}

/// Finds a window by its element. A window whose number macOS could not read
/// when it was first seen, such as one from an app too busy to answer, asks
/// again, so it does not stay without a number for good.
fn known_element<E: PartialEq>(
    known: &mut BTreeMap<WindowId, Known<E>>,
    pid: i32,
    element: &E,
    read_number: impl FnOnce(&E) -> Option<u32>,
) -> Option<WindowId> {
    let id = known
        .values()
        .find(|known| known.pid == pid && known.element == *element)?
        .id;
    if known[&id].number.is_none()
        && let Some(number) = read_number(element)
        && !known
            .values()
            .any(|other| other.pid == pid && other.number == Some(number))
        && let Some(found) = known.get_mut(&id)
    {
        found.number = Some(number);
    }
    Some(id)
}

struct TabRead<'a, E> {
    pid: i32,
    last: &'a [(WindowId, Rect)],
    listed: &'a [E],
    windows: &'a [(E, Rect)],
    server_before: &'a [ServerWindow],
    server: &'a [ServerWindow],
}

fn follow_tabs<E: PartialEq + Clone>(
    known: &mut BTreeMap<WindowId, Known<E>>,
    read: &TabRead<'_, E>,
    read_number: impl Fn(&E) -> Option<u32>,
    on_another_space: impl Fn(u32) -> bool,
    parked: impl Fn(Rect) -> bool,
    identify: impl Fn(&E, u32) -> Option<Identity>,
) -> Vec<TabChange> {
    let mut changes = Vec::new();
    let server_window = |listed: &[ServerWindow], number: u32| {
        listed
            .iter()
            .find(|(candidate, ..)| *candidate == number)
            .copied()
    };
    let mut unlisted: Vec<(WindowId, u32, Rect)> = read
        .last
        .iter()
        .filter_map(|&(id, frame)| {
            let known = known.get(&id)?;
            let number = known.number?;
            (!read.listed.contains(&known.element) && !on_screen(number, read.server))
                .then_some((id, number, frame))
        })
        .collect();
    if unlisted.is_empty() {
        return changes;
    }
    let appeared: Vec<(&E, Rect, u32)> = read
        .windows
        .iter()
        .filter_map(|(element, frame)| Some((element, *frame, read_number(element)?)))
        .filter(|(element, _, number)| {
            !known.values().any(|known| {
                known.pid == read.pid
                    && (known.element == **element || known.number == Some(*number))
                    && read.last.iter().any(|(id, _)| *id == known.id)
            })
        })
        .collect();
    let certain_while_hidden = appeared
        .iter()
        .filter(|(_, frame, _)| parked(*frame))
        .count()
        == 1
        && unlisted.iter().filter(|(.., last)| parked(*last)).count() == 1;
    for (element, frame, number) in appeared {
        let hidden = parked(frame);
        if hidden && !certain_while_hidden {
            continue;
        }
        let same_place = |other: Rect| same_place(other, frame);
        let found = unlisted.iter().position(|&(_, old, last)| {
            let behind_the_new_tab = match server_window(read.server, old) {
                Some((.., now)) => {
                    (same_place(last) || now.is_some_and(same_place)) && !on_another_space(old)
                }
                None => same_place(last) && server_window(read.server_before, number).is_some(),
            };
            behind_the_new_tab && (!hidden || parked(last))
        });
        let Some(found) = found else {
            continue;
        };
        let (id, old, _) = unlisted[found];
        let identity = identify(element, number);
        if hidden && identity.is_none() {
            continue;
        }
        unlisted.swap_remove(found);
        if let Some(now) = identity {
            let before = Identity {
                number: old,
                ..now.clone()
            };
            changes.push((before, now));
        }
        known.retain(|other, known| {
            *other == id
                || known.pid != read.pid
                || (known.element != *element && known.number != Some(number))
        });
        if let Some(tab) = known.get_mut(&id) {
            tab.element = element.clone();
            tab.number = Some(number);
            tab.settable = false;
        }
    }
    changes
}

fn same_place(a: Rect, b: Rect) -> bool {
    a.x.abs_diff(b.x) <= 2 && a.y.abs_diff(b.y) <= 2 && a.width.abs_diff(b.width) <= 2
}

fn note_tab_change(changes: &mut Vec<TabChange>, (before, now): TabChange) {
    for (_, earlier) in changes.iter_mut() {
        if earlier.is_window_of(&before) {
            *earlier = now.clone();
        }
    }
    changes.retain(|(earlier, _)| !earlier.is_window_of(&now));
    changes.push((before, now));
}

fn tab_in_place(
    identity: &Identity,
    parked: Rect,
    others: &[u32],
    listed: &[(u32, Option<Rect>)],
) -> Option<u32> {
    let is_listed = |number: u32| listed.iter().any(|(listed, _)| *listed == number);
    if is_listed(identity.number) || !others.iter().all(|&other| is_listed(other)) {
        return None;
    }
    let mut candidates = listed.iter().filter(|(number, frame)| {
        !others.contains(number) && frame.is_some_and(|frame| same_place(frame, parked))
    });
    let (number, _) = candidates.next()?;
    candidates.next().is_none().then_some(*number)
}

fn withheld<E: PartialEq>(app: &E, mut windows: impl Iterator<Item = E>) -> bool {
    windows.any(|window| window == *app)
}

fn still_listed(number: Option<u32>, listed: Option<&[ServerWindow]>, returning: bool) -> bool {
    let Some(number) = number else {
        return false;
    };
    listed.is_none_or(|listed| {
        on_screen(number, listed)
            || (returning && listed.iter().any(|(candidate, ..)| *candidate == number))
    })
}

pub(super) struct AxDesktop {
    app: tauri::AppHandle,
    known: BTreeMap<WindowId, Known>,
    overlay: String,
    next: WindowId,
    last: HashMap<i32, Vec<Observed>>,
    scanned: HashMap<i32, Scan>,
    stale: std::collections::BTreeSet<WindowId>,
    complete_snapshot: bool,
    patient_until: Option<Instant>,
    missing: HashMap<WindowId, Instant>,
    left: bool,
    returning_until: Option<Instant>,
    glide: Glides<AxGlider>,
    /// New windows' titles, for title rules. Held in memory only.
    titles: super::title_latch::TitleWatch,
    /// Titles of dialogs no rule brought in, by app and element, so each is
    /// read only in its first 2 seconds. Held in memory only.
    dialog_titles: super::title_latch::HeldTitles<(i32, CFType)>,
    dialog_rules: super::DialogRules,
    brought_in: std::collections::BTreeSet<WindowId>,
    tab_changes: Vec<TabChange>,
}

const RESCAN: Duration = Duration::from_secs(3);

type ServerWindow = (u32, i64, bool, Option<Rect>);

type Placement = (WindowId, SendElement, bool, Rect);

struct Scan {
    windows: Vec<ServerWindow>,
    at: Instant,
}

fn unchanged(scan: Option<&Scan>, windows: &[ServerWindow], now: Instant) -> bool {
    scan.is_some_and(|scan| {
        scan.windows == windows && now.saturating_duration_since(scan.at) < RESCAN
    })
}

const MISSING_WAIT: Duration = Duration::from_secs(2);

fn on_screen(number: u32, listed: &[ServerWindow]) -> bool {
    listed
        .iter()
        .any(|(candidate, layer, shown, _)| *candidate == number && *layer == 0 && *shown)
}

fn set_aside(element: &CFType) -> bool {
    let subrole = string(element, "AXSubrole").ok().flatten();
    matches!(attribute(element, "AXRole"), Err(INVALID_ELEMENT))
        || flag(element, "AXMinimized") == Ok(true)
        || flag(element, "AXFullScreen") == Ok(true)
        || subrole.is_some_and(|subrole| subrole != "AXStandardWindow")
}

struct AxGlider;

struct Flying {
    pid: i32,
    element: CFType,
    last: Rect,
}

unsafe impl Send for Flying {}

impl Glider for AxGlider {
    type Window = Flying;
    type Hold = LayoutChange;

    fn button_down(&self) -> bool {
        super::watch::button_down()
    }

    fn write(&self, window: &mut Flying, frame: Rect) -> Duration {
        let wrote = Instant::now();
        let last = std::mem::replace(&mut window.last, frame);
        write_frame(&window.element, last, frame);
        wrote.elapsed()
    }

    fn finish(&self, window: &mut Flying, frame: Rect) -> Option<Rect> {
        let _ = place_window(window.pid, &window.element, frame);
        eligible(&window.element, false).ok().flatten()
    }
}

fn write_frame(element: &CFType, last: Rect, frame: Rect) {
    let position = CGPoint::new(f64::from(frame.x), f64::from(frame.y));
    let size = CGSize::new(f64::from(frame.width), f64::from(frame.height));
    let resize = || {
        if settable(element, "AXSize") {
            set_geometry(element, "AXSize", SIZE, &size);
        }
    };
    if frame.width < last.width || frame.height < last.height {
        resize();
        set_geometry(element, "AXPosition", POSITION, &position);
    } else {
        set_geometry(element, "AXPosition", POSITION, &position);
        resize();
    }
}

fn backoff(pause: Duration, longest: Duration) -> Duration {
    (pause * 2).min(longest)
}

fn poll_until(within: Duration, longest: Duration, mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + within;
    let mut pause = Duration::from_millis(1);
    loop {
        if done() {
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        std::thread::sleep(pause.min(deadline - now));
        pause = backoff(pause, longest);
    }
}

fn stage_manager_on() -> bool {
    use core_foundation::string::CFStringRef;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFPreferencesAppSynchronize(application: CFStringRef) -> u8;
        fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
    }

    let domain = CFString::from_static_string("com.apple.WindowManager");
    let key = CFString::from_static_string("GloballyEnabled");
    let value = unsafe {
        CFPreferencesAppSynchronize(domain.as_concrete_TypeRef());
        CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), domain.as_concrete_TypeRef())
    };
    if value.is_null() {
        return false;
    }
    unsafe { CFType::wrap_under_create_rule(value) }
        .downcast::<CFBoolean>()
        .is_some_and(bool::from)
}

fn reduce_motion() -> bool {
    autoreleasepool(|_| NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion())
}

unsafe impl Send for AxDesktop {}

fn set_timeout(element: &CFType) -> Result<(), String> {
    wait_up_to(element, APP_TIMEOUT)
}

fn wait_up_to(element: &CFType, seconds: f32) -> Result<(), String> {
    let result = set_messaging_timeout(element, seconds);
    (result == 0)
        .then_some(())
        .ok_or_else(|| format!("Could not set Accessibility timeout ({result})."))
}

fn attribute(element: &CFType, name: &str) -> Result<Option<CFType>, i32> {
    match copy_attribute(element, &CFString::new(name)) {
        (0, Some(value)) => Ok(Some(value)),
        (0 | -25205 | -25212, _) => Ok(None),
        (code, _) => Err(code),
    }
}

fn focused_window_app(known: &BTreeMap<WindowId, Known>) -> Option<FocusedWindowApp> {
    let system = system_wide_element()?;
    set_timeout(&system).ok()?;
    let element = attribute(&system, "AXFocusedApplication").ok()??;
    let ax_type = element_type_id();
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
    let pid = element_pid(&window).ok()?;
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
            window: matching_window(known.values().filter(|k| k.pid == pid), &window),
            name: app.localizedName().map(|name| name.to_string()),
            bundle_id: app.bundleIdentifier().map(|id| id.to_string()),
        })
    })
}

fn unlisted_traits(
    subrole: Option<&str>,
    like_dialog: bool,
    can_resize: bool,
    title: String,
) -> Option<super::WindowTraits> {
    let dialog = subrole_kind(subrole, like_dialog, true)?;
    Some(super::WindowTraits {
        title,
        dialog,
        fixed_size: !dialog && !can_resize,
        ..Default::default()
    })
}

fn focused_unlisted(known: &BTreeMap<WindowId, Known>) -> Option<Observed> {
    let system = system_wide_element()?;
    set_timeout(&system).ok()?;
    let own = std::process::id().cast_signed();
    let pid = attribute(&system, "AXFocusedApplication")
        .ok()
        .flatten()
        .and_then(|app| element_pid(&app).ok())
        .filter(|pid| *pid != own)
        .or_else(|| {
            autoreleasepool(|_| {
                NSWorkspace::sharedWorkspace()
                    .frontmostApplication()
                    .map(|app| app.processIdentifier())
            })
        })
        .filter(|pid| *pid != own)?;
    let app = application_element(pid)?;
    set_timeout(&app).ok()?;
    let window = attribute(&app, "AXFocusedWindow").ok()??;
    if window.type_of() != element_type_id() {
        return None;
    }
    set_timeout(&window).ok()?;
    if matching_window(known.values().filter(|known| known.pid == pid), &window).is_some()
        || string(&window, "AXRole").ok()?.as_deref() != Some("AXWindow")
    {
        return None;
    }
    let traits = unlisted_traits(
        string(&window, "AXSubrole").ok()?.as_deref(),
        is_file_panel(string(&window, "AXIdentifier").ok().flatten().as_deref())
            || picture_in_picture(&window, None) == Ok(true),
        settable(&window, "AXSize"),
        string(&window, "AXTitle")
            .ok()
            .flatten()
            .unwrap_or_default(),
    )?;
    autoreleasepool(|_| {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
        Some(Observed {
            id: 0,
            bundle_id: app.bundleIdentifier().map(|id| id.to_string().into()),
            app_ids: Vec::new(),
            app_name: app.localizedName()?.to_string().into(),
            traits,
            frame: Rect::default(),
        })
    })
}

fn no_window_in_front(
    focused: Result<Option<bool>, i32>,
    main: impl FnOnce() -> Result<Option<bool>, i32>,
) -> bool {
    let minimised = match focused {
        Ok(None) => main(),
        read => read,
    };
    matches!(minimised, Ok(None | Some(true)))
}

fn front_app_shows_no_window() -> Option<bool> {
    let system = system_wide_element()?;
    set_timeout(&system).ok()?;
    let app = match attribute(&system, "AXFocusedApplication").ok()? {
        Some(app) => app,
        None => application_element(autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| app.processIdentifier())
        })?)?,
    };
    set_timeout(&app).ok()?;
    let minimised = |name: &str| {
        attribute(&app, name)?
            .map(|window| {
                set_messaging_timeout(&window, APP_TIMEOUT);
                flag(&window, "AXMinimized")
            })
            .transpose()
    };
    Some(no_window_in_front(minimised("AXFocusedWindow"), || {
        minimised("AXMainWindow")
    }))
}

fn matching_window<'a>(
    mut known: impl Iterator<Item = &'a Known> + Clone,
    window: &CFType,
) -> Option<WindowId> {
    if let Some(found) = known.clone().find(|k| k.element == *window) {
        return Some(found.id);
    }
    let number = window_number(window)?;
    known.find(|k| k.number == Some(number)).map(|k| k.id)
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
    attribute_settable(element, &CFString::new(name)).unwrap_or(false)
}

fn set_geometry<T: Copy + 'static>(element: &CFType, name: &str, kind: u32, data: &T) -> i32 {
    let (target, name, data) = (element.clone(), name.to_owned(), *data);
    ax_write(element, move || {
        set_geometry_now(&target, &name, kind, &data)
    })
}

fn set_geometry_now<T>(element: &CFType, name: &str, kind: u32, data: &T) -> i32 {
    let name = CFString::new(name);
    let value = unsafe { AXValueCreate(kind, (data as *const T).cast()) };
    if value.is_null() {
        return -1;
    }
    let value = unsafe { CFType::wrap_under_create_rule(value) };
    set_attribute(element, &name, &value)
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
    if kind == value_type_id() && value_type(&value) == AX_ERROR_VALUE {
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

/// The subroles macOS gives dialogs. A dialog is read only when a float
/// rule could bring it in, and needs only a position Nimble can set.
const DIALOG_SUBROLES: [&str; 2] = ["AXDialog", "AXSystemDialog"];

const FILE_PANELS: [&str; 2] = ["open-panel", "save-panel"];

fn is_file_panel(identifier: Option<&str>) -> bool {
    identifier.is_some_and(|identifier| FILE_PANELS.contains(&identifier))
}

fn window_layer(number: u32, listed: Option<&[ServerWindow]>) -> Option<i64> {
    use core_foundation::{dictionary::CFDictionary, number::CFNumber};
    use core_graphics::window::{
        copy_window_info, kCGWindowLayer, kCGWindowListOptionIncludingWindow,
    };
    if let Some((_, layer, ..)) =
        listed.and_then(|listed| listed.iter().find(|(listed, ..)| *listed == number))
    {
        return Some(*layer);
    }
    let list = copy_window_info(kCGWindowListOptionIncludingWindow, number)?;
    let item = *list.get(0)?;
    if item.is_null() {
        return None;
    }
    let info: CFDictionary<CFString, CFType> =
        unsafe { CFDictionary::wrap_under_get_rule(item.cast()) };
    let layer = unsafe { CFString::wrap_under_get_rule(kCGWindowLayer) };
    info.find(&layer)?.downcast::<CFNumber>()?.to_i64()
}

fn is_picture_in_picture(minimise_enabled: Option<bool>, has_full_screen_button: bool) -> bool {
    minimise_enabled == Some(false) && !has_full_screen_button
}

fn picture_in_picture(window: &CFType, listed: Option<&[ServerWindow]>) -> Result<bool, i32> {
    let layer = window_number(window).and_then(|number| window_layer(number, listed));
    if layer.is_none_or(|layer| layer <= 0) {
        return Ok(false);
    }
    let minimise_enabled = match attribute(window, "AXMinimizeButton")? {
        Some(button) => attribute(&button, "AXEnabled")?
            .and_then(|enabled| enabled.downcast::<CFBoolean>())
            .map(bool::from),
        None => None,
    };
    let has_full_screen_button = attribute(window, "AXFullScreenButton")?.is_some();
    Ok(is_picture_in_picture(
        minimise_enabled,
        has_full_screen_button,
    ))
}

/// Whether a window with this subrole is one Nimble reads, and whether it is
/// a dialog.
fn subrole_kind(subrole: Option<&str>, like_dialog: bool, dialogs: bool) -> Option<bool> {
    match subrole {
        Some("AXStandardWindow") if !like_dialog => Some(false),
        Some("AXStandardWindow") if dialogs => Some(true),
        Some(subrole) if dialogs && DIALOG_SUBROLES.contains(&subrole) => Some(true),
        _ => None,
    }
}

fn kind_of(dialog: bool, can_resize: bool) -> WindowKind {
    if dialog {
        WindowKind::Dialog
    } else if can_resize {
        WindowKind::Normal
    } else {
        WindowKind::FixedSize
    }
}

fn eligible_window_from_batch(
    values: &[CFTypeRef],
    overlay: bool,
    by_rule: bool,
    mut is_settable: impl FnMut(&str) -> bool,
) -> Result<Option<(Rect, WindowKind)>, i32> {
    let role = batch_string(decode_batch_item(values[0]))?;
    if role.as_deref() != Some("AXWindow") {
        return Ok(None);
    }
    let dialog = if overlay {
        false
    } else {
        let subrole = batch_string(decode_batch_item(values[1]))?;
        let identifier = values
            .get(6)
            .and_then(|&value| batch_string(decode_batch_item(value)).ok().flatten());
        match subrole_kind(
            subrole.as_deref(),
            is_file_panel(identifier.as_deref()),
            by_rule,
        ) {
            Some(dialog) => dialog,
            None => return Ok(None),
        }
    };
    let base = if overlay { 1 } else { 2 };
    if batch_flag(decode_batch_item(values[base]))?
        || batch_flag(decode_batch_item(values[base + 1]))?
        || !is_settable("AXPosition")
    {
        return Ok(None);
    }
    let kind = kind_of(dialog, overlay || dialog || is_settable("AXSize"));
    if kind == WindowKind::FixedSize && !by_rule {
        return Ok(None);
    }
    let position = decode_geometry::<CGPoint>(decode_batch_item(values[base + 2])?, POSITION);
    let size = decode_geometry::<CGSize>(decode_batch_item(values[base + 3])?, SIZE);
    Ok(position.zip(size).map(|(position, size)| {
        (
            Rect {
                x: position.x.round() as i32,
                y: position.y.round() as i32,
                width: size.width.round() as i32,
                height: size.height.round() as i32,
            },
            kind,
        )
    }))
}

fn eligible_sequential(
    window: &CFType,
    overlay: bool,
    by_rule: bool,
) -> Result<Option<(Rect, WindowKind)>, i32> {
    if string(window, "AXRole")?.as_deref() != Some("AXWindow") {
        return Ok(None);
    }
    let dialog = if overlay {
        false
    } else {
        let subrole = string(window, "AXSubrole")?;
        let identifier = string(window, "AXIdentifier").ok().flatten();
        match subrole_kind(
            subrole.as_deref(),
            is_file_panel(identifier.as_deref()),
            by_rule,
        ) {
            Some(dialog) => dialog,
            None => return Ok(None),
        }
    };
    if flag(window, "AXMinimized")?
        || flag(window, "AXFullScreen")?
        || !settable(window, "AXPosition")
    {
        return Ok(None);
    }
    let kind = kind_of(dialog, overlay || dialog || settable(window, "AXSize"));
    if kind == WindowKind::FixedSize && !by_rule {
        return Ok(None);
    }
    let position = geometry::<CGPoint>(window, "AXPosition", POSITION)?;
    let size = geometry::<CGSize>(window, "AXSize", SIZE)?;
    Ok(position.zip(size).map(|(position, size)| {
        (
            Rect {
                x: position.x.round() as i32,
                y: position.y.round() as i32,
                width: size.width.round() as i32,
                height: size.height.round() as i32,
            },
            kind,
        )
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
            CFString::from_static_string("AXIdentifier"),
        ])
    }
}

fn identity_eligible_attributes() -> CFArray<CFString> {
    CFArray::from_CFTypes(&[
        CFString::from_static_string("AXIdentifier"),
        CFString::from_static_string("AXRole"),
        CFString::from_static_string("AXSubrole"),
        CFString::from_static_string("AXMinimized"),
        CFString::from_static_string("AXFullScreen"),
        CFString::from_static_string("AXPosition"),
        CFString::from_static_string("AXSize"),
    ])
}

fn identity_eligible_from_batch(
    values: &[CFTypeRef],
    expected_identifier: &str,
    is_settable: impl FnMut(&str) -> bool,
) -> Result<Option<Rect>, i32> {
    let identifier = batch_string(decode_batch_item(values[0]))?.unwrap_or_default();
    if identifier != expected_identifier {
        return Ok(None);
    }
    Ok(eligible_window_from_batch(&values[1..], false, true, is_settable)?.map(|(frame, _)| frame))
}

fn eligible_with_attributes(
    window: &CFType,
    overlay: bool,
    by_rule: bool,
    attributes: &CFArray<CFString>,
    confirmed: bool,
) -> Result<Option<(Rect, WindowKind)>, i32> {
    let batch = copy_attributes(window, attributes).ok();
    let items = batch.as_ref().map(CFArray::get_all_values);
    let found = match items {
        Some(items) if items.len() == attributes.len() as usize => {
            eligible_window_from_batch(&items, overlay, by_rule, |name| {
                confirmed || settable(window, name)
            })
        }
        // Any failure of the batch call falls back to one-at-a-time reads, so a
        // window is judged exactly as before batching, including which errors
        // skip only that window and which stop the app's scan.
        _ => eligible_sequential(window, overlay, by_rule),
    }?;
    Ok(found.filter(|(_, kind)| *kind != WindowKind::FixedSize || refuses_resizing(window)))
}

fn refuses_resizing(window: &CFType) -> bool {
    attribute_settable(window, &CFString::from_static_string("AXSize")) == Ok(false)
}

fn eligible(window: &CFType, by_rule: bool) -> Result<Option<Rect>, i32> {
    let attributes = eligible_attributes(false);
    Ok(
        eligible_with_attributes(window, false, by_rule, &attributes, false)?
            .map(|(frame, _)| frame),
    )
}

fn minimised_frame(window: &CFType) -> Option<Rect> {
    let attributes = eligible_attributes(false);
    let array = copy_attributes(window, &attributes).ok()?;
    let items = array.get_all_values();
    (items.len() == attributes.len() as usize)
        .then(|| minimised_from_batch(&items, |name| settable(window, name)))
        .flatten()
}

fn minimised_from_batch(
    values: &[CFTypeRef],
    is_settable: impl FnMut(&str) -> bool,
) -> Option<Rect> {
    if batch_flag(decode_batch_item(values[2])) != Ok(true) {
        return None;
    }
    let mut shown = values.to_vec();
    shown[2] = CFBoolean::false_value().as_CFTypeRef();
    let (frame, _) = eligible_window_from_batch(&shown, false, true, is_settable).ok()??;
    Some(frame)
}

struct App {
    pid: i32,
    bundle_id: Option<smol_str::SmolStr>,
    name: smol_str::SmolStr,
    hidden: bool,
    overlay: bool,
    by_rule: bool,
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
                if app.isTerminated()
                    || pid <= 0
                    || (pid as u32 == std::process::id() && !crate::main_window::managed())
                {
                    return None;
                }
                let bundle_id = app.bundleIdentifier().map(|id| id.to_string());
                let name = app
                    .localizedName()
                    .map(|name| name.to_string())
                    .or_else(|| bundle_id.clone())
                    .unwrap_or_default();
                let overlay = !overlay.is_empty()
                    && (super::rules::same_name(&name, overlay)
                        || bundle_id.as_deref() == Some(overlay));
                // Nimble runs as a background app with no Dock icon, but its
                // own window is tiled when the user asks for that.
                let own = pid as u32 == std::process::id();
                if !overlay
                    && !own
                    && app.activationPolicy() != NSApplicationActivationPolicy::Regular
                {
                    return None;
                }
                Some(App {
                    pid,
                    name: name.into(),
                    bundle_id: bundle_id.map(Into::into),
                    hidden: app.isHidden(),
                    overlay,
                    by_rule: false,
                })
            })
            .collect()
    })
}

fn perform_raise(known: &Known) -> Result<(), String> {
    let element = known.element.clone();
    let result = ax_write(&known.element, move || {
        perform_action(&element, &CFString::new("AXRaise"))
    });
    match result {
        0 => Ok(()),
        API_DISABLED => Err(ACCESSIBILITY.into()),
        _ => Err("The window did not rise.".into()),
    }
}

impl AxDesktop {
    pub(super) fn new(app: tauri::AppHandle) -> Self {
        Self {
            app,
            known: BTreeMap::new(),
            overlay: String::new(),
            next: 0,
            last: HashMap::new(),
            scanned: HashMap::new(),
            stale: Default::default(),
            complete_snapshot: false,
            patient_until: None,
            missing: HashMap::new(),
            left: false,
            returning_until: None,
            glide: Glides::new(AxGlider),
            titles: Default::default(),
            dialog_titles: Default::default(),
            dialog_rules: Default::default(),
            brought_in: Default::default(),
            tab_changes: Vec::new(),
        }
    }

    fn identify(&mut self, pid: i32, element: CFType) -> WindowId {
        if let Some(id) = known_element(&mut self.known, pid, &element, window_number) {
            return id;
        }
        let number = window_number(&element);
        let element = match adopt(&mut self.known, pid, element, number) {
            Ok(id) => return id,
            Err(element) => element,
        };
        self.next += 1;
        self.known.insert(
            self.next,
            Known {
                pid,
                element,
                id: self.next,
                number,
                settable: false,
            },
        );
        self.next
    }

    fn scan(&mut self, full: bool) -> Result<Vec<Observed>, String> {
        self.complete_snapshot = false;
        if !process_trusted() {
            return Err(ACCESSIBILITY.into());
        }
        let deadline = Instant::now() + READ_TIME;
        let mut apps = running_apps(&self.overlay);
        for app in &mut apps {
            app.by_rule = !app.overlay
                && (!self.dialog_rules.is_empty()
                    || self
                        .brought_in
                        .iter()
                        .any(|id| self.known.get(id).is_some_and(|known| known.pid == app.pid)));
        }
        let mut server = server_windows();
        let returning = self.returning();
        self.dialog_titles
            .retain(|(pid, _)| apps.iter().any(|app| app.pid == *pid));
        self.known.retain(|_, known| {
            apps.iter().any(|app| app.pid == known.pid) || {
                let listed = server
                    .as_ref()
                    .map(|server| server.get(&known.pid).map_or(&[][..], Vec::as_slice));
                still_listed(known.number, listed, returning)
            }
        });
        let mut last = HashMap::new();
        let mut scanned = HashMap::new();
        let mut out = Vec::new();
        self.stale.clear();
        let mut complete = true;
        enum Plan<'a> {
            Cached(&'a App, Vec<Observed>, Option<Scan>),
            Read {
                app: &'a App,
                listed: Option<Vec<ServerWindow>>,
                confirmed: Vec<SendElement>,
                at: Instant,
            },
        }
        let mut plans = Vec::new();
        let mut uncached_external = 0usize;
        let own_pid = std::process::id();
        for app in apps.iter().filter(|app| !app.hidden) {
            let now = Instant::now();
            let listed = server
                .as_mut()
                .map(|server| server.remove(&app.pid).unwrap_or_default());
            if !full
                && let Some(listed) = &listed
                && unchanged(self.scanned.get(&app.pid), listed, now)
                && let Some(mut windows) = self.last.remove(&app.pid)
            {
                for window in &mut windows {
                    window.bundle_id.clone_from(&app.bundle_id);
                    window.app_name.clone_from(&app.name);
                }
                plans.push(Plan::Cached(app, windows, self.scanned.remove(&app.pid)));
                continue;
            }
            let confirmed = if app.overlay {
                Vec::new()
            } else {
                self.known
                    .values()
                    .filter(|known| known.pid == app.pid && known.settable)
                    .map(|known| SendElement(known.element.clone()))
                    .collect()
            };
            if app.pid.unsigned_abs() != own_pid {
                uncached_external += 1;
            }
            plans.push(Plan::Read {
                app,
                listed,
                confirmed,
                at: now,
            });
        }
        let mut reads: Vec<Option<Result<AppRead, i32>>> = (0..plans.len()).map(|_| None).collect();
        if uncached_external > 1 {
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                let mut own = None;
                for (index, plan) in plans.iter_mut().enumerate() {
                    let Plan::Read {
                        app,
                        listed,
                        confirmed,
                        ..
                    } = plan
                    else {
                        continue;
                    };
                    let app = *app;
                    let listed = listed.as_deref();
                    let confirmed = std::mem::take(confirmed);
                    if app.pid.unsigned_abs() == own_pid {
                        own = Some((index, app, listed, confirmed));
                        continue;
                    }
                    handles.push((
                        index,
                        scope.spawn(move || {
                            if Instant::now() < deadline {
                                read_app_windows(app, listed, &confirmed, deadline)
                            } else {
                                Err(CANNOT_COMPLETE)
                            }
                        }),
                    ));
                }
                if let Some((index, app, listed, confirmed)) = own {
                    reads[index] = Some(if Instant::now() < deadline {
                        read_app_windows(app, listed, &confirmed, deadline)
                    } else {
                        Err(CANNOT_COMPLETE)
                    });
                }
                for (index, handle) in handles {
                    reads[index] = Some(handle.join().unwrap_or(Err(CANNOT_COMPLETE)));
                }
            });
        }
        for (index, plan) in plans.into_iter().enumerate() {
            match plan {
                Plan::Cached(app, windows, scan) => {
                    out.extend(windows.iter().cloned());
                    last.insert(app.pid, windows);
                    if let Some(scan) = scan {
                        scanned.insert(app.pid, scan);
                    }
                }
                Plan::Read {
                    app,
                    listed,
                    confirmed,
                    at,
                } => {
                    let read = match reads[index].take() {
                        Some(read) => read,
                        None if Instant::now() < deadline => {
                            read_app_windows(app, listed.as_deref(), &confirmed, deadline)
                        }
                        None => Err(CANNOT_COMPLETE),
                    };
                    let windows = match read {
                        Ok(app_read) => {
                            let mut windows = self.apply_app_read(app, listed.as_deref(), app_read);
                            let missed = match &listed {
                                Some(listed) if !app.overlay => {
                                    self.missed(app.pid, &windows, listed, at)
                                }
                                _ => Vec::new(),
                            };
                            if !missed.is_empty() {
                                complete = false;
                                self.stale.extend(missed.iter().map(|window| window.id));
                                windows.extend(missed);
                            } else if let Some(listed) = listed {
                                scanned.insert(
                                    app.pid,
                                    Scan {
                                        windows: listed,
                                        at,
                                    },
                                );
                            }
                            windows
                        }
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
            }
        }
        self.missing.retain(|id, _| self.stale.contains(id));
        self.last = last;
        self.scanned = scanned;
        self.complete_snapshot = complete;
        Ok(out)
    }

    fn follow_tabs(&mut self, app: &App, server: &[ServerWindow], read: &AppRead) {
        let pid = app.pid;
        let Some(last) = self.last.get(&pid) else {
            return;
        };
        let last: Vec<_> = last
            .iter()
            .map(|window| (window.id, window.frame))
            .collect();
        let listed: Vec<_> = read
            .listed
            .iter()
            .map(|SendElement(window)| window.clone())
            .collect();
        let windows: Vec<_> = read
            .identified
            .iter()
            .filter(|(.., kind)| *kind == WindowKind::Normal)
            .map(|(SendElement(window), frame, _)| (window.clone(), *frame))
            .collect();
        let changes = follow_tabs(
            &mut self.known,
            &TabRead {
                pid,
                last: &last,
                listed: &listed,
                windows: &windows,
                server_before: self
                    .scanned
                    .get(&pid)
                    .map_or(&[], |scan| scan.windows.as_slice()),
                server,
            },
            window_number,
            crate::highlight::on_another_space,
            |frame| {
                display_topology().is_ok_and(|topology| super::isolation::hidden(frame, &topology))
            },
            |window, number| {
                Some(Identity {
                    pid,
                    started: process_start(pid).ok()??,
                    bundle_id: app.bundle_id.as_ref()?.to_string(),
                    identifier: string(window, "AXIdentifier").ok()?.unwrap_or_default(),
                    number,
                })
            },
        );
        for change in changes {
            note_tab_change(&mut self.tab_changes, change);
        }
    }

    fn missed(
        &mut self,
        pid: i32,
        read: &[Observed],
        listed: &[ServerWindow],
        now: Instant,
    ) -> Vec<Observed> {
        let Some(last) = self.last.get(&pid) else {
            return Vec::new();
        };
        last.iter()
            .filter(|window| !read.iter().any(|found| found.id == window.id))
            .filter(|window| {
                self.known.get(&window.id).is_some_and(|known| {
                    known.number.is_some_and(|number| on_screen(number, listed))
                        && !set_aside(&known.element)
                })
            })
            .filter(|window| {
                let since = *self.missing.entry(window.id).or_insert(now);
                now.saturating_duration_since(since) < MISSING_WAIT
            })
            .cloned()
            .collect()
    }

    fn selected_tab(&self, identity: &Identity) -> Identity {
        let still_known = self
            .known
            .values()
            .any(|known| known.pid == identity.pid && known.number == Some(identity.number));
        self.tab_changes
            .iter()
            .find(|(before, _)| !still_known && before.is_window_of(identity))
            .map_or(identity, |(_, now)| now)
            .clone()
    }

    fn resolve_identity(
        &mut self,
        identity: &Identity,
        apps: Apps,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        let identity = &self.selected_tab(identity);
        let patient = self
            .patient_until
            .is_some_and(|until| Instant::now() < until);
        if let Some(found) = self.known_isolation_window(identity, patient, apps) {
            return Ok(Some(found));
        }
        loop {
            let patient = self
                .patient_until
                .is_some_and(|until| Instant::now() < until);
            match identity_window(identity, patient, apps) {
                Err(IdentityError::Read(_) | IdentityError::Unanswered) if patient => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                found => {
                    return Ok(found?
                        .map(|(element, frame)| (self.identify(identity.pid, element), frame)));
                }
            }
        }
    }

    fn known_isolation_window(
        &self,
        identity: &Identity,
        patient: bool,
        apps: Apps,
    ) -> Option<(WindowId, Rect)> {
        let known = self
            .known
            .values()
            .find(|known| known.pid == identity.pid && known.number == Some(identity.number))?;
        known_identity_frame(identity, &known.element, known.settable, patient, apps)
            .map(|frame| (known.id, frame))
    }

    fn returning(&self) -> bool {
        self.returning_until
            .is_some_and(|until| Instant::now() < until)
    }

    fn apply_app_read(
        &mut self,
        app: &App,
        server: Option<&[ServerWindow]>,
        read: AppRead,
    ) -> Vec<Observed> {
        if !app.overlay
            && let Some(server) = server
        {
            self.follow_tabs(app, server, &read);
        }
        let mut found = Vec::new();
        let now = Instant::now();
        for (SendElement(window), frame, kind) in read.identified {
            let element = window.clone();
            let dialog = kind == WindowKind::Dialog;
            let fixed_size = kind == WindowKind::FixedSize;
            // A dialog or fixed-size window comes in when a float rule matches
            // it, and stays while it is open, so one Nimble hid comes back even
            // if its rule goes.
            if kind != WindowKind::Normal
                && !self
                    .known
                    .values()
                    .any(|known| known.pid == app.pid && known.element == element)
                && !self.dialog_rules.floats(
                    Observed {
                        app_ids: Vec::new(),
                        id: 0,
                        bundle_id: app.bundle_id.clone(),
                        app_name: app.name.clone(),
                        traits: super::WindowTraits {
                            // Read only while the dialog is new, so a later
                            // title neither brings it in nor costs a read.
                            title: self.dialog_titles.title(
                                (app.pid, element.clone()),
                                now,
                                || {
                                    string(&element, "AXTitle")
                                        .ok()
                                        .flatten()
                                        .unwrap_or_default()
                                },
                            ),
                            dialog,
                            fixed_size,
                            ..Default::default()
                        },
                        frame,
                    }
                    .app(),
                )
            {
                continue;
            }
            let id = self.identify(app.pid, window);
            if found.iter().any(|seen: &Observed| seen.id == id) {
                continue;
            }
            if kind != WindowKind::Normal {
                self.brought_in.insert(id);
            } else if !app.overlay
                && let Some(known) = self.known.get_mut(&id)
            {
                known.settable = true;
            }
            found.push(Observed {
                app_ids: Vec::new(),
                id,
                bundle_id: app.bundle_id.clone(),
                app_name: app.name.clone(),
                traits: super::WindowTraits {
                    // Read only while the window is new, so a retile or
                    // focus move of an older window reads no title.
                    title: self.titles.title(id, now, || {
                        string(&element, "AXTitle")
                            .ok()
                            .flatten()
                            .unwrap_or_default()
                    }),
                    dialog,
                    fixed_size,
                    ..Default::default()
                },
                frame,
            });
        }
        let returning = self.returning();
        self.known.retain(|_, known| {
            known.pid != app.pid
                || read.listed.iter().any(|SendElement(w)| *w == known.element)
                || !matches!(attribute(&known.element, "AXRole"), Err(INVALID_ELEMENT))
                || still_listed(known.number, server, returning)
        });
        let known = &self.known;
        self.titles.retain(|id| known.contains_key(&id));
        self.brought_in.retain(|id| known.contains_key(id));
        self.dialog_titles.retain(|(pid, element)| {
            *pid != app.pid || read.listed.iter().any(|SendElement(w)| w == element)
        });
        found
    }
}

struct AppRead {
    identified: Vec<(SendElement, Rect, WindowKind)>,
    listed: Vec<SendElement>,
}

fn read_app_windows(
    app: &App,
    server: Option<&[ServerWindow]>,
    confirmed_elements: &[SendElement],
    deadline: Instant,
) -> Result<AppRead, i32> {
    let Some(element) = application_element(app.pid) else {
        return Ok(AppRead {
            identified: Vec::new(),
            listed: Vec::new(),
        });
    };
    set_messaging_timeout(&element, APP_TIMEOUT);
    let Some(windows) =
        attribute(&element, "AXWindows")?.and_then(|value| value.downcast::<CFArray>())
    else {
        return Ok(AppRead {
            identified: Vec::new(),
            listed: Vec::new(),
        });
    };
    let windows = windows.get_all_values();
    if withheld(
        &element,
        windows
            .iter()
            .filter(|window| !window.is_null())
            .map(|&window| unsafe { CFType::wrap_under_get_rule(window) }),
    ) {
        return Err(CANNOT_COMPLETE);
    }
    let mut identified = Vec::new();
    let mut listed = Vec::new();
    let attributes = eligible_attributes(app.overlay);
    for window in windows {
        if Instant::now() >= deadline {
            return Err(CANNOT_COMPLETE);
        }
        let window = unsafe {
            if window.is_null() {
                continue;
            }
            CFType::wrap_under_get_rule(window)
        };
        if window.type_of() != element_type_id() {
            continue;
        }
        set_messaging_timeout(&window, APP_TIMEOUT);
        if app.pid.unsigned_abs() == std::process::id()
            && !crate::main_window::manages(
                std::process::id(),
                window_number(&window).map_or(0, u64::from),
            )
        {
            continue;
        }
        listed.push(SendElement(window.clone()));
        let confirmed = !app.overlay
            && confirmed_elements
                .iter()
                .any(|SendElement(known)| *known == window);
        match eligible_with_attributes(&window, app.overlay, app.by_rule, &attributes, confirmed) {
            Ok(Some((frame, WindowKind::Normal))) if !app.overlay => {
                match picture_in_picture(&window, server) {
                    Ok(true) if app.by_rule => {
                        identified.push((SendElement(window), frame, WindowKind::Dialog));
                    }
                    Ok(true) => {}
                    Err(CANNOT_COMPLETE) => return Err(CANNOT_COMPLETE),
                    Ok(false) | Err(_) => {
                        identified.push((SendElement(window), frame, WindowKind::Normal));
                    }
                }
            }
            Ok(Some((frame, kind))) => identified.push((SendElement(window), frame, kind)),
            Ok(None) => {}
            Err(INVALID_ELEMENT) => {}
            Err(code) => return Err(code),
        }
    }
    Ok(AppRead { identified, listed })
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
            conflict |= identity.identifier.is_empty()
                || identifier.as_deref().unwrap_or_default() == identity.identifier;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Apps {
    Shown,
    ShownOrHidden,
}

fn identity_window(
    identity: &Identity,
    patient: bool,
    apps: Apps,
) -> Result<Option<(CFType, Rect)>, IdentityError> {
    if !process_trusted() {
        return Err(IdentityError::Read(ACCESSIBILITY.into()));
    }
    in_original_process(identity, process_start, || {
        eligible_identity_window(identity, patient, apps)
    })
}

fn identity_app_eligible(identity: &Identity, apps: Apps) -> bool {
    autoreleasepool(|_| {
        objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(identity.pid)
            .is_some_and(|app| {
                (apps == Apps::ShownOrHidden || !app.isHidden())
                    && !app.isTerminated()
                    && app
                        .bundleIdentifier()
                        .is_some_and(|bundle| bundle.to_string() == identity.bundle_id)
            })
    })
}

struct RestoreTimeout<'a>(&'a CFType);

impl Drop for RestoreTimeout<'_> {
    fn drop(&mut self) {
        let _ = wait_up_to(self.0, APP_TIMEOUT);
    }
}

fn should_retry_preflight_window_number(
    patient: bool,
    known_number: Option<u32>,
    server_has: impl FnOnce(u32) -> Option<bool>,
) -> bool {
    patient && known_number.and_then(server_has) == Some(true)
}

fn known_identity_frame(
    identity: &Identity,
    element: &CFType,
    confirmed: bool,
    patient: bool,
    apps: Apps,
) -> Option<Rect> {
    if !process_trusted() {
        return None;
    }
    in_original_process(identity, process_start, || {
        if !identity_app_eligible(identity, apps) {
            return Ok(None);
        }
        let _restore = RestoreTimeout(element);
        let timeout = if patient {
            PATIENT_TIMEOUT
        } else {
            APP_TIMEOUT
        };
        if wait_up_to(element, timeout).is_err()
            || !read_window_number(element, Some(identity.number))
                .is_ok_and(|number| number == Some(identity.number))
        {
            return Ok(None);
        }
        let attributes = identity_eligible_attributes();
        if let Ok(array) = copy_attributes(element, &attributes) {
            let items = array.get_all_values();
            if items.len() == attributes.len() as usize {
                return Ok(
                    identity_eligible_from_batch(&items, &identity.identifier, |name| {
                        confirmed || settable(element, name)
                    })
                    .ok()
                    .flatten(),
                );
            }
        }
        let matches = string(element, "AXIdentifier")
            .is_ok_and(|found| found.unwrap_or_default() == identity.identifier);
        Ok(matches
            .then(|| eligible(element, true).ok().flatten())
            .flatten())
    })
    .ok()
    .flatten()
}

fn hidden_tab(identity: &Identity, parked: Rect, others: &[u32]) -> Option<Identity> {
    if !process_trusted() || !identity_app_eligible(identity, Apps::ShownOrHidden) {
        return None;
    }
    let deadline = Instant::now() + READ_TIME;
    let app = application_element(identity.pid)?;
    wait_up_to(&app, APP_TIMEOUT).ok()?;
    let windows = attribute(&app, "AXWindows").ok()??.downcast::<CFArray>()?;
    let mut listed = Vec::new();
    let mut elements = Vec::new();
    for raw in windows.get_all_values() {
        if Instant::now() >= deadline || raw.is_null() {
            return None;
        }
        let element = unsafe { CFType::wrap_under_get_rule(raw) };
        if element.type_of() != element_type_id() {
            return None;
        }
        wait_up_to(&element, APP_TIMEOUT).ok()?;
        let number = read_window_number(&element, None).ok()??;
        listed.push((number, eligible(&element, false).ok()?));
        elements.push(element);
    }
    let number = tab_in_place(identity, parked, others, &listed)?;
    let index = listed.iter().position(|(listed, _)| *listed == number)?;
    Some(Identity {
        identifier: string(&elements[index], "AXIdentifier")
            .ok()?
            .unwrap_or_default(),
        number,
        ..identity.clone()
    })
}

fn eligible_identity_window(
    identity: &Identity,
    patient: bool,
    apps: Apps,
) -> Result<Option<(CFType, Rect)>, IdentityError> {
    if !identity_app_eligible(identity, apps) {
        return Err(
            identity.refusal("The original app is not currently eligible for Workspace recovery.")
        );
    }
    let unavailable = || IdentityError::Unanswered;
    let (timeout, time) = if patient {
        (PATIENT_TIMEOUT, PATIENT_TIME)
    } else {
        (APP_TIMEOUT, READ_TIME)
    };
    let deadline = Instant::now() + time;
    let Some(element) = application_element(identity.pid) else {
        return Err(unavailable());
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
        if element.type_of() != element_type_id() {
            return Err(unavailable());
        }
        wait_up_to(&element, timeout)?;
        let identifier = string(&element, "AXIdentifier").map_err(|_| unavailable())?;
        let number = sibling_number(read_window_number(&element, Some(identity.number)))?;
        Ok((element, number, identifier))
    });
    let Some(element) = match_number(identity, candidates, server_has_window)? else {
        return Ok(None);
    };
    let frame = eligible(&element, true)
        .map_err(|_| unavailable())?
        .or_else(|| {
            (apps == Apps::ShownOrHidden)
                .then(|| minimised_frame(&element))
                .flatten()
        })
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
        return Err("No display is available for Workspace recovery.".into());
    }
    topology.sort_unstable_by_key(|&(id, _)| id);
    Ok(topology)
}

impl Desktop for AxDesktop {
    fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        self.known
            .values()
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

    fn preflight_isolation(&mut self, id: WindowId) -> Result<(Identity, Rect), IdentityError> {
        if !process_trusted() {
            return Err(IdentityError::Read(ACCESSIBILITY.into()));
        }
        let unavailable = |number| IdentityError::Window {
            number,
            reason: "This window has no recoverable Accessibility identity.",
        };
        let (pid, element, known_number, confirmed) = {
            let known = self.known.get(&id).ok_or_else(|| unavailable(None))?;
            (
                known.pid,
                known.element.clone(),
                known.number,
                known.settable,
            )
        };
        let started = process_start(pid)?.ok_or_else(|| unavailable(known_number))?;
        let bundle_id = autoreleasepool(|_| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .filter(|app| !app.isHidden() && !app.isTerminated())
                .and_then(|app| app.bundleIdentifier())
                .map(|bundle| bundle.to_string())
        })
        .ok_or_else(|| unavailable(known_number))?;
        let _restore = RestoreTimeout(&element);
        let attributes = identity_eligible_attributes();
        let (number, identifier, frame) = loop {
            let patient = self
                .patient_until
                .is_some_and(|until| Instant::now() < until);
            let timeout = if patient {
                PATIENT_TIMEOUT
            } else {
                APP_TIMEOUT
            };
            let _ = wait_up_to(&element, timeout);
            let number = match read_window_number(&element, known_number) {
                Ok(Some(number)) => number,
                Ok(None) => return Err(unavailable(known_number)),
                Err(IdentityError::Window { .. })
                    if should_retry_preflight_window_number(
                        patient,
                        known_number,
                        server_has_window,
                    ) && process_start(pid)? == Some(started)
                        && self
                            .patient_until
                            .is_some_and(|until| Instant::now() < until) =>
                {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
                Err(error) => return Err(error),
            };
            if known_number.is_some_and(|original| original != number) {
                return Err(unavailable(Some(number)));
            }
            match server_has_window(number) {
                Some(true) => {}
                Some(false) => return Err(unavailable(Some(number))),
                None => {
                    return Err(IdentityError::Read(
                        "Could not read the window server's window list.".into(),
                    ));
                }
            }
            let batch = copy_attributes(&element, &attributes);
            let result = batch.as_ref().err().copied().unwrap_or(0);
            if result == API_DISABLED {
                return Err(IdentityError::Read(ACCESSIBILITY.into()));
            }
            if result == CANNOT_COMPLETE
                && patient
                && self
                    .patient_until
                    .is_some_and(|until| Instant::now() < until)
            {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            let read = if let Ok(array) = &batch {
                let items = array.get_all_values();
                if items.len() == attributes.len() as usize {
                    batch_string(decode_batch_item(items[0])).map(|identifier| {
                        let frame = eligible_window_from_batch(&items[1..], false, true, |name| {
                            confirmed || settable(&element, name)
                        })
                        .ok()
                        .flatten()
                        .map(|(frame, _)| frame);
                        (identifier.unwrap_or_default(), frame)
                    })
                } else {
                    string(&element, "AXIdentifier").map(|identifier| {
                        let frame = eligible(&element, true).ok().flatten();
                        (identifier.unwrap_or_default(), frame)
                    })
                }
            } else {
                string(&element, "AXIdentifier").map(|identifier| {
                    let frame = eligible(&element, true).ok().flatten();
                    (identifier.unwrap_or_default(), frame)
                })
            };
            match read {
                Ok((identifier, frame)) => break (number, identifier, frame),
                Err(API_DISABLED) => return Err(IdentityError::Read(ACCESSIBILITY.into())),
                Err(_)
                    if patient
                        && self
                            .patient_until
                            .is_some_and(|until| Instant::now() < until) =>
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(_) => return Err(IdentityError::Unanswered),
            }
        };
        let identity = Identity {
            pid,
            started,
            bundle_id,
            identifier,
            number,
        };
        if process_start(pid)? != Some(started) {
            return Err(identity.refusal("The window closed."));
        }
        if let Some(frame) = frame {
            return Ok((identity, frame));
        }
        let (resolved, frame) = self
            .resolve_isolation(&identity)?
            .ok_or_else(|| identity.refusal("The window closed."))?;
        if resolved != id {
            return Err(identity.refusal("The window identity changed during preflight."));
        }
        Ok((identity, frame))
    }

    fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
        let unavailable = |number| IdentityError::Window {
            number,
            reason: "This window has no recoverable Accessibility identity.",
        };
        let known = self.known.get(&id).ok_or_else(|| unavailable(None))?;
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
        self.resolve_identity(identity, Apps::Shown)
    }

    fn resolve_for_recovery(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        self.resolve_identity(identity, Apps::ShownOrHidden)
    }

    fn tab_changes(&self) -> Vec<TabChange> {
        self.tab_changes.clone()
    }

    fn tab_changes_saved(&mut self) {
        self.tab_changes.clear();
    }

    fn tabs_in_place_of(&mut self, windows: &[ParkedWindow]) -> Vec<TabChange> {
        let Some(server) = (!windows.is_empty()).then(server_windows).flatten() else {
            return Vec::new();
        };
        windows
            .iter()
            .filter_map(|window| {
                let identity = &window.identity;
                let server = server.get(&identity.pid)?;
                if on_screen(identity.number, server)
                    || (server.iter().any(|(number, ..)| *number == identity.number)
                        && crate::highlight::on_another_space(identity.number))
                {
                    return None;
                }
                let now = in_original_process(identity, process_start, || {
                    Ok(hidden_tab(identity, window.parked, &window.others))
                })
                .ok()??;
                Some((identity.clone(), now))
            })
            .collect()
    }

    fn isolation_window_visible(&self, identity: &Identity, topology: &Topology) -> bool {
        let identity = &self.selected_tab(identity);
        server_window_frame(identity.number, Some(identity.pid))
            .is_some_and(|frame| !super::isolation::hidden(frame, topology))
    }

    fn settle(&mut self) -> Result<bool, String> {
        self.glide.land(SETTLE.limit);
        let elements: Vec<CFType> = self
            .known
            .values()
            .map(|known| known.element.clone())
            .collect();
        let frames = || -> Result<Vec<Option<Rect>>, Infallible> {
            Ok(elements
                .iter()
                .map(|element| eligible(element, true).ok().flatten())
                .collect())
        };
        let Ok(()) = backoff::wait_still(&SystemClock, &SETTLE, frames);
        Ok(true)
    }

    fn complete_windows(&mut self) -> Result<Vec<Observed>, String> {
        let deadline = Instant::now() + PATIENT_TIME;
        loop {
            let windows = self.scan(false)?;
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
        self.scan(false)
    }

    fn reread_windows(&mut self) -> Result<Vec<Observed>, String> {
        self.scan(true)
    }

    fn away(&mut self) -> bool {
        let away = session_away();
        if away {
            self.left = true;
        } else if std::mem::take(&mut self.left) {
            self.returning_until = Some(Instant::now() + super::RETURN_WAIT);
        }
        away
    }

    fn still_open(&self, id: WindowId) -> bool {
        self.known
            .get(&id)
            .and_then(|known| known.number)
            .and_then(server_has_window)
            .unwrap_or(false)
    }

    fn finished_glides(&mut self) -> Vec<(WindowId, Rect)> {
        self.glide.finished_glides()
    }

    fn gliding(&self) -> std::collections::BTreeSet<WindowId> {
        self.glide.gliding()
    }

    fn stale(&self) -> std::collections::BTreeSet<WindowId> {
        self.stale.clone()
    }

    fn known_ids(&self) -> Option<std::collections::BTreeSet<WindowId>> {
        Some(self.known.keys().copied().collect())
    }

    fn dialogs_only_float(&self) -> bool {
        true
    }
    fn set_dialog_rules(&mut self, rules: super::DialogRules) {
        if self.dialog_rules != rules {
            self.dialog_rules = rules;
            self.last.clear();
            self.scanned.clear();
        }
    }

    fn set_overlay(&mut self, overlay: &str) {
        if self.overlay != overlay {
            self.overlay = overlay.to_owned();
            self.last.clear();
            self.scanned.clear();
            for known in self.known.values_mut() {
                known.settable = false;
            }
        }
    }

    fn confirms_focus(&self) -> bool {
        true
    }

    fn stage_manager(&self) -> bool {
        stage_manager_on()
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
        let known = self.known.get(&id).ok_or("The window has closed.")?;
        autoreleasepool(|_| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(known.pid)
                .ok_or("The application has closed.")?;
            let activate = !front_window(known.pid, &known.element, known.number);
            let pid = known.pid;
            let element = known.element.clone();
            if activate && !own_element(&known.element) {
                #[allow(deprecated)]
                app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
            }
            let raised = ax_write(&known.element, move || {
                if activate
                    && pid.unsigned_abs() == std::process::id()
                    && let Some(app) =
                        NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                {
                    #[allow(deprecated)]
                    app.activateWithOptions(
                        NSApplicationActivationOptions::ActivateIgnoringOtherApps,
                    );
                }
                set_attribute(
                    &element,
                    &CFString::new("AXMain"),
                    &CFBoolean::true_value().as_CFType(),
                );
                perform_action(&element, &CFString::new("AXRaise"))
            });
            if raised == API_DISABLED {
                return Err(ACCESSIBILITY.into());
            }
            let focused = poll_until(
                Duration::from_millis(350),
                Duration::from_millis(20),
                || self.focused().ok() == Some(id),
            );
            if focused {
                crate::highlight::wake_watcher();
                Ok(())
            } else {
                Err("The requested window did not receive focus.".into())
            }
        })
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        let known = self.known.get(&id).ok_or("The window has closed.")?;
        if front_window(known.pid, &known.element, known.number) {
            poll_until(
                Duration::from_millis(200),
                Duration::from_millis(10),
                || {
                    known
                        .number
                        .is_some_and(|number| front_window_number(known.pid) == Some(number))
                        || autoreleasepool(|_| {
                            NSWorkspace::sharedWorkspace()
                                .frontmostApplication()
                                .map(|app| app.processIdentifier())
                        }) == Some(known.pid)
                },
            );
        }
        perform_raise(known)
    }

    fn raise_unfocused(&self, id: WindowId, focused: WindowId) -> Result<(), String> {
        let known = self.known.get(&id).ok_or("The window has closed.")?;
        let takes_focus = id != focused
            && self
                .known
                .get(&focused)
                .is_some_and(|focused| focused.pid == known.pid);
        if takes_focus {
            return Ok(());
        }
        perform_raise(known)
    }

    fn raise_windows(&self, ids: &[WindowId], focus: Option<WindowId>) {
        if ids.is_empty() {
            return;
        }
        let to_raise = match on_screen_windows() {
            Some(on_screen) => {
                let numbers: HashMap<WindowId, u32> = ids
                    .iter()
                    .chain(focus.iter())
                    .filter_map(|&id| Some((id, self.known.get(&id)?.number?)))
                    .collect();
                windows_needing_raise(ids, focus, &numbers, &on_screen)
            }
            None => ids.to_vec(),
        };
        for id in to_raise {
            let _ = self.raise(id);
        }
    }

    fn focused(&self) -> Result<WindowId, String> {
        let mut answered = false;
        let mut focused_in = |app: &CFType, pid: Option<i32>| {
            set_timeout(app)?;
            let pid = pid.or_else(|| crate::macos_ax::element_pid(app).ok());
            for name in ["AXFocusedWindow", "AXMainWindow"] {
                let Some(window) = attribute(app, name).ok().flatten() else {
                    continue;
                };
                answered = true;
                let matched = match pid {
                    Some(pid) => matching_window(
                        self.known.values().filter(|known| known.pid == pid),
                        &window,
                    ),
                    None => matching_window(self.known.values(), &window),
                };
                if let Some(id) = matched {
                    return Ok(Some(id));
                }
            }
            Ok::<_, String>(None)
        };
        let system = system_wide_element().ok_or("No system-wide Accessibility element.")?;
        set_timeout(&system)?;
        let focused_app = attribute(&system, "AXFocusedApplication").ok().flatten();
        if let Some(app) = &focused_app
            && let Some(id) = focused_in(app, None)?
        {
            return Ok(id);
        }
        let pid = autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| app.processIdentifier())
        })
        .ok_or("No focused application.")?;
        if focused_app.is_none()
            && let Some(app) = application_element(pid)
            && let Some(id) = focused_in(&app, Some(pid))?
        {
            return Ok(id);
        }
        let known = |number: u32| {
            self.known
                .values()
                .find(|known| known.pid == pid && known.number == Some(number))
                .map(|known| known.id)
        };
        let front = front_windows();
        if !answered
            && let Some(id) = front
                .as_deref()
                .and_then(|windows| frontmost_known(pid, windows, known))
        {
            return Ok(id);
        }
        let number = front
            .as_deref()
            .and_then(|windows| front_window_number_in(pid, windows))
            .ok_or("No focused window.")?;
        known(number).ok_or_else(|| "Focus an eligible visible window first.".into())
    }
    fn is_in_front(&self, id: WindowId) -> bool {
        let window = match self.focused_window_app() {
            Some(app) => app.window,
            None => self.focus_owner().and_then(|owner| owner.window),
        };
        window == Some(id)
    }
    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        focused_window_app(&self.known)
    }
    fn focused_unlisted(&self) -> Option<Observed> {
        focused_unlisted(&self.known)
    }
    fn reports_no_active_window(&self) -> bool {
        front_app_shows_no_window().unwrap_or(false)
    }
    fn focus_owner_of(&self, id: WindowId) -> Option<super::FocusOwner> {
        let known = self.known.get(&id)?;
        if u32::try_from(known.pid) == Ok(std::process::id()) && !crate::main_window::managed() {
            return None;
        }
        Some(super::FocusOwner {
            app: known.pid,
            window: Some(id),
        })
    }
    fn focus_owner(&self) -> Option<super::FocusOwner> {
        use objc2_app_kit::NSApplicationActivationPolicy;
        let app = autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| {
                    let own = u32::try_from(app.processIdentifier()) == Ok(std::process::id());
                    (app, own)
                })
                .filter(|(app, own)| {
                    if *own {
                        crate::main_window::managed()
                    } else {
                        app.activationPolicy() == NSApplicationActivationPolicy::Regular
                    }
                })
                .map(|(app, _)| app.processIdentifier())
        })?;
        let element = application_element(app)?;
        set_timeout(&element).ok()?;
        let window = attribute(&element, "AXFocusedWindow")
            .ok()
            .flatten()
            .and_then(|window| {
                matching_window(
                    self.known.values().filter(|known| known.pid == app),
                    &window,
                )
            });
        Some(super::FocusOwner { app, window })
    }
    fn front_app_name(&self, bundle_id: &str) -> Option<String> {
        autoreleasepool(|_| {
            let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
            let id = app.bundleIdentifier()?;
            (id.to_string() == bundle_id)
                .then(|| app.localizedName().map(|name| name.to_string()))
                .flatten()
        })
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
    fn resized_by_hand(&self) -> Option<std::collections::BTreeSet<WindowId>> {
        let known = self.known.values().map(|known| (known.id, &known.element));
        Some(super::watch::resized_by_hand(known).collect())
    }
    fn pointer_moves(&self) -> Result<(), String> {
        Ok(())
    }
    fn focus_follows_pointer(&self) -> bool {
        true
    }
    fn key_down(&self) -> bool {
        key_pressed_lately()
    }
    fn pointer_holds(&self, at: (i32, i32)) -> super::pointer::Holds {
        held_by(front_under(at).as_ref(), i64::from(std::process::id()))
    }
    fn covered(&self, at: (i32, i32), id: WindowId) -> bool {
        covers_tile(
            front_under(at).as_ref(),
            |window| {
                let known = self.known.values().map(|known| (known.pid, known.number));
                may_be_managed(window, known)
            },
            || {
                window_at(at).is_some_and(|(window, _)| {
                    matching_window(self.known.values(), &window) == Some(id)
                })
            },
        )
    }
    fn move_pointer(&self, at: (i32, i32)) -> Result<(), String> {
        move_pointer(at)
    }
    fn reports_release(&self) -> bool {
        true
    }
    fn window_number(&self, id: WindowId) -> Option<u32> {
        self.known.get(&id)?.number
    }
    fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
        self.front_to_back(candidates).first().copied()
    }
    fn front_to_back(&self, ids: &[WindowId]) -> Vec<WindowId> {
        use core_graphics::window::{
            create_window_list, kCGNullWindowID, kCGWindowListOptionOnScreenOnly,
        };
        let numbers: HashMap<_, _> = ids
            .iter()
            .filter_map(|&id| Some((self.window_number(id)?, id)))
            .collect();
        if numbers.is_empty() {
            return Vec::new();
        }
        let order = create_window_list(kCGWindowListOptionOnScreenOnly, kCGNullWindowID);
        order
            .iter()
            .flatten()
            .filter_map(|number| numbers.get(&*number).copied())
            .collect()
    }
    fn drag_frame(&self, id: WindowId) -> Option<Rect> {
        self.window_number(id)
            .and_then(server_frame)
            .or_else(|| self.live_frame(id).ok())
    }
    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        let known = self.known.get(&id).ok_or("Window closed.")?;
        let visible = autoreleasepool(|_| {
            objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(known.pid)
                .is_some_and(|app| !app.isHidden() && !app.isTerminated())
        });
        if !visible {
            return Err("Window is no longer visible.".into());
        }
        eligible(&known.element, true)
            .ok()
            .flatten()
            .ok_or("Could not confirm the window's current frame.".into())
    }
    fn close(&self, id: WindowId) -> Result<(), String> {
        let known = self.known.get(&id).ok_or("Window closed.")?;
        let button = match attribute(&known.element, "AXCloseButton") {
            Ok(button) => button.ok_or("Window has no close button.")?,
            Err(INVALID_ELEMENT) => return Ok(()),
            Err(CANNOT_COMPLETE) => return Err("The app did not answer.".into()),
            Err(_) => return Err("Window has no close button.".into()),
        };
        set_timeout(&button)?;
        let target = button.clone();
        let result = ax_write(&button, move || {
            perform_action(&target, &CFString::new("AXPress"))
        });
        press_result(result)
    }
    fn apply(&mut self, moves: &[Move]) {
        let _layout_change = (!moves.is_empty()).then(|| begin_layout_change(&self.app));
        let _ = self.place(moves);
    }

    fn layout_change(&self) -> Option<LayoutChange> {
        Some(begin_layout_change(&self.app))
    }

    fn place(&mut self, moves: &[Move]) -> Result<(), String> {
        let _paused = self.glide.stop(
            moves
                .iter()
                .map(|m| m.id)
                .filter(|id| self.known.contains_key(id)),
        );
        let mut groups: Vec<(i32, Vec<Placement>)> = Vec::new();
        for m in moves {
            let Some(known) = self.known.get(&m.id) else {
                continue;
            };
            let placement = (
                m.id,
                SendElement(known.element.clone()),
                known.settable,
                m.frame,
            );
            match groups.iter_mut().find(|(pid, _)| *pid == known.pid) {
                Some((_, placements)) => placements.push(placement),
                None => groups.push((known.pid, vec![placement])),
            }
        }
        let place_group = |(pid, placements): (i32, Vec<Placement>)| {
            let enhanced = enhanced_interface(pid);
            if let Some(app) = &enhanced {
                set_enhanced(app, false);
            }
            let mut declined = Vec::new();
            let mut error = None;
            let mut fatal = None;
            for (id, SendElement(element), confirmed, frame) in placements {
                match place_frame(&element, frame, confirmed) {
                    Ok(None) => {}
                    Ok(Some(reason)) => {
                        error = Some(reason);
                        declined.push(id);
                    }
                    Err(reason) => {
                        fatal = Some(reason);
                        break;
                    }
                }
            }
            if let Some(app) = &enhanced {
                set_enhanced(app, true);
            }
            (declined, error, fatal)
        };
        type GroupOutcome = (Vec<WindowId>, Option<String>, Option<String>);
        let own_pid = std::process::id();
        let results = if groups.len() > 1 {
            std::thread::scope(|scope| {
                let mut slots: Vec<Option<GroupOutcome>> =
                    (0..groups.len()).map(|_| None).collect();
                let mut handles = Vec::new();
                let mut own = Vec::new();
                for (index, group) in groups.into_iter().enumerate() {
                    if group.0.unsigned_abs() == own_pid {
                        own.push((index, group));
                    } else {
                        handles.push((index, scope.spawn(move || place_group(group))));
                    }
                }
                for (index, group) in own {
                    slots[index] = Some(place_group(group));
                }
                for (index, handle) in handles {
                    slots[index] = Some(handle.join().unwrap_or_else(|_| {
                        (
                            Vec::new(),
                            Some("An application declined window placement.".into()),
                            None,
                        )
                    }));
                }
                slots.into_iter().flatten().collect::<Vec<_>>()
            })
        } else {
            groups.into_iter().map(place_group).collect()
        };
        let mut error = None;
        let mut fatal = None;
        for (declined, group_error, group_fatal) in results {
            for id in declined {
                if let Some(known) = self.known.get_mut(&id) {
                    known.settable = false;
                }
            }
            if fatal.is_none() {
                fatal = group_fatal;
            }
            if let Some(reason) = group_error {
                error = Some(reason);
            }
        }
        if let Some(reason) = fatal {
            return Err(reason);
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
            let Some(known) = self.known.get(&m.id) else {
                continue;
            };
            let Ok(Some(live)) = eligible(&known.element, false) else {
                instant.push(*m);
                continue;
            };
            let window = Flying {
                pid: known.pid,
                element: known.element.clone(),
                last: live,
            };
            if !self
                .glide
                .begin(m.id, window, (live, m.frame), animation, now)
            {
                instant.push(*m);
            }
        }
        if !instant.is_empty() {
            self.apply(&instant);
        }
        self.glide.run(layout_change);
    }
}

fn enhanced_interface(pid: i32) -> Option<CFType> {
    let app = application_element(pid)?;
    set_messaging_timeout(&app, APP_TIMEOUT);
    flag(&app, "AXEnhancedUserInterface")
        .unwrap_or(false)
        .then_some(app)
}

fn set_enhanced(app: &CFType, on: bool) {
    let target = app.clone();
    ax_write(app, move || {
        set_attribute(
            &target,
            &CFString::new("AXEnhancedUserInterface"),
            &CFBoolean::from(on).as_CFType(),
        )
    });
}

/// Runs `place` with the app's enhanced Accessibility interface off, since
/// an app with it on animates each move and can stop short, then turns it
/// back on whatever `place` returns.
pub(crate) fn with_enhanced_off<T>(pid: i32, place: impl FnOnce() -> T) -> T {
    let enhanced = enhanced_interface(pid);
    if let Some(app) = &enhanced {
        set_enhanced(app, false);
    }
    let placed = place();
    if let Some(app) = &enhanced {
        set_enhanced(app, true);
    }
    placed
}

fn place_window(pid: i32, element: &CFType, frame: Rect) -> Result<Option<String>, String> {
    let enhanced = enhanced_interface(pid);
    if let Some(app) = &enhanced {
        set_enhanced(app, false);
    }
    let placed = place_frame(element, frame, false);
    if let Some(app) = &enhanced {
        set_enhanced(app, true);
    }
    placed
}

fn same_size(now: CGSize, size: &CGSize) -> bool {
    (now.width - size.width).abs() < 1.0 && (now.height - size.height).abs() < 1.0
}

fn place_frame(element: &CFType, frame: Rect, confirmed: bool) -> Result<Option<String>, String> {
    let position = CGPoint::new(f64::from(frame.x), f64::from(frame.y));
    let size = CGSize::new(f64::from(frame.width), f64::from(frame.height));
    let resizable = confirmed || settable(element, "AXSize");
    let resize = |size: &CGSize| {
        if resizable {
            set_geometry(element, "AXSize", SIZE, size)
        } else {
            0
        }
    };
    let current = || geometry::<CGSize>(element, "AXSize", SIZE).ok().flatten();
    let mut resized = 0;
    let mut reposition = 0;
    let now = resizable.then(current).flatten();
    let sized = now.is_some_and(|now| same_size(now, &size));
    let grows = now.is_some_and(|now| now.width < size.width || now.height < size.height);
    if sized || grows {
        reposition = set_geometry(element, "AXPosition", POSITION, &position);
    }
    if !sized || !current().is_some_and(|now| same_size(now, &size)) {
        resize(&size);
        reposition = set_geometry(element, "AXPosition", POSITION, &position);
        resized = resize(&size);
        if resizable
            && let Some(now) = current()
            && now.height > size.height + 2.0
        {
            resize(&CGSize::new(now.width, (size.height / 2.0).round()));
            resized = resize(&size);
            reposition = set_geometry(element, "AXPosition", POSITION, &position);
        }
    }
    placement_result([resized, reposition])
}

fn press_result(code: i32) -> Result<(), String> {
    match code {
        0 | INVALID_ELEMENT | CANNOT_COMPLETE => Ok(()),
        _ => Err("Window refused to close.".into()),
    }
}

fn placement_result(codes: [i32; 2]) -> Result<Option<String>, String> {
    let mut error = None;
    for code in codes {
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

fn server_windows() -> Option<HashMap<i32, Vec<ServerWindow>>> {
    use core_foundation::number::CFNumber;
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowBounds, kCGWindowIsOnscreen, kCGWindowLayer,
        kCGWindowListOptionAll, kCGWindowNumber, kCGWindowOwnerPID,
    };
    let list = crate::macos_windows::WindowList::copy(kCGWindowListOptionAll, kCGNullWindowID)?;
    let (owner, number, layer, onscreen, bounds) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowNumber),
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowIsOnscreen),
            CFString::wrap_under_get_rule(kCGWindowBounds),
        )
    };
    let mut windows: HashMap<i32, Vec<ServerWindow>> = HashMap::new();
    for info in list.entries() {
        let int = |key: &CFString| {
            info.find(key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
        };
        let (Some(pid), Some(id)) = (
            int(&owner).and_then(|pid| i32::try_from(pid).ok()),
            int(&number).and_then(|id| u32::try_from(id).ok()),
        ) else {
            continue;
        };
        let shown = info
            .find(&onscreen)
            .and_then(|value| value.downcast::<CFBoolean>())
            .is_some_and(bool::from);
        windows.entry(pid).or_default().push((
            id,
            int(&layer).unwrap_or_default(),
            shown,
            cg_window_frame(&info, &bounds),
        ));
    }
    for listed in windows.values_mut() {
        listed.sort_unstable_by_key(|window| window.0);
    }
    Some(windows)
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
    use core_foundation::number::CFNumber;
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
    };

    let apps: HashMap<_, _> = running_apps("")
        .into_iter()
        .filter(|app| !app.hidden && app.pid.unsigned_abs() != std::process::id())
        .map(|app| (i64::from(app.pid), app.name.to_string()))
        .collect();
    let Some(list) = crate::macos_windows::WindowList::copy(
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
    list.entries()
        .filter_map(|info| {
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

pub(crate) fn move_pointer((x, y): (i32, i32)) -> Result<(), String> {
    use core_graphics::display::CGDisplay;
    CGDisplay::warp_mouse_cursor_position(CGPoint::new(f64::from(x), f64::from(y)))
        .map_err(|code| format!("macOS refused to move the pointer ({code})."))?;
    CGDisplay::associate_mouse_and_mouse_cursor_position(true)
        .map_err(|code| format!("macOS left the pointer stuck after moving it ({code})."))
}

/// The standard window under a point, with its frame, for a move-key drag.
pub(crate) fn window_at((x, y): (i32, i32)) -> Option<(CFType, Rect)> {
    let system = system_wide_element()?;
    let mut element: CFTypeRef = std::ptr::null();
    let code = unsafe {
        AXUIElementCopyElementAtPosition(
            system.as_CFTypeRef(),
            x as f32,
            y as f32,
            &raw mut element,
        )
    };
    if code != 0 || element.is_null() {
        return None;
    }
    let element = unsafe { CFType::wrap_under_create_rule(element) };
    let window = match string(&element, "AXRole").ok().flatten().as_deref() {
        Some("AXWindow") => element,
        _ => attribute(&element, "AXWindow").ok().flatten()?,
    };
    let frame = window_frame(&window)?;
    Some((window, frame))
}

/// A standard window's frame, or `None` once it cannot be moved.
pub(crate) fn window_frame(window: &CFType) -> Option<Rect> {
    eligible(window, false).ok().flatten()
}

/// Moves or resizes a window the user is dragging with the move key.
pub(crate) fn drag_window(window: &CFType, frame: Rect) {
    let _ = place_frame(window, frame, true);
}

trait Resizable {
    fn ask_size(&self, size: (i32, i32));
    fn size(&self) -> Option<(i32, i32)>;
    fn put_at(&self, position: (i32, i32));
}

impl Resizable for CFType {
    fn ask_size(&self, (width, height): (i32, i32)) {
        let size = CGSize::new(f64::from(width), f64::from(height));
        set_geometry(self, "AXSize", SIZE, &size);
    }
    fn size(&self) -> Option<(i32, i32)> {
        let size = geometry::<CGSize>(self, "AXSize", SIZE).ok().flatten()?;
        Some((size.width.round() as i32, size.height.round() as i32))
    }
    fn put_at(&self, (x, y): (i32, i32)) {
        let position = CGPoint::new(f64::from(x), f64::from(y));
        set_geometry(self, "AXPosition", POSITION, &position);
    }
}

fn resize_held(window: &impl Resizable, frame: Rect, corner: Corner) {
    let asked = (frame.width, frame.height);
    let place = || {
        window.ask_size(asked);
        let mut took = window.size();
        if let Some((width, height)) = took
            && height > asked.1 + 2
        {
            window.ask_size((width, asked.1 / 2));
            window.ask_size(asked);
            took = window.size();
        }
        let held = corner.hold(frame, took.unwrap_or(asked));
        window.put_at((held.x, held.y));
        took
    };
    if place().is_some_and(|(width, height)| width < asked.0 || height < asked.1) {
        place();
    }
}

pub(crate) fn resize_window(window: &CFType, frame: Rect, corner: Corner) {
    let resize = || resize_held(window, frame, corner);
    match element_pid(window) {
        Ok(pid) => with_enhanced_off(pid, resize),
        Err(_) => resize(),
    }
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
    use std::{
        cell::{Cell, RefCell},
        ptr,
    };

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

    fn listed(layer: i64, owner: i64, number: i64) -> Listed {
        Listed {
            layer: Some(layer),
            owner: Some(owner),
            number: Some(number),
            transparent: false,
        }
    }

    fn eligible_from_batch(
        values: &[CFTypeRef],
        overlay: bool,
        is_settable: impl FnMut(&str) -> bool,
    ) -> Result<Option<Rect>, i32> {
        Ok(
            eligible_window_from_batch(values, overlay, false, is_settable)?
                .map(|(frame, _)| frame),
        )
    }

    #[test]
    fn click_through_panels_and_the_pointer_do_not_hide_the_window_below() {
        const NIMBLE: i64 = 10;
        const HIGHLIGHT: i64 = 100;
        const PREVIEW: i64 = 101;
        let blocked = |windows: Vec<Listed>| {
            let front = front_window_of(windows, NIMBLE, |number| {
                [HIGHLIGHT, PREVIEW].contains(&number)
            });
            held_by(front.as_ref(), NIMBLE).surface
        };
        let pointer = || listed(2_147_483_630, 1, 5);
        let highlight = || listed(3, NIMBLE, HIGHLIGHT);
        let preview = || listed(0, NIMBLE, PREVIEW);
        let app = || listed(0, 20, 200);
        let menu = || listed(101, 20, 201);
        let settings = || listed(0, NIMBLE, 102);
        let another_apps_reused_number = || listed(3, 20, HIGHLIGHT);

        assert!(!blocked(vec![app()]));
        assert!(!blocked(vec![highlight(), app()]));
        assert!(!blocked(vec![pointer(), app()]));
        assert!(!blocked(vec![pointer(), highlight(), preview(), app()]));
        assert!(!blocked(vec![pointer(), highlight()]));

        assert!(blocked(vec![pointer(), highlight(), menu(), app()]));
        assert!(blocked(vec![highlight(), settings(), app()]));
        assert!(blocked(vec![another_apps_reused_number(), app()]));
    }

    #[test]
    fn a_window_nimble_does_not_manage_keeps_focus_from_the_tile_behind_it() {
        const NIMBLE: i64 = 10;
        let known = [(20, Some(200)), (30, None)];
        let covers = |windows: Vec<Listed>, clicks_reach_tile: bool| {
            let front = front_window_of(windows, NIMBLE, |_| false);
            covers_tile(
                front.as_ref(),
                |window| may_be_managed(window, known),
                || clicks_reach_tile,
            )
        };
        let covered = |windows| covers(windows, false);
        let tile = || listed(0, 20, 200);
        let about_window = || listed(0, 20, 201);
        let calculator = || listed(0, 40, 400);
        let not_numbered_yet = || listed(0, 30, 300);
        let invisible = || Listed {
            transparent: true,
            ..listed(0, 40, 401)
        };

        assert!(covered(vec![about_window(), tile()]));
        assert!(covered(vec![calculator(), tile()]));
        assert!(!covered(vec![tile(), calculator()]));
        assert!(
            !covers(vec![calculator(), tile()], true),
            "a dimming window that takes no clicks"
        );
        assert!(!covered(vec![invisible(), tile()]));
        assert!(!covered(vec![not_numbered_yet()]));
        assert!(!covered(vec![]));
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
    fn an_unnumbered_window_with_another_identifier_never_hides_the_original() {
        let key = key("FinderWindow");
        let finder = |target: Option<u32>| {
            target
                .map(|n| Ok(((), Some(n), Some("FinderWindow".into()))))
                .into_iter()
                .chain([Ok((
                    (),
                    sibling_number(Err(IdentityError::Window {
                        number: Some(42),
                        reason: "macOS could not verify its window number.",
                    }))?,
                    None,
                ))])
                .collect::<Result<Vec<_>, IdentityError>>()
        };
        assert_eq!(
            match_number(
                &key,
                finder(Some(42)).unwrap().into_iter().map(Ok),
                |_| unreachable!()
            )
            .unwrap(),
            Some(())
        );
        assert_eq!(
            match_number(&key, finder(None).unwrap().into_iter().map(Ok), |_| Some(
                false
            ))
            .unwrap(),
            None
        );
        assert!(matches!(
            sibling_number(Err(IdentityError::Read(ACCESSIBILITY.into()))),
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
        // With a float rule that could match it, a dialog is read and needs
        // only a position Nimble can set.
        assert_eq!(
            eligible_window_from_batch(&dialog, false, true, |attr| attr == "AXPosition"),
            Ok(Some((
                Rect {
                    x: 10,
                    y: 21,
                    width: 800,
                    height: 601,
                },
                WindowKind::Dialog
            )))
        );
        for (identifier, kind, kind_by_rule) in [
            ("open-panel", None, WindowKind::Dialog),
            ("save-panel", None, WindowKind::Dialog),
            ("_NS:34", Some(WindowKind::Normal), WindowKind::Normal),
        ] {
            let identifier = CFString::new(identifier).as_CFType();
            let mut window = standard.to_vec();
            window.push(identifier.as_CFTypeRef());
            let read = |by_rule| {
                eligible_window_from_batch(&window, false, by_rule, |_| true)
                    .map(|found| found.map(|(_, kind)| kind))
            };
            assert_eq!(read(false), Ok(kind));
            assert_eq!(read(true), Ok(Some(kind_by_rule)));
        }
        let mut unread = standard.to_vec();
        unread.push(api_disabled.as_CFTypeRef());
        assert!(matches!(
            eligible_window_from_batch(&unread, false, false, |_| true),
            Ok(Some((_, WindowKind::Normal)))
        ));
        assert_eq!(
            eligible_window_from_batch(&standard, false, true, |_| true)
                .map(|found| found.map(|(_, kind)| kind)),
            Ok(Some(WindowKind::Normal))
        );
        assert_eq!(
            eligible_window_from_batch(&standard, false, true, |attr| attr != "AXSize")
                .map(|found| found.map(|(_, kind)| kind)),
            Ok(Some(WindowKind::FixedSize)),
            "a rule can bring in a window that can only be moved"
        );
        assert_eq!(
            eligible_window_from_batch(&standard, false, true, |attr| attr != "AXPosition"),
            Ok(None)
        );
        assert_eq!(
            subrole_kind(Some("AXSystemDialog"), false, true),
            Some(true)
        );
        assert_eq!(subrole_kind(Some("AXFloatingWindow"), false, true), None);

        let minimized = [
            role_window.as_CFTypeRef(),
            subrole_std.as_CFTypeRef(),
            t.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(eligible_from_batch(&minimized, false, |_| true), Ok(None));
        assert!(minimised_from_batch(&minimized, |_| true).is_some());
        assert_eq!(minimised_from_batch(&minimized, |_| false), None);
        assert_eq!(minimised_from_batch(&standard, |_| true), None);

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

    #[test]
    fn an_app_is_read_again_only_when_its_server_windows_change_or_the_read_ages() {
        let frame = Rect {
            x: 0,
            y: 25,
            width: 800,
            height: 600,
        };
        let now = Instant::now();
        let windows = vec![(7, 0, true, Some(frame)), (9, 0, false, None)];
        let scan = Scan {
            windows: windows.clone(),
            at: now,
        };
        assert!(unchanged(Some(&scan), &windows, now));
        assert!(!unchanged(None, &windows, now));
        assert!(!unchanged(Some(&scan), &windows, now + RESCAN));
        let moved = vec![
            (7, 0, true, Some(Rect { x: 10, ..frame })),
            (9, 0, false, None),
        ];
        assert!(!unchanged(Some(&scan), &moved, now));
        let minimised = vec![(7, 0, false, Some(frame)), (9, 0, false, None)];
        assert!(!unchanged(Some(&scan), &minimised, now));
        assert!(!unchanged(Some(&scan), &windows[..1], now));
    }

    #[test]
    fn a_session_flag_is_a_boolean_or_a_number_and_unknown_when_missing() {
        use core_foundation::number::CFNumber;
        let session = Session::from_CFType_pairs(&[
            (
                CFString::new("CGSSessionScreenIsLocked"),
                CFBoolean::true_value().as_CFType(),
            ),
            (
                CFString::new("kCGSSessionOnConsoleKey"),
                CFNumber::from(0i64).as_CFType(),
            ),
        ]);
        assert_eq!(
            session_flag(&session, "CGSSessionScreenIsLocked"),
            Some(true)
        );
        assert_eq!(
            session_flag(&session, "kCGSSessionOnConsoleKey"),
            Some(false)
        );
        assert_eq!(session_flag(&session, "kCGSSessionLoginDoneKey"), None);
        assert!(switched_out(Some(&session)));
        assert!(!switched_out(None));
    }

    #[test]
    fn a_running_app_is_put_away_only_when_it_is_hidden_or_minimised() {
        assert!(put_away(true, || panic!(
            "a hidden app needs no look at its windows"
        )));
        assert!(put_away(false, || true));
        assert!(!put_away(false, || false));
        assert!(!app_put_away("com.kerwincarpede.nimble.not-running"));
    }

    #[test]
    fn a_locked_switched_out_or_sleeping_session_counts_as_away() {
        assert!(!away(None, None, false));
        assert!(!away(Some(false), Some(true), false));
        assert!(away(Some(true), Some(true), false));
        assert!(away(None, Some(false), false));
        assert!(away(None, Some(true), true));
    }

    #[test]
    fn a_window_keeps_its_id_when_its_accessibility_element_is_replaced() {
        let window = |id, pid, element, number| Known {
            pid,
            element,
            id,
            number,
            settable: true,
        };
        let mut known = BTreeMap::from([
            (1, window(1, 10, "before", Some(62))),
            (2, window(2, 20, "other", Some(197))),
            (3, window(3, 10, "unnumbered", None)),
        ]);
        assert_eq!(adopt(&mut known, 10, "after", Some(62)), Ok(1));
        assert_eq!(known[&1].element, "after");
        assert!(!known[&1].settable);
        assert_eq!(adopt(&mut known, 10, "new", Some(63)), Err("new"));
        assert_eq!(adopt(&mut known, 10, "new", Some(197)), Err("new"));
        assert_eq!(adopt(&mut known, 10, "new", None), Err("new"));
        assert_eq!(known.len(), 3);
    }

    #[test]
    fn a_window_first_seen_without_a_number_learns_it_on_the_next_read() {
        let window = |id, pid, element, number| Known {
            pid,
            element,
            id,
            number,
            settable: true,
        };
        let mut known = BTreeMap::from([
            (1, window(1, 10, "busy", None)),
            (2, window(2, 10, "numbered", Some(62))),
        ]);
        assert_eq!(known_element(&mut known, 10, &"busy", |_| None), Some(1));
        assert_eq!(known[&1].number, None);
        assert_eq!(
            known_element(&mut known, 10, &"busy", |_| Some(70)),
            Some(1)
        );
        assert_eq!(known[&1].number, Some(70));
        assert_eq!(
            known_element(&mut known, 10, &"numbered", |_| Some(99)),
            Some(2)
        );
        assert_eq!(known[&2].number, Some(62));
        assert_eq!(known_element(&mut known, 20, &"busy", |_| Some(5)), None);
    }

    #[test]
    fn a_number_another_window_holds_is_not_taken() {
        let window = |id, pid, element, number| Known {
            pid,
            element,
            id,
            number,
            settable: true,
        };
        let mut known = BTreeMap::from([
            (1, window(1, 10, "busy", None)),
            (2, window(2, 10, "numbered", Some(62))),
        ]);
        assert_eq!(
            known_element(&mut known, 10, &"busy", |_| Some(62)),
            Some(1)
        );
        assert_eq!(known[&1].number, None);
    }

    struct Tabbed {
        known: BTreeMap<WindowId, Known<&'static str>>,
        last: Vec<(WindowId, Rect)>,
        server: Vec<ServerWindow>,
        next: WindowId,
        changes: Vec<TabChange>,
        unnamed: bool,
    }

    impl Tabbed {
        const TILE: Rect = Rect {
            x: 400,
            y: 0,
            width: 400,
            height: 800,
        };

        fn number(element: &str) -> Option<u32> {
            match element {
                "first tab" => Some(61),
                "second tab" => Some(62),
                "other window" => Some(63),
                _ => None,
            }
        }

        fn new() -> Self {
            let mut app = Self {
                known: BTreeMap::new(),
                last: Vec::new(),
                server: Vec::new(),
                next: 0,
                changes: Vec::new(),
                unnamed: false,
            };
            assert_eq!(app.show(&["first tab"], &[], |_| false), [1]);
            app
        }

        fn show(
            &mut self,
            shown: &[&'static str],
            behind: &[&'static str],
            on_another_space: impl Fn(u32) -> bool,
        ) -> Vec<WindowId> {
            let frames: Vec<_> = shown.iter().map(|&window| (window, Self::TILE)).collect();
            self.read(&frames, shown, behind, on_another_space)
        }

        fn read(
            &mut self,
            windows: &[(&'static str, Rect)],
            listed: &[&'static str],
            behind: &[&'static str],
            on_another_space: impl Fn(u32) -> bool,
        ) -> Vec<WindowId> {
            let entry =
                |element: &str, shown| (Self::number(element).unwrap(), 0, shown, Some(Self::TILE));
            let server: Vec<ServerWindow> = windows
                .iter()
                .map(|(window, _)| entry(window, true))
                .chain(behind.iter().map(|window| entry(window, false)))
                .collect();
            let unnamed = self.unnamed;
            let changes = follow_tabs(
                &mut self.known,
                &TabRead {
                    pid: 7,
                    last: &self.last,
                    listed,
                    windows,
                    server_before: &self.server,
                    server: &server,
                },
                |element| Self::number(element),
                on_another_space,
                |frame| frame.x >= 5000,
                |_, number| (!unnamed).then(|| Identity { number, ..key("") }),
            );
            for change in changes {
                note_tab_change(&mut self.changes, change);
            }
            self.server = server;
            self.last = windows
                .iter()
                .map(|&(element, frame)| {
                    let id = known_element(&mut self.known, 7, &element, |element| {
                        Self::number(element)
                    })
                    .unwrap_or_else(|| {
                        self.next += 1;
                        self.known.insert(
                            self.next,
                            Known {
                                pid: 7,
                                element,
                                id: self.next,
                                number: Self::number(element),
                                settable: false,
                            },
                        );
                        self.next
                    });
                    (id, frame)
                })
                .collect();
            self.last.iter().map(|(id, _)| *id).collect()
        }
    }

    #[test]
    fn a_window_keeps_its_id_whichever_tab_is_selected() {
        let mut app = Tabbed::new();
        let here = |_| false;
        assert_eq!(app.show(&["second tab"], &["first tab"], here), [1]);
        assert_eq!(app.known[&1].number, Some(62));
        assert_eq!(app.show(&["first tab"], &["second tab"], here), [1]);
        assert_eq!(app.show(&["second tab"], &["first tab"], here), [1]);
        assert_eq!(app.show(&["first tab"], &[], here), [1], "a closed tab");
        assert_eq!(app.known.len(), 1);
    }

    #[test]
    fn a_window_merged_into_another_as_a_tab_takes_its_place_when_selected() {
        let mut app = Tabbed::new();
        let here = |_| false;
        let ids = app.show(&["first tab", "second tab"], &[], here);
        assert_eq!(ids, [1, 2]);
        assert_eq!(app.show(&["second tab"], &["first tab"], here), [2]);
        assert_eq!(app.show(&["first tab"], &["second tab"], here), [2]);
        assert_eq!(app.known.len(), 1);
    }

    const CORNER: Rect = Rect {
        x: 5000,
        ..Tabbed::TILE
    };

    impl Tabbed {
        fn hidden(window: &'static str, behind: &[&'static str]) -> Self {
            let mut app = Self::new();
            app.hide(&[window], behind);
            app.changes.clear();
            app
        }

        fn hide(&mut self, shown: &[&'static str], behind: &[&'static str]) -> Vec<WindowId> {
            let windows: Vec<_> = shown.iter().map(|&window| (window, CORNER)).collect();
            self.read(&windows, shown, behind, |_| false)
        }

        fn numbers(&self) -> Vec<(u32, u32)> {
            self.changes
                .iter()
                .map(|(before, now)| (before.number, now.number))
                .collect()
        }
    }

    #[test]
    fn a_hidden_window_keeps_its_id_and_reports_its_new_number_when_its_tab_changes() {
        let mut app = Tabbed::hidden("first tab", &["second tab"]);
        assert_eq!(app.hide(&["second tab"], &[]), [1], "the first tab closed");
        assert_eq!(app.numbers(), [(61, 62)]);

        let mut app = Tabbed::hidden("first tab", &[]);
        assert_eq!(app.hide(&["second tab"], &["first tab"]), [1], "a new tab");
        assert_eq!(app.numbers(), [(61, 62)]);
        assert_eq!(app.hide(&["other window"], &["second tab"]), [1]);
        assert_eq!(app.numbers(), [(61, 63), (62, 63)]);
        assert_eq!(app.hide(&["first tab"], &["other window"]), [1]);
        assert_eq!(app.numbers(), [(62, 61), (63, 61)]);
    }

    #[test]
    fn a_hidden_window_nimble_cannot_be_sure_of_keeps_its_old_number() {
        let mut app = Tabbed::hidden("first tab", &[]);
        assert_eq!(
            app.hide(&["second tab"], &[]),
            [2],
            "closed as another opened"
        );
        assert!(app.changes.is_empty());

        let mut app = Tabbed::hidden("first tab", &[]);
        let ids = app.hide(&["second tab", "other window"], &["first tab"]);
        assert_eq!(ids, [2, 3], "two windows appeared");

        let mut app = Tabbed::hidden("first tab", &[]);
        assert_eq!(app.hide(&["first tab", "second tab"], &[]), [1, 2]);
        let ids = app.hide(&["other window"], &["first tab", "second tab"]);
        assert_eq!(ids, [3], "two windows left the same corner");

        let mut app = Tabbed::hidden("first tab", &[]);
        app.unnamed = true;
        assert_eq!(app.hide(&["second tab"], &["first tab"]), [2]);

        let mut app = Tabbed::new();
        let ids = app.hide(&["second tab"], &["first tab"]);
        assert_eq!(ids, [2], "the old window was in view");
    }

    #[test]
    fn after_a_crash_only_the_one_window_left_in_the_corner_replaces_a_missing_one() {
        let elsewhere = Some(Tabbed::TILE);
        let corner = Some(CORNER);
        let find = |others: &[u32], listed: &[(u32, Option<Rect>)]| {
            tab_in_place(&key(""), CORNER, others, listed)
        };
        assert_eq!(find(&[], &[(62, corner), (63, elsewhere)]), Some(62));
        assert_eq!(find(&[63], &[(62, corner), (63, corner)]), Some(62));
        assert_eq!(find(&[], &[(62, corner), (63, corner)]), None);
        assert_eq!(find(&[63], &[(62, corner)]), None, "two are missing");
        assert_eq!(find(&[], &[(42, corner), (62, corner)]), None);
        assert_eq!(find(&[], &[(62, elsewhere), (63, None)]), None);
    }

    #[test]
    fn a_different_window_never_takes_another_window_s_id() {
        let here = |_| false;
        let ids = Tabbed::new().show(&["other window"], &["first tab"], |number| number == 61);
        assert_eq!(ids, [2], "the other window is on another Space");

        let ids = Tabbed::new().show(&["other window"], &[], here);
        assert_eq!(ids, [2], "one window closed as another opened");

        let ids = Tabbed::new().show(&["first tab", "other window"], &[], here);
        assert_eq!(ids, [1, 2], "a second window opened on top");

        let elsewhere = Rect {
            x: 0,
            ..Tabbed::TILE
        };
        let ids = Tabbed::new().read(
            &[("other window", elsewhere)],
            &["other window"],
            &["first tab"],
            here,
        );
        assert_eq!(ids, [2], "a window opened somewhere else");

        let ids = Tabbed::new().read(
            &[("other window", Tabbed::TILE)],
            &["other window", "first tab"],
            &["first tab"],
            here,
        );
        assert_eq!(ids, [2], "the first window was minimised");
    }

    #[test]
    fn an_app_that_names_itself_as_its_window_has_not_listed_its_windows() {
        assert!(withheld(&"app", ["app"].into_iter()));
        assert!(!withheld(&"app", ["window", "other"].into_iter()));
        assert!(!withheld(&"app", std::iter::empty()));
    }

    #[test]
    fn a_window_the_server_still_shows_is_not_forgotten_when_its_element_goes_bad() {
        let listed = [(7, 0, true, None), (8, 0, false, None)];
        assert!(still_listed(Some(7), Some(&listed), false));
        assert!(!still_listed(Some(8), Some(&listed), false));
        assert!(still_listed(Some(8), Some(&listed), true));
        assert!(!still_listed(Some(9), Some(&listed), true));
        assert!(still_listed(Some(9), None, false));
        assert!(!still_listed(None, None, true));
    }

    #[test]
    fn only_a_window_the_server_still_shows_can_be_a_missed_read() {
        let listed = [(7, 0, true, None), (8, 0, false, None), (9, 3, true, None)];
        assert!(on_screen(7, &listed));
        assert!(!on_screen(8, &listed));
        assert!(!on_screen(9, &listed));
        assert!(!on_screen(10, &listed));
    }

    #[test]
    fn a_busy_app_s_helper_window_does_not_hide_its_focused_window() {
        let windows = [
            (Some(20), Some(5)),
            (Some(10), Some(99)),
            (Some(10), Some(7)),
            (Some(10), Some(8)),
        ];
        let known = |number| match number {
            5 => Some(1),
            7 => Some(2),
            8 => Some(3),
            _ => None,
        };
        assert_eq!(frontmost_known(10, &windows, known), Some(2));
        assert_eq!(frontmost_known(30, &windows, known), None);
    }

    #[test]
    fn placement_reports_refusals_and_stops_on_lost_permission() {
        assert_eq!(placement_result([0, INVALID_ELEMENT]), Ok(None));
        assert_eq!(
            placement_result([CANNOT_COMPLETE, 0]),
            Ok(Some(String::from(
                "An application declined window placement (AX -25204)."
            )))
        );
        assert_eq!(
            placement_result([CANNOT_COMPLETE, API_DISABLED]),
            Err(ACCESSIBILITY.to_owned())
        );
        let size = CGSize::new(800.0, 600.0);
        assert!(same_size(CGSize::new(800.4, 599.6), &size));
        assert!(!same_size(CGSize::new(801.0, 600.0), &size));
    }

    struct AppWindow {
        frame: Cell<Rect>,
        smallest: (i32, i32),
        largest: (i32, i32),
        frees_below: Cell<Option<i32>>,
        readable: bool,
        placed: RefCell<Vec<Rect>>,
    }

    const OPENED: Rect = Rect {
        x: 300,
        y: 200,
        width: 800,
        height: 600,
    };

    impl AppWindow {
        fn new() -> Self {
            Self {
                frame: Cell::new(OPENED),
                smallest: (500, 400),
                largest: (900, 700),
                frees_below: Cell::new(None),
                readable: true,
                placed: RefCell::default(),
            }
        }
        fn resized(&self, corner: Corner, by: (i32, i32)) -> Rect {
            resize_held(
                self,
                corner.resize(OPENED, by, (0, 0), (i32::MAX, i32::MAX)),
                corner,
            );
            self.frame.get()
        }
    }

    impl Resizable for AppWindow {
        fn ask_size(&self, (width, height): (i32, i32)) {
            if self.frees_below.get().is_some_and(|least| height >= least) {
                return;
            }
            self.frees_below.set(None);
            self.frame.set(Rect {
                width: width.clamp(self.smallest.0, self.largest.0),
                height: height.clamp(self.smallest.1, self.largest.1),
                ..self.frame.get()
            });
        }
        fn size(&self) -> Option<(i32, i32)> {
            let frame = self.frame.get();
            self.readable.then_some((frame.width, frame.height))
        }
        fn put_at(&self, (x, y): (i32, i32)) {
            self.frame.set(Rect {
                x,
                y,
                ..self.frame.get()
            });
            self.placed.borrow_mut().push(self.frame.get());
        }
    }

    #[test]
    fn a_resize_past_what_the_app_allows_never_moves_the_far_edges() {
        let window = AppWindow::new();
        let corner = Corner {
            left: true,
            top: true,
        };
        for by in [
            (100, 100),
            (400, 300),
            (700, 500),
            (-300, -300),
            (400, -300),
            (0, 0),
        ] {
            window.resized(corner, by);
        }
        for placed in window.placed.take() {
            assert_eq!(
                (placed.x + placed.width, placed.y + placed.height),
                (OPENED.x + OPENED.width, OPENED.y + OPENED.height)
            );
        }
        assert_eq!(window.frame.get(), OPENED);
        let trailing = Corner {
            left: false,
            top: false,
        };
        assert_eq!(
            window.resized(trailing, (-700, -500)),
            Rect {
                width: 500,
                height: 400,
                ..OPENED
            }
        );
    }

    #[test]
    fn a_window_too_tall_for_its_display_is_freed_by_a_resize() {
        let window = AppWindow::new();
        window.frees_below.set(Some(450));
        let corner = Corner {
            left: false,
            top: true,
        };
        assert_eq!(
            window.resized(corner, (0, 100)),
            Rect {
                y: 300,
                height: 500,
                ..OPENED
            }
        );
    }

    #[test]
    fn a_resize_goes_where_it_asked_when_the_app_does_not_say_its_size() {
        let window = AppWindow {
            readable: false,
            ..AppWindow::new()
        };
        let corner = Corner {
            left: true,
            top: true,
        };
        assert_eq!(
            window.resized(corner, (100, 100)),
            Rect {
                x: 400,
                y: 300,
                width: 700,
                height: 500,
            }
        );
    }

    #[test]
    fn polling_backs_off_from_a_millisecond_and_stops_at_its_deadline() {
        let longest = Duration::from_millis(20);
        let mut pause = Duration::from_millis(1);
        let mut pauses = Vec::new();
        for _ in 0..7 {
            pauses.push(pause.as_millis());
            pause = backoff(pause, longest);
        }
        assert_eq!(pauses, [1, 2, 4, 8, 16, 20, 20]);
        let mut checks = 0;
        assert!(poll_until(Duration::from_secs(1), longest, || {
            checks += 1;
            checks == 3
        }));
        assert_eq!(checks, 3);
        let started = Instant::now();
        assert!(!poll_until(Duration::from_millis(30), longest, || false));
        assert!(started.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn windows_needing_raise_skips_unobstructed_windows_and_raises_only_covered_ones() {
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let numbers = HashMap::from([(1, 101), (2, 102), (3, 103)]);

        let tiled = [
            (103, rect(1000, 0, 500, 800)),
            (102, rect(500, 0, 500, 800)),
            (101, rect(0, 0, 500, 800)),
        ];
        assert!(windows_needing_raise(&[1, 2], Some(3), &numbers, &tiled).is_empty());

        let stacked_ordered = [
            (103, rect(0, 0, 500, 800)),
            (102, rect(0, 0, 500, 800)),
            (101, rect(0, 0, 500, 800)),
        ];
        assert!(windows_needing_raise(&[1, 2], Some(3), &numbers, &stacked_ordered).is_empty());

        let stacked_reversed = [
            (101, rect(0, 0, 500, 800)),
            (102, rect(0, 0, 500, 800)),
            (103, rect(0, 0, 500, 800)),
        ];
        assert_eq!(
            windows_needing_raise(&[1, 2], Some(3), &numbers, &stacked_reversed),
            vec![2]
        );

        let covered_by_other = [
            (999, rect(0, 0, 1500, 800)),
            (103, rect(1000, 0, 500, 800)),
            (102, rect(500, 0, 500, 800)),
            (101, rect(0, 0, 500, 800)),
        ];
        assert_eq!(
            windows_needing_raise(&[1, 2], Some(3), &numbers, &covered_by_other),
            vec![1, 2]
        );

        let partial_numbers = HashMap::from([(2, 102), (3, 103)]);
        assert_eq!(
            windows_needing_raise(&[1, 2], Some(3), &partial_numbers, &tiled),
            vec![1]
        );
    }

    #[test]
    fn identity_batch_checks_identifier_and_eligibility_in_one_read() {
        let make_ax_val = |kind: u32, data: *const c_void| unsafe {
            CFType::wrap_under_create_rule(AXValueCreate(kind, data))
        };
        let point = CGPoint::new(10.0, 20.0);
        let size = CGSize::new(800.0, 600.0);
        let pos_val = make_ax_val(POSITION, (&raw const point).cast());
        let size_val = make_ax_val(SIZE, (&raw const size).cast());
        let id_val = CFString::new("MainWindow").as_CFType();
        let role_window = CFString::new("AXWindow").as_CFType();
        let subrole_std = CFString::new("AXStandardWindow").as_CFType();
        let f = CFBoolean::false_value().as_CFType();
        let batch = [
            id_val.as_CFTypeRef(),
            role_window.as_CFTypeRef(),
            subrole_std.as_CFTypeRef(),
            f.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(
            identity_eligible_from_batch(&batch, "MainWindow", |_| true),
            Ok(Some(Rect {
                x: 10,
                y: 20,
                width: 800,
                height: 600,
            }))
        );
        assert_eq!(
            identity_eligible_from_batch(&batch, "OtherWindow", |_| unreachable!()),
            Ok(None)
        );
        let subrole_dialog = CFString::new("AXDialog").as_CFType();
        let mut dialog = batch;
        dialog[2] = subrole_dialog.as_CFTypeRef();
        for movable_only in [batch, dialog] {
            assert_eq!(
                identity_eligible_from_batch(&movable_only, "MainWindow", |attr| {
                    attr == "AXPosition"
                }),
                Ok(Some(Rect {
                    x: 10,
                    y: 20,
                    width: 800,
                    height: 600,
                })),
                "a listed window that can only be moved hides with its Workspace"
            );
        }
        let missing_id = [
            ptr::null(),
            role_window.as_CFTypeRef(),
            subrole_std.as_CFTypeRef(),
            f.as_CFTypeRef(),
            f.as_CFTypeRef(),
            pos_val.as_CFTypeRef(),
            size_val.as_CFTypeRef(),
        ];
        assert_eq!(
            identity_eligible_from_batch(&missing_id, "", |_| true),
            Ok(Some(Rect {
                x: 10,
                y: 20,
                width: 800,
                height: 600,
            }))
        );
    }

    #[test]
    fn an_app_shows_no_window_only_when_it_answers_so_or_its_window_is_minimised() {
        assert!(no_window_in_front(Ok(None), || Ok(None)));
        assert!(no_window_in_front(Ok(Some(true)), || unreachable!()));
        assert!(no_window_in_front(Ok(None), || Ok(Some(true))));
        assert!(!no_window_in_front(Ok(Some(false)), || unreachable!()));
        assert!(!no_window_in_front(Ok(None), || Ok(Some(false))));
        assert!(!no_window_in_front(Err(CANNOT_COMPLETE), || unreachable!()));
        assert!(!no_window_in_front(Ok(None), || Err(CANNOT_COMPLETE)));
    }

    #[test]
    fn preflight_retries_window_number_only_when_patient_and_listed_in_window_server() {
        assert!(should_retry_preflight_window_number(true, Some(42), |_| {
            Some(true)
        }));
        assert!(!should_retry_preflight_window_number(
            false,
            Some(42),
            |_| { Some(true) }
        ));
        assert!(!should_retry_preflight_window_number(true, None, |_| {
            unreachable!()
        }));
        assert!(!should_retry_preflight_window_number(
            true,
            Some(42),
            |_| { Some(false) }
        ));
        assert!(!should_retry_preflight_window_number(
            true,
            Some(42),
            |_| { None }
        ));
    }

    #[test]
    fn a_window_nimble_does_not_list_says_whether_it_is_a_dialog_or_fixed_size() {
        let kind = |subrole, can_resize| {
            unlisted_traits(Some(subrole), false, can_resize, "Settings".into())
                .map(|traits| (traits.title, traits.dialog, traits.fixed_size))
        };
        let settings = |dialog, fixed_size| Some(("Settings".to_owned(), dialog, fixed_size));
        assert_eq!(kind("AXDialog", false), settings(true, false));
        assert_eq!(kind("AXSystemDialog", true), settings(true, false));
        assert_eq!(kind("AXStandardWindow", false), settings(false, true));
        assert_eq!(kind("AXStandardWindow", true), settings(false, false));
        assert_eq!(kind("AXFloatingWindow", false), None);
    }

    #[test]
    fn an_open_panel_or_small_video_nimble_does_not_list_is_a_dialog() {
        let traits = unlisted_traits(Some("AXStandardWindow"), true, true, "Open".into()).unwrap();
        assert!(traits.dialog);
        assert!(!traits.fixed_size);
    }

    #[test]
    fn a_small_video_is_told_from_windows_that_stay_on_top_and_windows_without_buttons() {
        assert!(is_picture_in_picture(Some(false), false));
        assert!(!is_picture_in_picture(Some(true), false));
        assert!(!is_picture_in_picture(Some(true), true));
        assert!(!is_picture_in_picture(None, false));
        assert!(!is_picture_in_picture(Some(false), true));
    }

    #[test]
    fn a_window_listed_by_the_server_gives_its_layer_without_another_read() {
        let listed = [(41, 0, true, None), (42, 3, true, None)];
        assert_eq!(window_layer(42, Some(&listed)), Some(3));
        assert_eq!(window_layer(41, Some(&listed)), Some(0));
    }

    #[test]
    fn an_app_slow_to_answer_the_close_button_has_not_refused() {
        assert_eq!(press_result(0), Ok(()));
        assert_eq!(press_result(CANNOT_COMPLETE), Ok(()));
        assert_eq!(press_result(INVALID_ELEMENT), Ok(()));
        assert!(press_result(ATTRIBUTE_UNSUPPORTED).is_err());
    }
}
