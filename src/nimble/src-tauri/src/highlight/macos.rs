use std::{
    cell::RefCell,
    ffi::c_void,
    ptr,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, CFTypeID, CFTypeRef, TCFType},
    boolean::CFBoolean,
    string::{CFString, CFStringRef},
};
use core_graphics::geometry::{CGPoint, CGSize};
use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use tauri::{AppHandle, Runtime};

use super::{
    Focused, Rect,
    observers::{self, LastWatched, OBSERVER_LIMIT, PidCache, Registration, Watch},
    skylight,
    wake::{self, Activations, RunLoopWake},
};

type AxObserverCallback = unsafe extern "C" fn(CFTypeRef, CFTypeRef, CFStringRef, *mut c_void);
type AxGetWindow = unsafe extern "C" fn(CFTypeRef, *mut u32) -> i32;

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
    fn AXUIElementCopyMultipleAttributeValues(
        element: CFTypeRef,
        attributes: CFArrayRef,
        options: u32,
        values: *mut CFArrayRef,
    ) -> i32;
    fn AXValueGetTypeID() -> CFTypeID;
    fn AXValueGetType(value: CFTypeRef) -> u32;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, data: *mut c_void) -> bool;
    fn AXObserverCreate(pid: i32, callback: AxObserverCallback, observer: *mut CFTypeRef) -> i32;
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
    fn CFNullGetTypeID() -> CFTypeID;
}

const POSITION: u32 = 1;
const SIZE: u32 = 2;
const AX_ERROR_VALUE: u32 = 5;
const IDLE_WAIT: Duration = Duration::from_millis(250);
const DOCK_CHECK: Duration = Duration::from_secs(2);
const DRAG_QUIET: Duration = Duration::from_millis(150);
const TIMEOUT: f32 = 0.25;

const APP_NOTIFICATIONS: [&str; 8] = [
    "AXFocusedWindowChanged",
    "AXMainWindowChanged",
    "AXWindowMoved",
    "AXWindowResized",
    "AXWindowMiniaturized",
    "AXWindowDeminiaturized",
    "AXApplicationHidden",
    "AXApplicationShown",
];

const WINDOW_ATTRIBUTES: [&str; 7] = [
    "AXMinimized",
    "AXRole",
    "AXSubrole",
    "AXPosition",
    "AXSize",
    "AXTitle",
    "AXFullScreen",
];

const DOCK_NOTIFICATIONS: [&str; 4] = [
    "AXExposeShowAllWindows",
    "AXExposeShowFrontWindows",
    "AXExposeShowDesktop",
    "AXExposeExit",
];

static NATIVE_MOVE: AtomicU64 = AtomicU64::new(0);
static EPOCH: OnceLock<Instant> = OnceLock::new();

fn millis() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

static RUNNING: AtomicU64 = AtomicU64::new(0);
static NEXT: Mutex<u64> = Mutex::new(0);
pub(super) static WAKE: RunLoopWake = RunLoopWake::new();

pub(super) fn wake() {
    WAKE.wake();
}

#[derive(Debug, Default, PartialEq)]
struct Events {
    changed: bool,
    moved: bool,
    overview: Option<bool>,
}

impl Events {
    fn hear(&mut self, name: &str) {
        match name {
            "AXExposeExit" => self.overview = Some(false),
            name if name.starts_with("AXExposeShow") => self.overview = Some(true),
            name => {
                self.changed = true;
                self.moved |= matches!(name, "AXWindowMoved" | "AXWindowResized");
            }
        }
    }
}

thread_local! {
    static EVENTS: RefCell<Events> = RefCell::new(Events::default());
}

pub(super) fn supported() -> bool {
    true
}

pub(super) fn start<R: Runtime>(app: AppHandle<R>) {
    let generation = {
        let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
        if RUNNING.load(Ordering::SeqCst) != 0 {
            return;
        }
        *next += 1;
        RUNNING.store(*next, Ordering::SeqCst);
        *next
    };
    let spawned = std::thread::Builder::new()
        .name("nimble-highlight".into())
        .spawn(move || track(&app, generation));
    if spawned.is_err() {
        let _ = RUNNING.compare_exchange(generation, 0, Ordering::SeqCst, Ordering::SeqCst);
    }
}

pub(super) fn stop() {
    let _next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    RUNNING.store(0, Ordering::SeqCst);
    WAKE.wake();
}

#[derive(Debug, Default)]
struct Drag {
    last_move: Option<Instant>,
}

impl Drag {
    fn moved(&mut self, now: Instant) -> Option<bool> {
        let started = self.last_move.is_none();
        self.last_move = Some(now);
        started.then_some(true)
    }

