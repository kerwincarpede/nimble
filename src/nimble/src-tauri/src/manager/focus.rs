use crate::tiling::{Desktop, FocusOwner, WindowId};
use std::time::{Duration, Instant};

pub(super) const FOCUS_SETTLE: Duration = Duration::from_millis(50);
const AFTER_SWITCH: Duration = Duration::from_millis(500);
const AFTER_OVERVIEW: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FocusChange {
    pub window: WindowId,
    from: FocusOwner,
    to: FocusOwner,
}

impl FocusChange {
    pub(super) fn chosen_by_user(&self, desktop: &dyn Desktop) -> bool {
        desktop.focus_owner() == Some(self.to)
            && desktop.app_shown(self.from.app)
            && (self.from.app != self.to.app
                || self
                    .from
                    .window
                    .is_none_or(|window| desktop.live_frame(window).is_ok()))
    }
}

#[derive(Debug, Default)]
pub(super) struct FocusTrail {
    last: Option<FocusOwner>,
    quiet_until: Option<Instant>,
}

impl FocusTrail {
    pub(super) fn switched(&mut self, owner: Option<FocusOwner>, now: Instant) {
        self.record(owner);
        self.quiet_until = Some(now + AFTER_SWITCH);
    }

    pub(super) fn sample(
        &mut self,
        owner: Option<FocusOwner>,
        now: Instant,
    ) -> Option<FocusChange> {
        let from = self.last;
        self.record(owner);
        if self.quiet_until.is_some_and(|until| now < until) {
            return None;
        }
        let (from, to) = (from?, owner?);
        let window = to.window?;
        (from.window != Some(window)).then_some(FocusChange { window, from, to })
    }

    pub(super) fn rests_on(&self, owner: FocusOwner) -> bool {
        self.last == Some(owner)
    }

    fn record(&mut self, owner: Option<FocusOwner>) {
        let Some(mut owner) = owner else {
            return;
        };
        if let Some(last) = self.last.filter(|last| last.app == owner.app) {
            owner.window = owner.window.or(last.window);
        }
        self.last = Some(owner);
    }
}

#[derive(Debug, Default)]
struct Overview {
    open: bool,
    closed: Option<Instant>,
}

impl Overview {
    fn hear(&mut self, open: bool, now: Instant) {
        self.open = open;
        self.closed = (!open).then_some(now);
    }

    fn in_use(&self, now: Instant) -> bool {
        self.open
            || self
                .closed
                .is_some_and(|at| now.duration_since(at) < AFTER_OVERVIEW)
    }
}

const IDLE_WAIT: Duration = Duration::from_millis(250);
const OVERVIEW_WAIT: Duration = Duration::from_millis(4);

fn event_wait(overview_in_use: bool, choosing: bool) -> Duration {
    if overview_in_use || choosing {
        OVERVIEW_WAIT
    } else {
        IDLE_WAIT
    }
}

#[derive(Debug, Default)]
struct Front {
    pid: Option<i32>,
    watching: bool,
}

impl Front {
    fn sample(&mut self, pid: Option<i32>, notified: bool) -> bool {
        let activated = self.watching && pid != self.pid;
        self.pid = pid;
        self.watching = true;
        activated || notified
    }

    fn pause(&mut self) {
        self.watching = false;
    }
}

