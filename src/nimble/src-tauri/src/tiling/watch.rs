use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    ptr,
    sync::Once,
    time::{Duration, Instant},
};

use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    string::{CFString, CFStringRef},
};

use super::{WindowHandle, zones::Modifiers};

type Callback = unsafe extern "C" fn(CFTypeRef, CFTypeRef, CFStringRef, *mut c_void);

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXObserverCreate(pid: i32, callback: Callback, observer: *mut CFTypeRef) -> i32;
    fn AXObserverAddNotification(
        observer: CFTypeRef,
        element: CFTypeRef,
        notification: CFStringRef,
        refcon: *mut c_void,
    ) -> i32;
    fn AXObserverGetRunLoopSource(observer: CFTypeRef) -> CFTypeRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: CFStringRef;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFStringRef);
    fn CFRunLoopRemoveSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFStringRef);
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source: u8) -> i32;
    fn CFRunLoopStop(run_loop: *mut c_void);
}

const QUIET: Duration = Duration::from_millis(120);
const SETTLE: Duration = Duration::from_millis(100);
const REFRESH: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_millis(250);
const SLICE: f64 = 0.04;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
}

const ALREADY_REGISTERED: i32 = -25209;
const MODIFIER_STATE: i32 = if cfg!(feature = "simulated-keys") {
    0
} else {
    1
};
const GEOMETRY: *mut c_void = ptr::null_mut();
const LIFECYCLE: *mut c_void = ptr::without_provenance_mut(1);
const DESTROYED: *mut c_void = ptr::without_provenance_mut(2);

pub(crate) fn button_down() -> bool {
    unsafe { CGEventSourceButtonState(0, 0) }
}

#[derive(Clone, Copy, Default)]
struct Notifications {
    geometry: bool,
    lifecycle: bool,
}

thread_local! {
    static MOVED: RefCell<Option<CFType>> = const { RefCell::new(None) };
    static HEARD: Cell<Notifications> = const { Cell::new(Notifications { geometry: false, lifecycle: false }) };
}

unsafe extern "C" fn on_notification(
    _observer: CFTypeRef,
    element: CFTypeRef,
    _notification: CFStringRef,
    tag: *mut c_void,
) {
    if tag == DESTROYED
        && (element.is_null()
            || !crate::manager::knows_window(&WindowHandle::new(unsafe {
                CFType::wrap_under_get_rule(element)
            })))
    {
        return;
    }
    let _ = HEARD.try_with(|heard| {
        let mut pending = heard.get();
        if tag == GEOMETRY {
            pending.geometry = true;
            if !element.is_null() && button_down() {
                let _ = MOVED.try_with(|moved| {
                    moved.replace(Some(unsafe { CFType::wrap_under_get_rule(element) }));
                });
            }
        } else {
            pending.lifecycle = true;
            unsafe { CFRunLoopStop(CFRunLoopGetCurrent()) };
        }
        heard.set(pending);
    });
}

#[derive(Default)]
struct Settling {
    last_geometry: Option<Instant>,
    second_wake: Option<Instant>,
    lifecycle: bool,
    dropped: bool,
}

impl Settling {
    fn hear(&mut self, notifications: Notifications, now: Instant) {
        self.lifecycle |= notifications.lifecycle;
        if notifications.geometry {
            self.last_geometry = Some(now);
            self.second_wake = None;
        }
    }

    fn drop_recorded(&mut self, now: Instant) {
        self.last_geometry = Some(now);
        self.second_wake = None;
        self.dropped = true;
    }

    fn ready(&mut self, now: Instant, down: bool) -> bool {
        if down {
            return false;
        }
        if self
            .last_geometry
            .is_some_and(|at| now.duration_since(at) >= QUIET)
        {
            self.last_geometry = None;
            self.second_wake = Some(now + SETTLE);
            self.dropped = false;
            self.lifecycle = false;
            return true;
        }
        if self.dropped {
            return false;
        }
        if std::mem::take(&mut self.lifecycle) {
            if self.last_geometry.is_none() {
                self.second_wake = Some(now + SETTLE);
            }
            return true;
        }
        if self.second_wake.is_some_and(|at| now >= at) {
            self.second_wake = None;
            return true;
        }
        false
    }
}

struct Watch {
    pid: i32,
    _observer: CFType,
    source: CFTypeRef,
    run_loop: CFTypeRef,
}

impl Watch {
    fn new(pid: i32) -> Option<Self> {
        let mut observer: CFTypeRef = ptr::null();
        let created = unsafe { AXObserverCreate(pid, on_notification, &raw mut observer) };
        if created != 0 || observer.is_null() {
            return None;
        }
        let observer = unsafe { CFType::wrap_under_create_rule(observer) };
        let element = unsafe { AXUIElementCreateApplication(pid) };
        if element.is_null() {
            return None;
        }
        let element = unsafe { CFType::wrap_under_create_rule(element) };
        let mut registered = false;
        for (name, tag) in [
            ("AXWindowMoved", GEOMETRY),
            ("AXWindowResized", GEOMETRY),
            ("AXWindowCreated", LIFECYCLE),
            ("AXUIElementDestroyed", DESTROYED),
            ("AXWindowMiniaturized", LIFECYCLE),
            ("AXWindowDeminiaturized", LIFECYCLE),
        ] {
            let name = CFString::new(name);
            let result = unsafe {
                AXObserverAddNotification(
                    observer.as_CFTypeRef(),
                    element.as_CFTypeRef(),
                    name.as_concrete_TypeRef(),
                    tag,
                )
            };
            registered |= result == 0 || result == ALREADY_REGISTERED;
        }
        if !registered {
            return None;
        }
        let (source, run_loop) = unsafe {
            let source = AXObserverGetRunLoopSource(observer.as_CFTypeRef());
            let run_loop = CFRunLoopGetCurrent() as CFTypeRef;
            if !source.is_null() {
                CFRunLoopAddSource(run_loop, source, kCFRunLoopDefaultMode);
            }
            (source, run_loop)
        };
        Some(Self {
            pid,
            _observer: observer,
            source,
            run_loop,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if !self.source.is_null() {
            unsafe { CFRunLoopRemoveSource(self.run_loop, self.source, kCFRunLoopDefaultMode) };
        }
    }
}

pub(crate) fn start(wanted: impl Fn() -> bool + Send + 'static) {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nimble-window-watch".into())
            .spawn(move || run(&wanted));
    });
}