    fn tick(&mut self, now: Instant) -> Option<bool> {
        let last = self.last_move?;
        (now.duration_since(last) >= DRAG_QUIET).then(|| {
            self.last_move = None;
            false
        })
    }

    fn wait(&self, now: Instant) -> Duration {
        self.last_move.map_or(IDLE_WAIT, |last| {
            DRAG_QUIET
                .saturating_sub(now.saturating_duration_since(last))
                .min(IDLE_WAIT)
        })
    }
}

struct Observer {
    pid: i32,
    observer: CFType,
    source: CFTypeRef,
    run_loop: CFTypeRef,
    attached: bool,
    registration: Registration,
    watched: std::cell::RefCell<LastWatched<CFType>>,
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
            watched: std::cell::RefCell::default(),
        })
    }

    fn attached(pid: i32, notifications: &[&'static str]) -> Option<Self> {
        let mut observer = Self::new(pid, notifications)?;
        observer.attach();
        Some(observer)
    }

    fn watch_window(&self, window: &CFType) {
        self.watched.borrow_mut().watch(window.clone(), |window| {
            register(&self.observer, window, "AXUIElementDestroyed")
        });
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
    if notification.is_null() {
        return;
    }
    let name = unsafe { CFString::wrap_under_get_rule(notification) }.to_string();
    let _ = EVENTS.try_with(|events| events.borrow_mut().hear(&name));
}

fn front_observer(pid: i32) -> Option<Observer> {
    trusted()
        .then(|| Observer::new(pid, &APP_NOTIFICATIONS))
        .flatten()
}

fn track<R: Runtime>(app: &AppHandle<R>, generation: u64) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || follow_window_server(handle));
    let _wake = WAKE.attach();
    let _activations = Activations::wake(&WAKE);
    let mut observers: PidCache<Observer> = PidCache::new(OBSERVER_LIMIT);
    let mut dock: Option<Observer> = None;
    let mut dock_checked: Option<Instant> = None;
    let mut overview = false;
    let mut drag = Drag::default();
    let mut last: Option<Option<Focused>> = None;
    let mut active_pid: Option<i32> = None;
    let mut started = false;
    let mut recheck = false;
    let mut native_seen = NATIVE_MOVE.load(Ordering::SeqCst);
    while RUNNING.load(Ordering::SeqCst) == generation {
        if started {
            let now = Instant::now();
            let retried = observers.retry(now);
            let immediate = retried || recheck || super::layout_refresh().is_some();
            let wait = observers::poll_wait(immediate, observers.retry_wait(now), drag.wait(now));
            wake::run_until_woken(wait);
            if RUNNING.load(Ordering::SeqCst) != generation {
                break;
            }
            if retried || recheck {
                EVENTS.with(|events| events.borrow_mut().changed = true);
                recheck = false;
            }
        }
        started = true;
        let pid = frontmost_pid();
        let switched = pid != active_pid;
        let mut events = EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()));
        if let Some(open) = events.overview
            && open != overview
        {
            overview = open;
            super::report_overview(app, open);
            events.changed |= !open;
        }
        let native = NATIVE_MOVE.load(Ordering::SeqCst);
        if native != native_seen {
            native_seen = native;
            if !super::layout_hidden() {
                events.moved = true;
            }
        }
        let layout = super::layout_refresh();
        if layout.is_some() {
            drag = Drag::default();
            events.moved = false;
        }
        let now = Instant::now();
        if !super::layout_hidden()
            && events.moved
            && let Some(dragging) = drag.moved(now)
        {
            super::report_drag(app, dragging);
        } else if !events.moved
            && let Some(dragging) = drag.tick(now)
        {
            super::report_drag(app, dragging);
            events.changed = true;
        }
        let mut ax_window = None;
        if switched || events.changed || layout.is_some() {
            let found = pid.and_then(focused_window);
            let focused = found.as_ref().map(|(focused, _)| focused.clone());
            ax_window = found.map(|(_, window)| window);
            if let Some(generation) = layout
                && !super::resume_layout(app, generation, focused.clone())
            {
                continue;
            }
            if last.as_ref() != Some(&focused) {
                let window = focused.as_ref().map_or(0, |f| f.window);
                if last
                    .as_ref()
                    .and_then(Option::as_ref)
                    .map_or(0, |f| f.window)
                    != window
                {
                    let _ = app.run_on_main_thread(move || {
                        super::native_window(skylight::watch(window as u32).then_some(window));
                    });
                }
                if layout.is_none() {
                    super::report(app, focused.clone());
                }
                last = Some(focused);
            }
        }
        if switched {
            active_pid = pid;
            if observers.activate(pid, front_observer) {
                recheck = true;
            }
        }
        if let (Some(pid), Some(window)) = (pid, ax_window.as_ref())
            && let Some(observer) = observers.active_for(pid)
        {
            observer.watch_window(window);
        }
        if dock_checked.is_none_or(|at| at.elapsed() >= DOCK_CHECK) {
            dock_checked = Some(Instant::now());
            observers.retain(observers::alive);
            observers.ensure(front_observer);
            let found = dock_pid();
            if dock.as_ref().map(|o| o.pid) != found {
                dock = found
                    .filter(|_| trusted())
                    .and_then(|pid| Observer::attached(pid, &DOCK_NOTIFICATIONS));
            }
        }
    }
    if drag.last_move.is_some() {
        super::report_drag(app, false);
    }
    if overview {
        super::report_overview(app, false);
    }
}

