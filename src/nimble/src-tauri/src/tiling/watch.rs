use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    ptr,
    sync::{Mutex, Once},
    time::{Duration, Instant},
};

use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    string::CFStringRef,
};

use super::{
    WindowHandle,
    drag::{Reading, Session, Windows},
    zones::Modifiers,
};

use crate::macos_ax::*;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: CFStringRef;
    fn CFRunLoopGetCurrent() -> *mut c_void;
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
const RESIZED: *mut c_void = ptr::without_provenance_mut(3);
const HAND_LIFE: Duration = Duration::from_secs(3);

/// Whether a button is down. The move key's event tap swallows the press,
/// so a move-key drag counts too.
pub(crate) fn button_down() -> bool {
    super::pointer::dragging() || unsafe { CGEventSourceButtonState(0, 0) }
}

struct Resized {
    element: CFType,
    at: Instant,
}

unsafe impl Send for Resized {}

#[derive(Default)]
struct ByHand(Vec<Resized>);

impl ByHand {
    fn note(&mut self, element: CFType, at: Instant) {
        self.0
            .retain(|held| held.element != element && at.duration_since(held.at) < HAND_LIFE);
        self.0.push(Resized { element, at });
    }

    fn keep(&mut self, now: Instant) {
        self.0
            .retain(|held| now.duration_since(held.at) < HAND_LIFE);
        for held in &mut self.0 {
            held.at = now;
        }
    }

    fn holds(&self, element: &CFType, now: Instant) -> bool {
        self.0
            .iter()
            .any(|held| held.element == *element && now.duration_since(held.at) < HAND_LIFE)
    }
}

static BY_HAND: Mutex<ByHand> = Mutex::new(ByHand(Vec::new()));