#[cfg(target_os = "macos")]
mod native {
    use super::super::Event;
    use super::{Front, Overview, event_wait};
    use crate::highlight::{
        observers::{self, OBSERVER_LIMIT, PidCache, Registration, Watch},
        wake::{self, Activations, RunLoopWake},
    };
    use core_foundation::{
        base::{CFType, CFTypeRef, TCFType},
        string::{CFString, CFStringRef},
    };
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSRunningApplication, NSWorkspace};
    use objc2_foundation::NSString;
    use std::sync::mpsc::Sender;
    use std::{
        cell::Cell,
        ffi::c_void,
        ptr,
        time::{Duration, Instant},
    };

    type AxObserverCallback = unsafe extern "C" fn(CFTypeRef, CFTypeRef, CFStringRef, *mut c_void);

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
        fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
        fn AXObserverCreate(
            pid: i32,
            callback: AxObserverCallback,
            observer: *mut CFTypeRef,
        ) -> i32;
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
    }

    const CHOICE_TIME: Duration = Duration::from_millis(150);
    const DOCK_CHECK: Duration = Duration::from_secs(2);
    const DOCK_NOTIFICATIONS: [&str; 4] = [
        "AXExposeShowAllWindows",
        "AXExposeShowFrontWindows",
        "AXExposeShowDesktop",
        "AXExposeExit",
    ];
    const IDLE: Duration = Duration::from_millis(250);
    const NOTIFICATIONS: [&str; 2] = ["AXFocusedWindowChanged", "AXMainWindowChanged"];
    const TIMEOUT: f32 = 0.25;

    static WAKE: RunLoopWake = RunLoopWake::new();

    thread_local! {
        static NOTIFIED: Cell<bool> = const { Cell::new(false) };
        static OVERVIEW: Cell<Option<bool>> = const { Cell::new(None) };
    }

    struct Observer {
        pid: i32,
        observer: CFType,
        source: CFTypeRef,
        run_loop: CFTypeRef,
        attached: bool,
        registration: Registration,
    }

    impl Observer {
        fn new(pid: i32, notifications: &[&'static str]) -> Option<Self> {
            let mut observer: CFTypeRef = ptr::null();
            let created = unsafe { AXObserverCreate(pid, on_notification, &raw mut observer) };
            if created != 0 || observer.is_null() {
                return None;
            }
            let observer = unsafe { CFType::wrap_under_create_rule(observer) };
            let element = app_element(pid)?;
            let registration =
                Registration::new(notifications, |name| register(&observer, &element, name));
            let source = unsafe { AXObserverGetRunLoopSource(observer.as_CFTypeRef()) };
            let run_loop = unsafe { CFRunLoopGetCurrent() as CFTypeRef };
            Some(Self {
                pid,
                observer,
                source,
                run_loop,
                attached: false,
                registration,
            })
        }

        fn attached(pid: i32, notifications: &[&'static str]) -> Option<Self> {
            let mut observer = Self::new(pid, notifications)?;
            observer.attach();
            Some(observer)
        }
    }

    impl Watch for Observer {
        fn attach(&mut self) {
            if !self.attached && !self.source.is_null() {
                unsafe { CFRunLoopAddSource(self.run_loop, self.source, kCFRunLoopDefaultMode) };
                self.attached = true;
            }
        }

        fn detach(&mut self) {
            if self.attached {
                unsafe { CFRunLoopRemoveSource(self.run_loop, self.source, kCFRunLoopDefaultMode) };
                self.attached = false;
            }
        }

        fn complete(&self) -> bool {
            self.registration.complete()
        }

        fn retry(&mut self) {
            if let Some(element) = app_element(self.pid) {
                self.registration
                    .retry(|name| register(&self.observer, &element, name));
            }
        }
    }

    fn app_element(pid: i32) -> Option<CFType> {
        let element = unsafe { AXUIElementCreateApplication(pid) };
        if element.is_null() {
            return None;
        }
        let element = unsafe { CFType::wrap_under_create_rule(element) };
        unsafe { AXUIElementSetMessagingTimeout(element.as_CFTypeRef(), TIMEOUT) };
        Some(element)
    }

    fn register(observer: &CFType, element: &CFType, name: &str) -> i32 {
        let name = CFString::new(name);
        unsafe {
            AXObserverAddNotification(
                observer.as_CFTypeRef(),
                element.as_CFTypeRef(),
                name.as_concrete_TypeRef(),
                ptr::null_mut(),
            )
        }
    }

    impl Drop for Observer {
        fn drop(&mut self) {
            self.detach();
        }
    }

    unsafe extern "C" fn on_notification(
        _observer: CFTypeRef,
        _element: CFTypeRef,
        notification: CFStringRef,
        _refcon: *mut c_void,
    ) {
        let name = unsafe { CFString::wrap_under_get_rule(notification) }.to_string();
        if name.starts_with("AXExpose") {
            let _ = OVERVIEW.try_with(|overview| overview.set(Some(name != "AXExposeExit")));
        } else {
            let _ = NOTIFIED.try_with(|notified| notified.set(true));
        }
    }

    fn dock_pid() -> Option<i32> {
        autoreleasepool(|_| {
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
                "com.apple.dock",
            ))
            .iter()
            .map(|app| app.processIdentifier())
            .find(|pid| *pid > 0)
        })
    }

    fn frontmost_pid() -> Option<i32> {
        autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| app.processIdentifier())
        })
    }

    fn trusted() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    fn front_observer(pid: i32) -> Option<Observer> {
        trusted()
            .then(|| Observer::new(pid, &NOTIFICATIONS))
            .flatten()
    }

    pub(in crate::manager) fn watch(
        events: Sender<Event>,
        wanted: impl Fn() -> bool + Send + 'static,
        follow_choice: impl Fn() -> bool + Send + 'static,
    ) {
        let _ = std::thread::Builder::new()
            .name("nimble-focus".into())
            .spawn(move || {
                let _wake = WAKE.attach();
                let _activations = Activations::wake(&WAKE);
                let mut front = Front::default();
                let mut observers: PidCache<Observer> = PidCache::new(OBSERVER_LIMIT);
                let mut dock: Option<Observer> = None;
                let mut dock_checked: Option<Instant> = None;
                let mut overview = Overview::default();
                let mut choosing: Option<Instant> = None;
                let mut started = false;
                loop {
                    if !wanted() {
                        observers.clear();
                        dock = None;
                        dock_checked = None;
                        overview = Overview::default();
                        choosing = None;
                        started = false;
                        front.pause();
                        std::thread::sleep(IDLE);
                        continue;
                    }
                    let mut retried = false;
                    if started {
                        let now = Instant::now();
                        retried = observers.retry(now);
                        let wait = event_wait(overview.in_use(now), choosing.is_some());
                        wake::run_until_woken(observers::poll_wait(
                            retried,
                            observers.retry_wait(now),
                            wait,
                        ));
                    }
                    started = true;
                    let pid = frontmost_pid();
                    let now = Instant::now();
                    if let Some(open) = OVERVIEW.with(Cell::take) {
                        overview.hear(open, now);
                    }
                    let notified = NOTIFIED.with(|notified| notified.replace(false)) || retried;
                    let mut wake = front.sample(pid, notified);
                    if wake && overview.in_use(now) {
                        choosing.get_or_insert(now + CHOICE_TIME);
                    }
                    if let Some(until) = choosing {
                        wake = follow_choice() || now >= until;
                        if wake {
                            choosing = None;
                        }
                    }
                    if wake && events.send(Event::Wake).is_err() {
                        return;
                    }
                    observers.activate(pid, front_observer);
                    if dock_checked.is_none_or(|at| at.elapsed() >= DOCK_CHECK) {
                        dock_checked = Some(Instant::now());
                        observers.retain(observers::alive);
                        observers.ensure(front_observer);
                        let found = dock_pid();
                        if dock.as_ref().map(|o| o.pid) != found {
                            dock = found
                                .filter(|_| trusted())
                                .and_then(|pid| Observer::attached(pid, &DOCK_NOTIFICATIONS));
                            overview = Overview::default();
                        }
                    }
                }
            });
    }
}