fn follow_window_server<R: Runtime>(app: AppHandle<R>) {
    skylight::start(move |window, rect| {
        NATIVE_MOVE.store(millis(), Ordering::SeqCst);
        super::moved_natively(&app, u64::from(window), rect);
        WAKE.wake();
    });
}

pub(super) fn on_main_thread() -> bool {
    MainThreadMarker::new().is_some()
}

pub(super) fn appkit_frame(frame: Rect, primary_height: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(frame.x, primary_height - frame.y - frame.height),
        NSSize::new(frame.width, frame.height),
    )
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

fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

fn frontmost_pid() -> Option<i32> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier())
    })
}

fn running_app(pid: i32) -> (bool, String) {
    autoreleasepool(|_| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid).map_or_else(
            || (false, String::new()),
            |app| {
                let id = app.bundleIdentifier().map(|id| id.to_string());
                (app.isHidden(), id.unwrap_or_default())
            },
        )
    })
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

fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let name = CFString::new(name);
    let mut value = ptr::null();
    let result = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            &raw mut value,
        )
    };
    (result == 0 && !value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) })
}

fn decode_geometry<T: Default>(value: Option<&CFType>, kind: u32) -> Option<T> {
    let value = value?;
    let mut data = T::default();
    let read = unsafe {
        value.type_of() == AXValueGetTypeID()
            && AXValueGetValue(value.as_CFTypeRef(), kind, (&raw mut data).cast())
    };
    read.then_some(data)
}

fn window_number(element: &CFType) -> Option<u32> {
    static GET: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let found = *GET.get_or_init(|| unsafe {
        libc::dlsym(libc::RTLD_DEFAULT, c"_AXUIElementGetWindow".as_ptr()) as usize
    });
    if found == 0 {
        return None;
    }
    let get: AxGetWindow = unsafe { std::mem::transmute::<usize, AxGetWindow>(found) };
    let mut number = 0u32;
    (unsafe { get(element.as_CFTypeRef(), &raw mut number) } == 0 && number != 0).then_some(number)
}

fn markable(role: Option<&str>, subrole: Option<&str>) -> bool {
    role.is_none_or(|role| role == "AXWindow")
        && subrole.is_none_or(|subrole| subrole == "AXStandardWindow")
}

#[derive(Debug, Default, PartialEq)]
struct WindowFacts {
    minimized: bool,
    role: Option<String>,
    subrole: Option<String>,
    rect: Option<Rect>,
    title: String,
    full_screen: bool,
}

fn batch_item(raw: CFTypeRef) -> Option<CFType> {
    if raw.is_null() {
        return None;
    }
    let value = unsafe { CFType::wrap_under_get_rule(raw) };
    let kind = value.type_of();
    let error = kind == unsafe { AXValueGetTypeID() }
        && unsafe { AXValueGetType(value.as_CFTypeRef()) } == AX_ERROR_VALUE;
    (kind != unsafe { CFNullGetTypeID() } && !error).then_some(value)
}

fn window_facts(values: &[Option<CFType>]) -> WindowFacts {
    let value = |index: usize| values.get(index).and_then(Option::as_ref);
    let flag = |index| {
        value(index)
            .and_then(|value| value.downcast::<CFBoolean>())
            .is_some_and(bool::from)
    };
    let text = |index| {
        value(index)
            .and_then(|value| value.downcast::<CFString>())
            .map(|value| value.to_string())
    };
    let origin: Option<CGPoint> = decode_geometry(value(3), POSITION);
    let size: Option<CGSize> = decode_geometry(value(4), SIZE);
    WindowFacts {
        minimized: flag(0),
        role: text(1),
        subrole: text(2),
        rect: origin
            .zip(size)
            .and_then(|(origin, size)| window_rect(origin, size)),
        title: text(5).unwrap_or_default(),
        full_screen: flag(6),
    }
}