pub(super) fn resized_by_hand<'a, T>(
    windows: impl Iterator<Item = (T, &'a CFType)>,
) -> impl Iterator<Item = T> {
    let held = BY_HAND.lock().unwrap_or_else(|held| held.into_inner());
    let now = Instant::now();
    windows
        .filter(move |(_, element)| held.holds(element, now))
        .map(|(id, _)| id)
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
        if tag == GEOMETRY || tag == RESIZED {
            pending.geometry = true;
            if !element.is_null() && button_down() {
                if tag == RESIZED
                    && let Ok(mut held) = BY_HAND.lock()
                {
                    let element = unsafe { CFType::wrap_under_get_rule(element) };
                    held.note(element, Instant::now());
                }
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

const NOTIFICATIONS: [(&str, *mut c_void); 6] = [
    ("AXWindowMoved", GEOMETRY),
    ("AXWindowResized", RESIZED),
    ("AXWindowCreated", LIFECYCLE),
    ("AXUIElementDestroyed", DESTROYED),
    ("AXWindowMiniaturized", LIFECYCLE),
    ("AXWindowDeminiaturized", LIFECYCLE),
];

const NOTIFICATION_UNSUPPORTED: i32 = -25207;
/// How many refreshes ask again for notifications an app refused.
const RETRIES: u8 = 15;

/// Registers the notifications at `missing`. Returns those an app refused,
/// such as one too busy to answer while it launches, so they can be asked for
/// again, and whether it accepted any.
fn register_missing(
    missing: &[usize],
    mut register: impl FnMut(usize) -> i32,
) -> (Vec<usize>, bool) {
    let mut refused = Vec::new();
    let mut accepted = false;
    for &index in missing {
        match register(index) {
            0 | ALREADY_REGISTERED => accepted = true,
            NOTIFICATION_UNSUPPORTED => {}
            _ => refused.push(index),
        }
    }
    (refused, accepted)
}

struct Watch {
    pid: i32,
    observer: AxObserver,
    element: CFType,
    missing: Vec<usize>,
    retries: u8,
}

impl Watch {
    fn new(pid: i32) -> Option<Self> {
        let mut observer = AxObserver::create(pid, on_notification)?;
        let element = application_element(pid)?;
        let all: Vec<usize> = (0..NOTIFICATIONS.len()).collect();
        let (missing, registered) =
            register_missing(&all, |index| register(&observer, &element, index));
        if !registered {
            return None;
        }
        observer.attach();
        Some(Self {
            pid,
            observer,
            element,
            missing,
            retries: RETRIES,
        })
    }

    fn retry(&mut self) {
        if !self.missing.is_empty() && self.retries > 0 {
            self.retries -= 1;
            let (observer, element) = (&self.observer, &self.element);
            self.missing =
                register_missing(&self.missing, |index| register(observer, element, index)).0;
        }
    }
}

fn register(observer: &AxObserver, element: &CFType, index: usize) -> i32 {
    let (name, tag) = NOTIFICATIONS[index];
    observer.register(element, name, tag)
}

pub(crate) fn start(wanted: impl Fn() -> bool + Send + 'static) {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nimble-window-watch".into())
            .spawn(move || run(&wanted));
    });
}

pub(super) fn named_modifiers(flags: u64) -> Modifiers {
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
    let mut session = Session::default();
    loop {
        if !wanted() {
            watches.clear();
            refreshed = None;
            settling = Settling::default();
            session.cancel(&Windows);
            HEARD.with(Cell::take);
            MOVED.with(RefCell::take);
            std::thread::sleep(IDLE);
            continue;
        }
        if refreshed.is_none_or(|at| at.elapsed() >= REFRESH) {
            refreshed = Some(Instant::now());
            if process_trusted() {
                let pids = super::macos::app_pids();
                watches.retain(|watch| pids.contains(&watch.pid));
                for watch in &mut watches {
                    watch.retry();
                }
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
        if down && let Ok(mut held) = BY_HAND.lock() {
            held.keep(Instant::now());
        }
        let heard = HEARD.with(Cell::take);
        let moved = MOVED.with(RefCell::take);
        settling.hear(heard, Instant::now());
        let reading = Reading {
            down,
            moved: heard.geometry,
            window: moved.map(WindowHandle::new),
            cancelled: false,
        };
        // A move-key drag writes the window's position while the button is
        // down, which looks like a title-bar drag with the move key held.
        // The move-key drag runs its own session.
        if !super::pointer::dragging() && session.step(&Windows, &reading, held_modifiers) {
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
    fn a_notification_an_app_refuses_is_asked_for_again() {
        let all = [0, 1, 2, 3, 4, 5];
        let (missing, accepted) = register_missing(&all, |index| match index {
            0 => -25204,
            4 => NOTIFICATION_UNSUPPORTED,
            5 => ALREADY_REGISTERED,
            _ => 0,
        });
        assert_eq!(missing, vec![0]);
        assert!(accepted);
        let mut asked = Vec::new();
        let (missing, _) = register_missing(&missing, |index| {
            asked.push(index);
            0
        });
        assert_eq!(asked, vec![0]);
        assert!(missing.is_empty());
        assert_eq!(register_missing(&all[..2], |_| -25204), (vec![0, 1], false));
    }

    #[test]
    fn a_window_counts_as_resized_by_hand_for_three_seconds() {
        use core_foundation::{base::TCFType, string::CFString};
        let element = |name: &str| CFString::new(name).as_CFType();
        let start = Instant::now();
        let mut held = ByHand::default();
        held.note(element("first"), start);
        held.note(element("second"), start + Duration::from_secs(2));
        let now = start + Duration::from_secs(2);
        assert!(held.holds(&element("first"), now));
        assert!(!held.holds(&element("other"), now));
        let later = start + HAND_LIFE;
        assert!(!held.holds(&element("first"), later));
        assert!(held.holds(&element("second"), later));
        held.note(element("second"), later);
        assert_eq!(held.0.len(), 1);
        held.keep(later + Duration::from_secs(2));
        assert!(held.holds(&element("second"), later + Duration::from_secs(4)));
    }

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