#[cfg(target_os = "macos")]
pub(super) use native::watch;

#[cfg(test)]
mod tests {
    use super::{
        AFTER_OVERVIEW, AFTER_SWITCH, FocusTrail, Front, IDLE_WAIT, OVERVIEW_WAIT, Overview,
        event_wait,
    };
    use crate::tiling::{FocusOwner, WindowId};
    use std::time::Instant;

    fn owner(app: i32, window: Option<WindowId>) -> Option<FocusOwner> {
        Some(FocusOwner { app, window })
    }

    #[test]
    fn a_launcher_or_dialog_returning_focus_is_not_a_new_choice() {
        let now = Instant::now();
        let mut trail = FocusTrail::default();
        assert!(trail.sample(owner(1, Some(10)), now).is_none());
        assert!(trail.sample(None, now).is_none());
        assert!(trail.sample(owner(1, Some(10)), now).is_none());
        assert!(trail.sample(owner(1, None), now).is_none());
        assert!(trail.sample(owner(1, Some(10)), now).is_none());
    }

    #[test]
    fn choosing_the_same_window_after_the_desktop_is_a_new_choice() {
        let now = Instant::now();
        let mut trail = FocusTrail::default();
        trail.sample(owner(1, Some(10)), now);
        assert!(trail.sample(owner(2, None), now).is_none());
        let change = trail.sample(owner(1, Some(10)), now);
        assert_eq!(change.map(|change| change.window), Some(10));
    }