fn read_facts_with(
    batch: impl FnOnce() -> Option<Vec<Option<CFType>>>,
    mut single: impl FnMut(&str) -> Option<CFType>,
) -> WindowFacts {
    let values = batch()
        .filter(|values| values.len() == WINDOW_ATTRIBUTES.len())
        .unwrap_or_else(|| WINDOW_ATTRIBUTES.iter().map(|name| single(name)).collect());
    window_facts(&values)
}

fn batch(window: &CFType) -> Option<Vec<Option<CFType>>> {
    let names = CFArray::from_CFTypes(&WINDOW_ATTRIBUTES.map(CFString::from_static_string));
    let mut values: CFArrayRef = ptr::null();
    let result = unsafe {
        AXUIElementCopyMultipleAttributeValues(
            window.as_CFTypeRef(),
            names.as_concrete_TypeRef(),
            0,
            &raw mut values,
        )
    };
    if result != 0 || values.is_null() {
        return None;
    }
    let values: CFArray<*const c_void> = unsafe { CFArray::wrap_under_create_rule(values) };
    Some(
        values
            .get_all_values()
            .into_iter()
            .map(batch_item)
            .collect(),
    )
}

fn read_facts(window: &CFType) -> WindowFacts {
    read_facts_with(|| batch(window), |name| attribute(window, name))
}

fn focused_window(pid: i32) -> Option<(Focused, CFType)> {
    let (hidden, app) = running_app(pid);
    if hidden {
        return None;
    }
    let element = app_element(pid)?;
    let window =
        attribute(&element, "AXFocusedWindow").or_else(|| attribute(&element, "AXMainWindow"))?;
    let facts = read_facts(&window);
    if facts.minimized {
        return None;
    }
    if !markable(facts.role.as_deref(), facts.subrole.as_deref()) {
        return None;
    }
    Some((
        Focused {
            rect: facts.rect?,
            app,
            title: facts.title,
            full_screen: facts.full_screen,
            pid: pid as u32,
            window: window_number(&window).map_or(0, u64::from),
        },
        window,
    ))
}