fn named_modifiers(flags: u64) -> Modifiers {
    Modifiers {
        shift: flags & (1 << 17) != 0,
        control: flags & (1 << 18) != 0,
        alt: flags & (1 << 19) != 0,
        command: flags & (1 << 20) != 0,
    }
}

fn held_modifiers() -> Modifiers {
    named_modifiers(unsafe { CGEventSourceFlagsState(MODIFIER_STATE) })
}

fn run(wanted: &dyn Fn() -> bool) {
    let mut watches: Vec<Watch> = Vec::new();
    let mut refreshed: Option<Instant> = None;
    let mut settling = Settling::default();
    let mut dragging = false;
    let mut previewed_zones = false;
    let mut drag_modifiers = None;
    loop {
        if !wanted() {
            watches.clear();
            refreshed = None;
            settling = Settling::default();
            previewed_zones = false;
            drag_modifiers = None;
            if std::mem::take(&mut dragging) {
                crate::dropzone::follow(None);
            }
            HEARD.with(Cell::take);
            MOVED.with(RefCell::take);
            std::thread::sleep(IDLE);
            continue;
        }
        if refreshed.is_none_or(|at| at.elapsed() >= REFRESH) {
            refreshed = Some(Instant::now());
            if unsafe { AXIsProcessTrusted() } {
                let pids = super::macos::app_pids();
                watches.retain(|watch| pids.contains(&watch.pid));
                for pid in pids {
                    if !watches.iter().any(|watch| watch.pid == pid)
                        && let Some(watch) = Watch::new(pid)
                    {
                        watches.push(watch);
                    }
                }
            } else {
                watches.clear();
            }
        }
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode as *const c_void, SLICE, 0) };
        let down = button_down();
        let heard = HEARD.with(Cell::take);
        let moved = MOVED.with(RefCell::take);
        settling.hear(heard, Instant::now());
        dragging |= down && heard.geometry;
        if down {
            dragging |= crate::manager::track_drag(moved.map(WindowHandle::new).as_ref());
            if dragging {
                let modifiers = held_modifiers();
                drag_modifiers = Some(modifiers);
                if let Some(held) = crate::manager::zone_key_held(modifiers) {
                    previewed_zones |= held;
                    crate::dropzone::follow((held || !previewed_zones).then_some(modifiers));
                }
            }
        } else if std::mem::take(&mut dragging) {
            // Use the keys held while the button was down: sampling after the
            // release misses a modifier let go at the same moment.
            let modifiers = drag_modifiers.take().unwrap_or_else(held_modifiers);
            crate::manager::record_drop(modifiers, std::mem::take(&mut previewed_zones));
            crate::dropzone::follow(None);
            settling.drop_recorded(Instant::now());
        }
        if settling.ready(Instant::now(), down) {
            crate::manager::window_settled();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_flags_become_named_modifiers() {
        assert_eq!(named_modifiers(1 << 16), Modifiers::default());
        assert_eq!(
            named_modifiers((1 << 20) | (1 << 17) | 0x100),
            Modifiers {
                shift: true,
                command: true,
                ..Modifiers::default()
            }
        );
        assert_eq!(
            named_modifiers((1 << 18) | (1 << 19)),
            Modifiers {
                control: true,
                alt: true,
                ..Modifiers::default()
            }
        );
    }

    #[test]
    fn lifecycle_wakes_immediately_even_with_geometry_pending() {
        let now = Instant::now();
        let mut settling = Settling::default();
        settling.hear(
            Notifications {
                lifecycle: true,
                geometry: true,
            },
            now,
        );
        assert!(settling.ready(now, false));
        assert!(!settling.ready(now, false));
        assert!(settling.ready(now + QUIET, false));
        assert!(settling.ready(now + QUIET + SETTLE, false));
        assert!(!settling.ready(now + QUIET + SETTLE, false));
    }

    #[test]
    fn lifecycle_waits_for_button_release() {
        let now = Instant::now();
        let mut settling = Settling::default();
        settling.hear(
            Notifications {
                lifecycle: true,
                geometry: false,
            },
            now,
        );
        assert!(!settling.ready(now, true));
        assert!(settling.ready(now, false));
        assert!(!settling.ready(now, false));
        assert!(!settling.ready(now + SETTLE, true));
        assert!(settling.ready(now + SETTLE, false));
        assert!(!settling.ready(now + QUIET, false));
    }

    #[test]
    fn lifecycle_waits_for_the_recorded_drop_to_settle() {
        let now = Instant::now();
        let mut settling = Settling::default();
        settling.drop_recorded(now);
        settling.hear(
            Notifications {
                lifecycle: true,
                geometry: false,
            },
            now,
        );
        assert!(!settling.ready(now, false));
        assert!(settling.ready(now + QUIET, false));
        assert!(!settling.ready(now + QUIET, false));
        assert!(settling.ready(now + QUIET + SETTLE, false));
    }
}