    #[test]
    fn the_trail_rests_on_the_last_owner_until_another_app_or_window_takes_focus() {
        let now = Instant::now();
        let at = |app, window| FocusOwner {
            app,
            window: Some(window),
        };
        let mut trail = FocusTrail::default();
        assert!(!trail.rests_on(at(1, 10)));
        trail.sample(owner(1, Some(10)), now);
        assert!(trail.rests_on(at(1, 10)));
        trail.sample(owner(1, None), now);
        assert!(trail.rests_on(at(1, 10)));
        assert!(!trail.rests_on(at(1, 11)));
        trail.sample(owner(2, None), now);
        assert!(!trail.rests_on(at(1, 10)));
        assert!(trail.sample(owner(1, Some(10)), now).is_some());
    }

    #[test]
    fn mission_control_stays_in_use_briefly_after_it_closes() {
        let now = Instant::now();
        let mut overview = Overview::default();
        assert!(!overview.in_use(now));
        overview.hear(true, now);
        assert!(overview.in_use(now + AFTER_OVERVIEW * 10));
        overview.hear(false, now);
        assert!(overview.in_use(now));
        assert!(!overview.in_use(now + AFTER_OVERVIEW));
    }

    #[test]
    fn a_late_activation_after_a_switch_is_ignored() {
        let now = Instant::now();
        let mut trail = FocusTrail::default();
        trail.switched(owner(1, Some(10)), now);
        assert!(trail.sample(owner(2, Some(20)), now).is_none());
        assert!(
            trail
                .sample(owner(1, Some(10)), now + AFTER_SWITCH)
                .is_some()
        );
    }

    #[test]
    fn wakes_on_app_activation_and_focus_notifications_only() {
        let mut front = Front::default();
        assert!(!front.sample(Some(1), false));
        assert!(!front.sample(Some(1), false));
        assert!(front.sample(Some(1), true));
        assert!(front.sample(Some(2), false));
        assert!(front.sample(None, false));
        assert!(!front.sample(None, false));
    }

    #[test]
    fn focus_events_end_the_wait_and_only_mission_control_polls_quickly() {
        assert_eq!(event_wait(false, false), IDLE_WAIT);
        assert_eq!(event_wait(true, false), OVERVIEW_WAIT);
        assert_eq!(event_wait(false, true), OVERVIEW_WAIT);
        assert!(IDLE_WAIT > OVERVIEW_WAIT * 10);
    }

    #[test]
    fn a_pause_forgets_activations_while_nothing_watched() {
        let mut front = Front::default();
        front.sample(Some(1), false);
        front.pause();
        assert!(!front.sample(Some(2), false));
        assert!(front.sample(Some(3), false));
    }
}