fn window_rect(origin: CGPoint, size: CGSize) -> Option<Rect> {
    (size.width > 0.0 && size.height > 0.0).then_some(Rect {
        x: origin.x,
        y: origin.y,
        width: size.width,
        height: size.height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    }

    fn ax_value<T>(kind: u32, data: &T) -> CFType {
        unsafe { CFType::wrap_under_create_rule(AXValueCreate(kind, (data as *const T).cast())) }
    }

    fn ax_error(code: i32) -> CFType {
        ax_value(AX_ERROR_VALUE, &code)
    }

    fn standard_window() -> Vec<Option<CFType>> {
        vec![
            Some(CFBoolean::false_value().as_CFType()),
            Some(CFString::new("AXWindow").as_CFType()),
            Some(CFString::new("AXStandardWindow").as_CFType()),
            Some(ax_value(POSITION, &CGPoint::new(10.0, 20.0))),
            Some(ax_value(SIZE, &CGSize::new(800.0, 600.0))),
            Some(CFString::new("Notes").as_CFType()),
            Some(CFBoolean::true_value().as_CFType()),
        ]
    }

    fn standard_facts() -> WindowFacts {
        WindowFacts {
            minimized: false,
            role: Some("AXWindow".into()),
            subrole: Some("AXStandardWindow".into()),
            rect: Some(Rect {
                x: 10.0,
                y: 20.0,
                width: 800.0,
                height: 600.0,
            }),
            title: "Notes".into(),
            full_screen: true,
        }
    }

    #[test]
    fn one_batched_read_describes_the_focused_window() {
        assert_eq!(window_facts(&standard_window()), standard_facts());
    }

    #[test]
    fn batched_errors_and_nulls_read_as_missing_attributes() {
        let refs: Vec<CFType> = standard_window().into_iter().flatten().collect();
        let mut raw: Vec<CFTypeRef> = refs.iter().map(CFType::as_CFTypeRef).collect();
        let error = ax_error(-25205);
        raw[5] = error.as_CFTypeRef();
        raw[6] = ptr::null();
        let missing: Vec<Option<CFType>> = raw.into_iter().map(batch_item).collect();
        assert!(missing[5].is_none() && missing[6].is_none());
        assert_eq!(
            window_facts(&missing),
            WindowFacts {
                title: String::new(),
                full_screen: false,
                ..standard_facts()
            }
        );
        let minimized = vec![Some(CFBoolean::true_value().as_CFType())];
        assert!(window_facts(&minimized).minimized);
        assert_eq!(window_facts(&minimized).rect, None);
    }

    #[test]
    fn a_failed_batch_falls_back_to_one_read_per_attribute() {
        let window = standard_window();
        let mut asked = Vec::new();
        let facts = read_facts_with(
            || None,
            |name| {
                asked.push(name.to_owned());
                let index = WINDOW_ATTRIBUTES.iter().position(|n| *n == name)?;
                window[index].clone()
            },
        );
        assert_eq!(facts, standard_facts());
        assert_eq!(asked, WINDOW_ATTRIBUTES);
        let short = read_facts_with(
            || Some(vec![None]),
            |name| {
                let index = WINDOW_ATTRIBUTES.iter().position(|n| *n == name)?;
                window[index].clone()
            },
        );
        assert_eq!(short, standard_facts());
    }

    #[test]
    fn a_successful_batch_reads_nothing_one_at_a_time() {
        let facts = read_facts_with(
            || Some(standard_window()),
            |name| panic!("read {name} one at a time"),
        );
        assert_eq!(facts, standard_facts());
    }

    #[test]
    fn a_drag_s_quiet_spell_shortens_the_wait_for_events() {
        let start = Instant::now();
        let mut drag = Drag::default();
        assert_eq!(drag.wait(start), IDLE_WAIT);
        drag.moved(start);
        assert_eq!(
            drag.wait(start + Duration::from_millis(100)),
            Duration::from_millis(50)
        );
        assert_eq!(drag.wait(start + Duration::from_secs(1)), Duration::ZERO);
    }

    #[test]
    fn a_burst_of_moves_is_one_drag_that_ends_after_a_quiet_spell() {
        let start = Instant::now();
        let mut drag = Drag::default();
        assert_eq!(drag.tick(start), None);
        assert_eq!(drag.moved(start), Some(true));
        assert_eq!(drag.moved(start + Duration::from_millis(100)), None);
        assert_eq!(drag.tick(start + Duration::from_millis(200)), None);
        assert_eq!(drag.moved(start + Duration::from_millis(220)), None);
        assert_eq!(drag.tick(start + Duration::from_millis(370)), Some(false));
        assert_eq!(drag.tick(start + Duration::from_millis(900)), None);
        assert_eq!(drag.moved(start + Duration::from_millis(950)), Some(true));
    }

    #[test]
    fn a_frame_turns_over_into_appkit_s_coordinates() {
        let rect = appkit_frame(
            Rect {
                x: 100.0,
                y: 50.0,
                width: 400.0,
                height: 300.0,
            },
            1000.0,
        );
        assert_eq!((rect.origin.x, rect.origin.y), (100.0, 650.0));
        assert_eq!((rect.size.width, rect.size.height), (400.0, 300.0));
    }

    #[test]
    fn only_an_app_s_own_windows_are_marked() {
        assert!(markable(Some("AXWindow"), Some("AXStandardWindow")));
        assert!(markable(None, None));
        for subrole in [
            "AXDialog",
            "AXSystemDialog",
            "AXFloatingWindow",
            "AXSystemFloatingWindow",
            "AXUnknown",
        ] {
            assert!(!markable(Some("AXWindow"), Some(subrole)), "{subrole}");
        }
        assert!(!markable(Some("AXSheet"), None));
    }

    #[test]
    fn the_dock_s_notifications_open_and_close_the_overview() {
        let mut events = Events::default();
        events.hear("AXExposeShowAllWindows");
        assert_eq!(events.overview, Some(true));
        assert!(!events.changed);
        events.hear("AXExposeExit");
        assert_eq!(events.overview, Some(false));
        events.hear("AXWindowMoved");
        assert!(events.changed && events.moved);
        let mut focus = Events::default();
        focus.hear("AXFocusedWindowChanged");
        assert!(focus.changed && !focus.moved && focus.overview.is_none());
    }

    #[test]
    fn an_empty_window_has_no_frame() {
        let origin = CGPoint::new(10.0, 20.0);
        assert_eq!(
            window_rect(origin, CGSize::new(300.0, 200.0)),
            Some(Rect {
                x: 10.0,
                y: 20.0,
                width: 300.0,
                height: 200.0
            })
        );
        assert_eq!(window_rect(origin, CGSize::new(0.0, 200.0)), None);
    }

    #[test]
    fn start_and_stop_are_idempotent() {
        stop();
        stop();
        assert_eq!(RUNNING.load(Ordering::SeqCst), 0);
    }
}
