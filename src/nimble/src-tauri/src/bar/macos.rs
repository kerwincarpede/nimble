use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ptr::NonNull;
use std::sync::{
    Arc, Condvar, Mutex, RwLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::Instant;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, sel,
};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSEvent, NSEventMask,
    NSMainMenuWindowLevel, NSPanel, NSResponder, NSScreen, NSStatusWindowLevel, NSWindow,
    NSWindowCollectionBehavior, NSWindowLevel, NSWindowStyleMask, NSWorkspace,
    NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceDidActivateApplicationNotification,
    NSWorkspaceDidTerminateApplicationNotification, NSWorkspaceScreensDidSleepNotification,
    NSWorkspaceScreensDidWakeNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObjectProtocol, NSPoint, NSRect, NSSize,
};
use tauri::{
    AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use super::appbar::{self, ScreenRect};
use super::bench::BenchProgress;
use super::edge;
use super::island::{Drawn, Fit, fitted_island_frame, fresh_fit};
use super::layout::{self, Frame, Layout, Reservation};
use super::notice::LayoutNotice;
use super::overview::Overview;
use super::panels::{OpenPanel, PanelId};
use super::park::{Labels, MAX_PARKED, Monitoring, PARK_TTL, ParkedPool};
use super::placement::{self, Room};
use super::registry::{
    PanelState, State, commit_detail, display_label_is_bar, keyboard_sibling, label_for,
    pass_start, reservations,
};
use super::screens::{self, Screen};
use super::settings::BarSettings;
use super::window::{self, BarWindows, DisplayArea};
use super::wing::{Fold, Presentation};
use super::{Snapshot, Workspaces, ai_usage, device, front_app, settings, system};

const STATE_CHANGED: &str = "bar://state-changed";
const WING_FOLD: &str = "bar://wing-fold";
const PARKED: &str = "bar://parked";
const POINTER_LEFT: &str = "bar://pointer-left";
const POINTER_AT: &str = "bar://pointer";
const LAYOUT_CHANGED: &str = "bar://layout-changed";
static WING_PRESENTATION: AtomicU64 = AtomicU64::new(0);
static KEYABLE: AtomicBool = AtomicBool::new(false);
static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
static RESERVATIONS: RwLock<BTreeMap<String, Reservation>> = RwLock::new(BTreeMap::new());

struct ParkReaper {
    deadline: Mutex<Option<Instant>>,
    changed: Condvar,
}

static PARK_REAPER: std::sync::OnceLock<Arc<ParkReaper>> = std::sync::OnceLock::new();

fn set_park_reap_deadline(app: &AppHandle, deadline: Option<Instant>) {
    let reaper = if deadline.is_some() {
        PARK_REAPER.get_or_init(|| {
            let reaper = Arc::new(ParkReaper {
                deadline: Mutex::new(None),
                changed: Condvar::new(),
            });
            let worker = Arc::clone(&reaper);
            let handle = app.clone();
            let _ = std::thread::Builder::new()
                .name("nimble-bar-reaper".into())
                .spawn(move || {
                    let mut guard = worker
                        .deadline
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner());
                    loop {
                        let Some(target) = *guard else {
                            guard = worker
                                .changed
                                .wait(guard)
                                .unwrap_or_else(|poison| poison.into_inner());
                            continue;
                        };
                        let now = Instant::now();
                        if now >= target {
                            *guard = None;
                            drop(guard);
                            let app = handle.clone();
                            let _ = handle.run_on_main_thread(move || reap_parked(&app));
                            guard = worker
                                .deadline
                                .lock()
                                .unwrap_or_else(|poison| poison.into_inner());
                            continue;
                        }
                        let wait = target.saturating_duration_since(now);
                        let (next, _) = worker
                            .changed
                            .wait_timeout(guard, wait)
                            .unwrap_or_else(|poison| poison.into_inner());
                        guard = next;
                    }
                });
            reaper
        })
    } else if let Some(reaper) = PARK_REAPER.get() {
        reaper
    } else {
        return;
    };
    let mut guard = reaper
        .deadline
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if *guard != deadline {
        *guard = deadline;
        reaper.changed.notify_one();
    }
}

fn reap_parked(app: &AppHandle) {
    let now = Instant::now();
    let (evicted, next_deadline) = DESKTOP.with_borrow_mut(|desktop| {
        // A panel that can't be destroyed stays parked, as it did before
        // reaping, so its window and label stay tracked for reuse.
        let reapable = |panel: &Panel| !panel.fold.pending() && can_destroy(panel);
        let evicted = desktop.parked.evict(now, PARK_TTL, MAX_PARKED, reapable);
        let next = desktop.parked.next_deadline(PARK_TTL, reapable);
        (evicted, next)
    });
    for (label, panel) in evicted {
        if destroy_panel(&panel) {
            super::glass::forget(&label);
            LABELS.with_borrow_mut(|labels| labels.forget(&label));
        }
    }
    set_park_reap_deadline(app, next_deadline);
}

#[derive(Default)]
struct Desktop {
    enabled: bool,
    settings: BarSettings,
    ai_configured: bool,
    asleep: bool,
    closed: BTreeSet<String>,
    panels: BTreeMap<String, Panel>,
    parked: ParkedPool<Panel>,
}

struct Panel {
    window: WebviewWindow,
    frame: Option<NSRect>,
    closed_frame: Option<NSRect>,
    visible_frame: Option<NSRect>,
    wing_limit: Option<Frame>,
    wing_width: Option<f64>,
    appearance: Option<u64>,
    fold: Fold,
    shown: bool,
    shadow_room: f64,
    /// The parts of the bar the page drew, spans along it in points from
    /// the window's left edge, or its top edge on a rail; a click beside
    /// them passes through. Empty when the whole row takes clicks.
    parts: Vec<(f64, f64)>,
    island: Option<Island>,
    /// The one frame a bottom or right Halo window keeps, open or not, and
    /// its layout; see [`placement::Room::steady`].
    steady: Option<(NSRect, Layout)>,
    bench_expanded: bool,
    notice_expanded: bool,
    original_class: Option<&'static objc2::runtime::AnyClass>,
}

struct Island {
    layout: Layout,
    detail: OpenPanel,
    drawn: Option<Drawn>,
    closing: bool,
}

const CLOSE_FALLBACK: std::time::Duration = std::time::Duration::from_millis(700);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Expansion {
    Bench,
    Notice,
}

fn room_below_row(panel: &Panel, current: NSRect) -> Option<f64> {
    let closed = panel.closed_frame?;
    if current == closed {
        return Some(panel.shadow_room);
    }
    let only_notice = panel.notice_expanded && !panel.bench_expanded;
    (only_notice && resting_frame(panel, Layout::Full) == Some(current))
        .then_some(closed.origin.y + panel.shadow_room - current.origin.y)
}

fn resting_frame(panel: &Panel, layout: Layout) -> Option<NSRect> {
    let closed = panel.closed_frame?;
    if panel.bench_expanded || panel.notice_expanded {
        Some(to_rect(layout::bench_frame(
            to_frame(closed),
            layout,
            panel.wing_limit,
        )))
    } else {
        Some(panel.steady.map_or(closed, |(frame, _)| frame))
    }
}

thread_local! {
    static DESKTOP: RefCell<Desktop> = RefCell::default();
    static OBSERVER: RefCell<Option<Retained<Observer>>> = const { RefCell::new(None) };
    static LABELS: RefCell<Labels> = RefCell::default();
    static MONITOR: RefCell<Monitoring<Held>> = RefCell::default();
    static DISPLAYS: RefCell<Vec<(String, Frame)>> = const { RefCell::new(Vec::new()) };
    static ASIDE: RefCell<Option<String>> = const { RefCell::new(None) };
    static MENU_BAR_HIDES: Cell<bool> = const { Cell::new(false) };
    static POINTER: RefCell<Option<Pointer>> = const { RefCell::new(None) };
    static FITTED: RefCell<BTreeMap<PanelId, f64>> = const { RefCell::new(BTreeMap::new()) };
    static HOVER: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
    static POINTER_WANTED: Cell<bool> = const { Cell::new(false) };
    static UNDER_POINTER: RefCell<Option<String>> = const { RefCell::new(None) };
}

const ABOVE_MENU_BAR: NSWindowLevel = NSStatusWindowLevel + 1;
const UNDER_MENU_BAR: NSWindowLevel = NSMainMenuWindowLevel - 1;

struct Pointer {
    global: Option<Retained<AnyObject>>,
    local: Option<Retained<AnyObject>>,
}

struct Held {
    mouse: Option<Retained<AnyObject>>,
    activation: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

static HOLDING: AtomicBool = AtomicBool::new(false);
static MONITOR_SESSION: AtomicU64 = AtomicU64::new(0);

fn stop_monitor() -> Option<String> {
    remove(MONITOR.with(|monitor| monitor.try_borrow_mut().ok()?.stop()))
}

fn stop_monitor_for(label: &str) -> Option<String> {
    remove(MONITOR.with(|monitor| monitor.try_borrow_mut().ok()?.stop_for(label)))
}

fn remove(taken: Option<(String, Held)>) -> Option<String> {
    let (label, held) = taken?;
    HOLDING.store(false, Ordering::Relaxed);
    unsafe {
        if let Some(mouse) = held.mouse {
            NSEvent::removeMonitor(&mouse);
        }
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .removeObserver(AsRef::<AnyObject>::as_ref(&*held.activation));
    }
    Some(label)
}

fn defer_click_away(session: u64) {
    if let Some(app) = APP.get().cloned() {
        tauri::async_runtime::spawn(async move {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || click_away(&handle, session));
        });
    }
}

pub(crate) fn release_keyboard() {
    let session = MONITOR_SESSION.load(Ordering::Relaxed);
    if HOLDING.load(Ordering::Relaxed)
        && let Some(app) = APP.get()
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || click_away(&handle, session));
    }
}

fn start_monitor(label: &str) {
    stop_monitor();
    let session = MONITOR_SESSION.fetch_add(1, Ordering::Relaxed) + 1;
    let handler = RcBlock::new(move |_event: NonNull<NSEvent>| defer_click_away(session));
    let activated =
        RcBlock::new(move |_notification: NonNull<NSNotification>| defer_click_away(session));
    let mask =
        NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
    let mouse = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &handler);
    let activation = unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
                None,
                &activated,
            )
    };
    HOLDING.store(true, Ordering::Relaxed);
    MONITOR.with_borrow_mut(|monitor| monitor.start(label.to_owned(), Held { mouse, activation }));
}

fn click_away(app: &AppHandle, session: u64) {
    if MONITOR_SESSION.load(Ordering::Relaxed) == session
        && let Some(label) = stop_monitor()
    {
        end_interaction(app, &label, true);
    }
}

define_class!(
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NimbleWorkspaceBarPanel"]
    struct BarPanel;

    impl BarPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            KEYABLE.load(Ordering::Relaxed)
        }

        #[unsafe(method(resignKeyWindow))]
        fn resign_key_window(&self) {
            let _: () = unsafe { objc2::msg_send![super(self), resignKeyWindow] };
            KEYABLE.store(false, Ordering::Relaxed);
            announce_resigned(self);
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }

        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain_frame_rect(&self, frame: NSRect, _screen: Option<&NSScreen>) -> NSRect {
            frame
        }
    }
);

fn announce_resigned(panel: &BarPanel) {
    let address = std::ptr::from_ref(panel).addr();
    let label = LABELS.with(|labels| Some(labels.try_borrow().ok()?.get(address)?.to_owned()));
    if let Some(label) = label {
        if stop_monitor_for(&label).is_some()
            && let Some(app) = APP.get().cloned()
        {
            tauri::async_runtime::spawn(async move {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let key_again = handle
                        .get_webview_window(&label)
                        .as_ref()
                        .and_then(native)
                        .is_some_and(NSWindow::isKeyWindow);
                    if !key_again {
                        shrink_detail(&handle, &label, true);
                        send_resigned(label);
                    }
                });
            });
        } else {
            send_resigned(label);
        }
    }
}

fn send_resigned(label: String) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let _ = app.emit_to(label, super::RESIGNED_EVENT, ());
    });
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = AnyThread]
    #[ivars = AppHandle]
    #[name = "NimbleWorkspaceBarObserver"]
    struct Observer;

    impl Observer {
        #[unsafe(method(barFrontAppChanged:))]
        fn front_app_changed(&self, _notification: &NSNotification) {
            let app = self.ivars().clone();
            let _ = self
                .ivars()
                .run_on_main_thread(move || update_front_app(&app));
        }

        #[unsafe(method(barDisplayChanged:))]
        fn display_changed(&self, notification: &NSNotification) {
            let name = notification.name();
            let asleep = unsafe {
                if name.isEqualToString(NSWorkspaceScreensDidSleepNotification) {
                    Some(true)
                } else if name.isEqualToString(NSWorkspaceScreensDidWakeNotification) {
                    Some(false)
                } else {
                    None
                }
            };
            let app = self.ivars().clone();
            let _ = self.ivars().run_on_main_thread(move || {
                if let Some(asleep) = asleep {
                    DESKTOP.with_borrow_mut(|desktop| desktop.asleep = asleep);
                }
                if DESKTOP.with_borrow(|desktop| desktop.enabled)
                    && let Some(mtm) = MainThreadMarker::new()
                {
                    reconcile(&app, mtm);
                }
            });
        }
    }
);

pub(super) fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    system::start(app);
    ai_usage::start(app);
    observe(app);
    let first = app.clone();
    let _ = app.run_on_main_thread(move || update_front_app(&first));
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::bar::bar_presets::touches_bar(payload["file"].as_str()) {
            apply(&handle);
        }
    });
    apply(app);
}

fn observe(app: &AppHandle) {
    let observer = Observer::alloc().set_ivars(app.clone());
    let observer: Retained<Observer> = unsafe { objc2::msg_send![super(observer), init] };
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    let app = NSNotificationCenter::defaultCenter();
    unsafe {
        for name in [
            NSWorkspaceActiveSpaceDidChangeNotification,
            NSWorkspaceScreensDidSleepNotification,
            NSWorkspaceScreensDidWakeNotification,
        ] {
            workspace.addObserver_selector_name_object(
                &observer,
                sel!(barDisplayChanged:),
                Some(name),
                None,
            );
        }
        app.addObserver_selector_name_object(
            &observer,
            sel!(barDisplayChanged:),
            Some(NSApplicationDidChangeScreenParametersNotification),
            None,
        );
        workspace.addObserver_selector_name_object(
            &observer,
            sel!(barFrontAppChanged:),
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
        );
        workspace.addObserver_selector_name_object(
            &observer,
            sel!(barFrontAppChanged:),
            Some(NSWorkspaceDidTerminateApplicationNotification),
            None,
        );
    }
    OBSERVER.with_borrow_mut(|slot| *slot = Some(observer));
}

fn update_front_app(app: &AppHandle) {
    let current = front_app::current_front_app();
    let state = app.state::<State>();
    let snapshots = {
        let mut registry = state.registry.lock().unwrap();
        let next = front_app::shown_after(
            &registry.front_app,
            current,
            std::process::id() as i32,
            front_app::is_running,
        );
        registry.set_front_app(next)
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

fn apply(app: &AppHandle) {
    let revision = app.state::<State>().request.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let saved = settings::load(&app);
        let ai_configured = ai_usage::configured(&app);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if handle.state::<State>().request.load(Ordering::Relaxed) != revision {
                return;
            }
            let changed = DESKTOP.with_borrow_mut(|desktop| {
                if desktop.enabled == saved.enabled
                    && desktop.settings == saved
                    && desktop.ai_configured == ai_configured
                {
                    return false;
                }
                if desktop.enabled != saved.enabled {
                    desktop.closed.clear();
                }
                desktop.enabled = saved.enabled;
                desktop.settings = saved;
                desktop.ai_configured = ai_configured;
                true
            });
            if changed && let Some(mtm) = MainThreadMarker::new() {
                reconcile(&handle, mtm);
            }
        });
    });
}

fn screens(app: &AppHandle, saved: &BarSettings, ai_configured: bool) -> Vec<Screen> {
    screens::bars(
        &mut AppKit { app },
        saved,
        ai_configured,
        super::window_sides,
    )
}

fn display_areas(mtm: MainThreadMarker) -> (Vec<DisplayArea>, f64) {
    let screens = NSScreen::screens(mtm);
    let Some(primary) = screens.firstObject() else {
        return (Vec::new(), 0.0);
    };
    let desktop_top = primary.frame().size.height;
    let areas = screens
        .iter()
        .enumerate()
        .filter_map(|(index, screen)| {
            let id = crate::workspace::display_uuid(crate::workspace::screen_number(&screen)?)?;
            let notch_height = if objc2::available!(macos = 12.0) {
                screen.safeAreaInsets().top
            } else {
                0.0
            };
            let (notch_left, notch_right) = if notch_height > 0.0 {
                (
                    screen.auxiliaryTopLeftArea().size.width,
                    screen.auxiliaryTopRightArea().size.width,
                )
            } else {
                (0.0, 0.0)
            };
            let full_screen = super::spaces::is_full_screen(&id);
            Some(DisplayArea {
                id,
                name: screen.localizedName().to_string(),
                full: to_frame(screen.frame()),
                visible: to_frame(screen.visibleFrame()),
                notch_height,
                notch_left,
                notch_right,
                primary: index == 0,
                full_screen,
                built_in: core_graphics::display::CGDisplay::new(crate::workspace::screen_number(
                    &screen,
                )?)
                .is_builtin(),
            })
        })
        .collect();
    (areas, desktop_top)
}

pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let handle = app.clone();
    let sent = app.run_on_main_thread(move || {
        if MainThreadMarker::new().is_some() {
            let found = screens(&handle, &BarSettings::default(), false)
                .into_iter()
                .filter(|screen| {
                    screen.display.layout != Layout::NotchTab.name() && screen.display.bar == 0
                })
                .map(|screen| {
                    (
                        screen.display.id,
                        screen.name,
                        screen.display.notch_height > 0.0,
                    )
                })
                .collect();
            let _ = sender.send(found);
        }
    });
    if sent.is_err() {
        return Vec::new();
    }
    receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap_or_default()
}

pub(super) fn desk(app: &AppHandle) -> Option<super::registry::Desk> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            let _ = sender.send(display_areas(mtm));
        }
    })
    .ok()?;
    let (areas, desktop_top) = receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .ok()?;
    Some(super::registry::Desk {
        areas,
        desktop_top,
        top_only: false,
    })
}

pub(super) fn redraw(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            reconcile(&handle, mtm);
        }
    });
}

// The marker proves this runs on the main thread, where AppKit lives.
fn reconcile(app: &AppHandle, _main_thread: MainThreadMarker) {
    let (enabled, saved, ai_configured, asleep, closed, mut previous, mut parked) = DESKTOP
        .with_borrow_mut(|desktop| {
            (
                desktop.enabled,
                desktop.settings.clone(),
                desktop.ai_configured,
                desktop.asleep,
                desktop.closed.clone(),
                std::mem::take(&mut desktop.panels),
                std::mem::take(&mut desktop.parked),
            )
        });

    let mut backend = AppKit { app };
    let mut next = BTreeMap::new();
    let mut displays = Vec::new();
    let mut empty_tabs = BTreeSet::new();
    if enabled {
        for Screen {
            display,
            full,
            frame,
            visible,
            wing_limit,
            reservation,
            full_screen,
            ..
        } in screens(app, &saved, ai_configured)
        {
            let (frame, visible) = (to_rect(frame), to_rect(visible));
            let label = label_for(&display);
            if closed.contains(&label) {
                continue;
            }
            let shown = !asleep && !full_screen;
            let (panel_state, previous_state) = {
                let state = app.state::<State>();
                let mut registry = state.registry.lock().unwrap();
                if display.layout == Layout::NotchTab.name()
                    && !registry.workspaces.has_content(&display)
                {
                    empty_tabs.insert(label);
                    continue;
                }
                let prior = registry.panels.get(&label);
                let wing = wing_limit.and_then(|_| {
                    let existing = prior.and_then(|panel| panel.wing);
                    if !shown || prior.is_some_and(|panel| panel.shown) && existing.is_some() {
                        existing
                    } else {
                        Some(Presentation {
                            id: WING_PRESENTATION.fetch_add(1, Ordering::Relaxed) + 1,
                            appeared: false,
                        })
                    }
                });
                let panel_state = PanelState {
                    display,
                    shown,
                    reservation,
                    wing,
                };
                let previous = registry.panels.insert(label.clone(), panel_state.clone());
                (panel_state, previous)
            };
            let changed = previous_state.as_ref() != Some(&panel_state);
            let mut reused = false;
            let panel = previous
                .remove(&label)
                .or_else(|| parked.remove(&label).inspect(|_| reused = true))
                .or_else(|| backend.create(&label));
            let Some(mut panel) = panel else {
                remove_panel_state(app, &label);
                continue;
            };
            if wing_limit.is_none() {
                panel.wing_width = None;
                if shown {
                    panel.appearance = None;
                }
            }
            let fitted = wing_limit.map_or(frame, |limit| {
                to_rect(layout::fit_wing(limit, panel.wing_width.unwrap_or(1.0)))
            });
            let geometry_changed = panel.closed_frame != Some(fitted)
                || panel.visible_frame != Some(visible)
                || panel.wing_limit != wing_limit;
            let detail_closed = (changed || geometry_changed) && forget_detail(app, &label);
            if detail_closed {
                panel.island = None;
            }
            if detail_closed && shown {
                backend.stop_click_away(&label);
                give_back(app, &label);
            }
            panel.closed_frame = Some(fitted);
            panel.visible_frame = Some(visible);
            panel.steady = Layout::from_name(panel_state.display.layout).and_then(|layout| {
                let room = Room::of(&panel_state.display);
                placement::steady_frame(to_frame(fitted), to_frame(visible), room)
                    .map(|frame| (to_rect(frame), layout))
            });
            panel.wing_limit = wing_limit;
            panel.shadow_room = if panel_state.display.layout == Layout::Capsules.name() {
                layout::SHADOW_BELOW
            } else {
                0.0
            };
            if shown {
                let layout = Layout::from_name(panel_state.display.layout).unwrap_or(Layout::Full);
                let target = if !changed && !geometry_changed {
                    panel
                        .frame
                        .unwrap_or_else(|| resting_frame(&panel, layout).unwrap_or(fitted))
                } else {
                    resting_frame(&panel, layout).unwrap_or(fitted)
                };
                window::show_or_hide(&mut backend, &mut panel, true, to_frame(target), false);
            } else {
                window::show_or_hide(&mut backend, &mut panel, false, to_frame(fitted), !asleep);
            }
            if shown && display_label_is_bar(&label) {
                displays.push((label.clone(), full));
            }
            panel_state.notify_after_reconcile(
                previous_state.as_ref(),
                reused,
                geometry_changed,
                detail_closed,
                || emit_snapshot(app, &label),
                || {
                    system::send_current(app, &label);
                    ai_usage::send_current(app, &label);
                },
            );
            panel_state.catch_up_device(previous_state.as_ref(), reused, || {
                device::send_current(app, &label)
            });
            next.insert(label, panel);
        }
    }
    let now = Instant::now();
    for (label, mut panel) in previous {
        if forget_detail(app, &label) {
            emit_snapshot(app, &label);
        }
        remove_panel_state(app, &label);
        backend.hide(&mut panel, !enabled);
        let _ = app.emit_to(&label, PARKED, ());
        if label.ends_with("-tab") && !empty_tabs.contains(&label) && backend.destroy(&panel) {
            super::glass::forget(&label);
            LABELS.with_borrow_mut(|labels| labels.forget(&label));
            continue;
        }
        panel.bench_expanded = false;
        panel.notice_expanded = false;
        parked.insert(label, panel, now);
    }
    DESKTOP.with_borrow_mut(|desktop| {
        desktop.panels = next;
        desktop.parked = parked;
    });
    reap_parked(app);
    MENU_BAR_HIDES.set(settings::menu_bar_auto_hide());
    let shadow_rooms = DESKTOP.with_borrow(|desktop| {
        desktop
            .panels
            .values()
            .any(|panel| (panel.shadow_room > 0.0 || !panel.parts.is_empty()) && panel.shown)
    });
    POINTER_WANTED.set(!displays.is_empty() || shadow_rooms);
    refresh_pointer_watch();
    DISPLAYS.replace(displays);
    set_levels();
    update_reservations(app);
    // A steady window shown again under a still pointer must let clicks
    // beside its row through before the pointer next moves.
    recheck_clicks();
}

fn to_rect(frame: Frame) -> NSRect {
    NSRect::new(
        NSPoint::new(frame.x, frame.y),
        NSSize::new(frame.width, frame.height),
    )
}

fn to_frame(rect: NSRect) -> Frame {
    Frame {
        x: rect.origin.x,
        y: rect.origin.y,
        width: rect.size.width,
        height: rect.size.height,
    }
}

fn refresh_pointer_watch() {
    let notice = DESKTOP.with(|desktop| {
        desktop.try_borrow().is_ok_and(|desktop| {
            desktop.panels.values().any(|panel| {
                (panel.notice_expanded || panel.island.is_some() || panel.steady.is_some())
                    && panel.shown
            })
        })
    });
    let watch = POINTER_WANTED.get() || HOVER.with_borrow(Option::is_some) || notice;
    if let Some(app) = APP.get() {
        AppKit { app }.watch_pointer(watch);
    }
}

fn watch_pointer(watch: bool) {
    let watching = POINTER.with_borrow(Option::is_some);
    if watch == watching {
        return;
    }
    if !watch {
        if let Some(pointer) = POINTER.take() {
            for monitor in [pointer.global, pointer.local].into_iter().flatten() {
                unsafe { NSEvent::removeMonitor(&monitor) };
            }
        }
        ASIDE.replace(None);
        return;
    }
    let mask = NSEventMask::MouseMoved
        | NSEventMask::LeftMouseDragged
        | NSEventMask::RightMouseDragged
        | NSEventMask::OtherMouseDragged;
    let global = RcBlock::new(|_event: NonNull<NSEvent>| pointer_moved());
    let local = RcBlock::new(|event: NonNull<NSEvent>| {
        pointer_moved();
        event.as_ptr()
    });
    let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
    let local = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
    POINTER.replace(Some(Pointer { global, local }));
}

fn pointer_moved() {
    let location = NSEvent::mouseLocation();
    pass_clicks_below_row((location.x, location.y));
    watch_hover_panel((location.x, location.y));
    report_pointer((location.x, location.y));
    if !MENU_BAR_HIDES.get() {
        return;
    }
    let Some(next) = DISPLAYS.with(|displays| {
        let displays = displays.try_borrow().ok()?;
        let current = ASIDE.with_borrow(Clone::clone);
        let next = edge::aside(
            current.as_deref(),
            (location.x, location.y),
            displays
                .iter()
                .map(|(label, frame)| (label.as_str(), *frame)),
        )
        .map(str::to_owned);
        (next != current).then_some(next)
    }) else {
        return;
    };
    if let Some(current) = ASIDE.with_borrow(Clone::clone)
        && next.as_deref() != Some(current.as_str())
        && menu_bar_still_showing(&current)
    {
        recheck_aside();
        return;
    }
    ASIDE.replace(next);
    set_levels();
}

fn menu_bar_still_showing(label: &str) -> bool {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::display::CGDisplay;
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer,
        kCGWindowListOptionOnScreenOnly, kCGWindowOwnerName,
    };
    let Some(display) = DISPLAYS.with(|displays| {
        displays
            .try_borrow()
            .ok()?
            .iter()
            .find(|(owner, _)| owner == label)
            .map(|(_, frame)| *frame)
    }) else {
        return false;
    };
    let Some(list) = copy_window_info(kCGWindowListOptionOnScreenOnly, kCGNullWindowID) else {
        return false;
    };
    let (owner_key, layer_key, bounds_key) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerName),
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowBounds),
        )
    };
    let number = |dictionary: &CFDictionary<CFString, CFType>, key: &str| {
        dictionary
            .find(CFString::new(key))
            .and_then(|value| value.downcast::<CFNumber>())
            .and_then(|value| value.to_f64())
    };
    let mut menu_bars = Vec::new();
    for item in list.get_all_values() {
        if item.is_null() {
            continue;
        }
        let info: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(item.cast()) };
        let owner = info
            .find(&owner_key)
            .and_then(|value| value.downcast::<CFString>())
            .map(|value| value.to_string());
        let layer = info
            .find(&layer_key)
            .and_then(|value| value.downcast::<CFNumber>())
            .and_then(|value| value.to_i64());
        if owner.as_deref() != Some("Window Server") || layer != Some(24) {
            continue;
        }
        let Some(bounds) = info
            .find(&bounds_key)
            .and_then(|value| value.downcast::<CFDictionary>())
        else {
            continue;
        };
        let bounds: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(bounds.as_concrete_TypeRef()) };
        if let (Some(x), Some(y), Some(width), Some(height)) = (
            number(&bounds, "X"),
            number(&bounds, "Y"),
            number(&bounds, "Width"),
            number(&bounds, "Height"),
        ) {
            menu_bars.push(Frame {
                x,
                y,
                width,
                height,
            });
        }
    }
    edge::menu_bar_showing(&menu_bars, display, CGDisplay::main().bounds().size.height)
}

fn recheck_aside() {
    static QUEUED: AtomicBool = AtomicBool::new(false);
    if QUEUED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        QUEUED.store(false, Ordering::Relaxed);
        return;
    };
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let _ = app.run_on_main_thread(|| {
            QUEUED.store(false, Ordering::Relaxed);
            pointer_moved();
        });
    });
}

fn watch_hover_panel(pointer: (f64, f64)) {
    let Some((label, was_inside)) = HOVER.with(|hover| hover.try_borrow().ok()?.clone()) else {
        return;
    };
    let frame = DESKTOP.with(|desktop| {
        let desktop = desktop.try_borrow().ok()?;
        Some(native(&desktop.panels.get(&label)?.window)?.frame())
    });
    let Some(frame) = frame else {
        return;
    };
    let inside = layout::contains(to_frame(frame), pointer);
    if inside == was_inside {
        return;
    }
    HOVER.with(|hover| {
        if let Ok(mut hover) = hover.try_borrow_mut()
            && let Some((_, last)) = hover.as_mut()
        {
            *last = inside;
        }
    });
    if !inside && let Some(app) = APP.get() {
        let _ = app.emit_to(label.as_str(), POINTER_LEFT, ());
    }
}

/// WebKit sends pointer moves only to the key window, and the bar never
/// becomes key, so it would not know the pointer is over a capsule. The bar
/// under the pointer hears where it is; the one it left hears that it left.
/// While a button is held, as when a window is dragged across the bar, the
/// pointer counts as over no bar, so no panel opens mid-drag.
fn report_pointer(pointer: (f64, f64)) {
    let Some(app) = APP.get() else {
        return;
    };
    let dragging = NSEvent::pressedMouseButtons() != 0;
    let under = (!dragging)
        .then(|| {
            DESKTOP.with(|desktop| {
                let desktop = desktop.try_borrow().ok()?;
                desktop.panels.iter().find_map(|(label, panel)| {
                    if !panel.shown || panel.fold.pending() {
                        return None;
                    }
                    let frame = native(&panel.window)?.frame();
                    // A steady window at rest hears the pointer only over its row.
                    if panel.island.is_none() && beside_island(panel, frame, pointer) {
                        return None;
                    }
                    layout::inside(to_frame(frame), pointer).map(|at| (label.clone(), at))
                })
            })
        })
        .flatten();
    let before = UNDER_POINTER.replace(under.as_ref().map(|(label, _)| label.clone()));
    if let Some(left) = before.filter(|label| under.as_ref().is_none_or(|(now, _)| now != label)) {
        let _ = app.emit_to(left.as_str(), POINTER_LEFT, ());
    }
    if let Some((label, at)) = under {
        let _ = app.emit_to(label.as_str(), POINTER_AT, at);
    }
}

fn pass_clicks_below_row(pointer: (f64, f64)) {
    let Some(app) = APP.get() else {
        return;
    };
    let mut backend = AppKit { app };
    DESKTOP.with(|desktop| {
        let Ok(desktop) = desktop.try_borrow() else {
            return;
        };
        for panel in desktop.panels.values() {
            if (panel.shadow_room <= 0.0
                && !panel.notice_expanded
                && panel.parts.is_empty()
                && panel.island.is_none()
                && panel.steady.is_none())
                || !panel.shown
                || panel.fold.pending()
            {
                continue;
            }
            let Some(window) = native(&panel.window) else {
                continue;
            };
            let frame = window.frame();
            let resting = panel.closed_frame == Some(frame);
            let pass = room_below_row(panel, frame)
                .is_some_and(|room| layout::in_shadow_room(to_frame(frame), room, pointer))
                || (resting && layout::beside_parts(to_frame(frame), &panel.parts, pointer))
                || (!resting && beside_island(panel, frame, pointer));
            backend.set_click_through(panel, pass);
        }
    });
}

fn beside_island(panel: &Panel, frame: NSRect, pointer: (f64, f64)) -> bool {
    let Some(closed) = panel.closed_frame else {
        return false;
    };
    // A steady window at rest has no island; only its row takes clicks.
    let resting = panel
        .steady
        .filter(|&(steady, _)| panel.island.is_none() && steady == frame);
    let layout = match (panel.island.as_ref(), resting) {
        (Some(island), _) => island.layout,
        (None, Some((_, layout))) => layout,
        (None, None) => return false,
    };
    let Some((x, y)) = layout::inside(to_frame(frame), pointer) else {
        return false;
    };
    #[allow(clippy::cast_possible_truncation)]
    let px = |value: f64| value.round() as i32;
    let local = |rect: NSRect| ScreenRect {
        left: 0,
        top: 0,
        right: px(rect.size.width),
        bottom: px(rect.size.height),
    };
    let hits = match panel.island.as_ref() {
        Some(island) if !island.closing => appbar::island_open_hits(
            layout,
            local(frame),
            local(closed),
            1.0,
            &island.detail,
            &panel.parts,
            island.drawn.as_ref(),
        ),
        _ => appbar::island_hits(layout, local(frame), local(closed), 1.0, &panel.parts, &[]),
    };
    !appbar::inside_hits((px(x.floor()), px(y.floor())), &hits)
}

fn recheck_clicks() {
    let location = NSEvent::mouseLocation();
    pass_clicks_below_row((location.x, location.y));
}

fn set_levels() {
    let aside = ASIDE.with_borrow(Clone::clone);
    let above = MENU_BAR_HIDES.get();
    let Some(app) = APP.get() else {
        return;
    };
    DESKTOP.with(|desktop| {
        let Ok(desktop) = desktop.try_borrow() else {
            return;
        };
        window::apply_levels(
            &mut AppKit { app },
            desktop
                .panels
                .iter()
                .map(|(label, panel)| (label.as_str(), panel)),
            above,
            aside.as_deref(),
        );
    });
}

/// The macOS bar backend: each bar is a non-activating AppKit panel.
struct AppKit<'a> {
    app: &'a AppHandle,
}

impl BarWindows for AppKit<'_> {
    type Window = Panel;

    fn displays(&mut self) -> (Vec<DisplayArea>, f64) {
        MainThreadMarker::new().map_or_else(|| (Vec::new(), 0.0), display_areas)
    }

    fn create(&mut self, label: &str) -> Option<Panel> {
        create_panel(self.app, label)
    }

    fn place(&mut self, panel: &mut Panel, frame: Frame) {
        update_panel(panel, to_rect(frame));
    }

    fn hide(&mut self, panel: &mut Panel, animate: bool) {
        hide(self.app, panel, animate);
    }

    fn destroy(&mut self, panel: &Panel) -> bool {
        destroy_panel(panel)
    }

    fn set_level(&mut self, panel: &Panel, level: window::Level) {
        let level = match level {
            window::Level::AboveMenuBar => ABOVE_MENU_BAR,
            window::Level::UnderMenuBar => UNDER_MENU_BAR,
        };
        if let Some(window) = native(&panel.window)
            && window.level() != level
        {
            window.setLevel(level);
        }
    }

    fn take_keyboard(&mut self, panel: &Panel) -> bool {
        let Some(window) = native(&panel.window) else {
            return false;
        };
        KEYABLE.store(true, Ordering::Relaxed);
        window.makeKeyWindow();
        KEYABLE.store(false, Ordering::Relaxed);
        true
    }

    fn watch_pointer(&mut self, watch: bool) {
        watch_pointer(watch);
    }

    fn watch_click_away(&mut self, label: &str) {
        start_monitor(label);
    }

    fn stop_click_away(&mut self, label: &str) -> bool {
        stop_monitor_for(label).is_some()
    }

    fn set_click_through(&mut self, panel: &Panel, through: bool) {
        if let Some(window) = native(&panel.window)
            && window.ignoresMouseEvents() != through
        {
            window.setIgnoresMouseEvents(through);
        }
    }
}

fn can_destroy(panel: &Panel) -> bool {
    panel.original_class.is_some() && native(&panel.window).is_some()
}

fn destroy_panel(panel: &Panel) -> bool {
    let (Some(window), Some(original)) = (native(&panel.window), panel.original_class) else {
        return false;
    };
    window.orderOut(None);
    window.setIgnoresMouseEvents(false);
    window.setStyleMask(window.styleMask() & !NSWindowStyleMask::NonactivatingPanel);
    let object: &AnyObject = window.as_ref();
    unsafe { objc2::ffi::object_setClass(std::ptr::from_ref(object).cast_mut(), original) };
    let _ = panel.window.destroy();
    true
}

fn create_panel(app: &AppHandle, label: &str) -> Option<Panel> {
    let window =
        WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html?window=bar".into()))
            .title("Workspace bar")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .focused(false)
            .accept_first_mouse(true)
            .visible(false)
            .build()
            .ok()?;
    let original_class = native(&window).map(|native| {
        let object: &AnyObject = native.as_ref();
        object.class()
    });
    if let Some(native) = native(&window)
        && convert(native)
    {
        let address = std::ptr::from_ref(native).addr();
        LABELS.with_borrow_mut(|labels| labels.remember(address, label));
        return Some(Panel {
            window,
            frame: None,
            closed_frame: None,
            visible_frame: None,
            wing_limit: None,
            wing_width: None,
            appearance: None,
            fold: Fold::default(),
            shown: false,
            shadow_room: 0.0,
            parts: Vec::new(),
            island: None,
            steady: None,
            bench_expanded: false,
            notice_expanded: false,
            original_class,
        });
    }
    remove_panel_state(app, label);
    let _ = window.destroy();
    None
}

fn hide(app: &AppHandle, panel: &mut Panel, animate: bool) {
    if !panel.shown || animate && panel.fold.pending() {
        return;
    }
    KEYABLE.store(false, Ordering::Relaxed);
    let label = panel.window.label().to_owned();
    stop_monitor_for(&label);
    send_resigned(label.clone());
    let appearance = panel.appearance.take();
    if let Some(window) = native(&panel.window)
        && let Some(id) = appearance.filter(|_| animate)
        && app.emit_to(&label, WING_FOLD, id).is_ok()
    {
        window.setIgnoresMouseEvents(true);
        let timeout = panel.fold.start(id);
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(timeout);
            let _ = app.run_on_main_thread(move || finish_fold(&label, id));
        });
    } else {
        panel.fold.cancel();
        order_out(panel);
    }
}

fn finish_fold(label: &str, id: u64) {
    let parked_folded = DESKTOP.with_borrow_mut(|desktop| {
        let in_parked = desktop.parked.contains_key(label);
        if let Some(panel) = desktop
            .panels
            .get_mut(label)
            .or_else(|| desktop.parked.get_mut(label))
            && panel.fold.finish(id)
        {
            order_out(panel);
            return in_parked;
        }
        false
    });
    if parked_folded && let Some(app) = APP.get() {
        reap_parked(app);
    }
}

fn order_out(panel: &mut Panel) {
    if let Some(window) = native(&panel.window) {
        window.orderOut(None);
        window.setIgnoresMouseEvents(false);
    }
    panel.shown = false;
    panel.frame = None;
}

pub(super) fn wing_update(
    app: &AppHandle,
    label: &str,
    id: u64,
    width: Option<f64>,
) -> Result<(), String> {
    if width.is_some_and(|width| !width.is_finite() || width <= 0.0) {
        return Err("The Workspace bar width must be positive.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| match width {
        Some(width) => measure_wing(&handle, &label, id, width),
        None => finish_fold(&label, id),
    })
}

fn measure_wing(app: &AppHandle, label: &str, id: u64, width: f64) {
    let state = app.state::<State>();
    let detail_open = {
        let registry = state.registry.lock().unwrap();
        let current = registry
            .panels
            .get(label)
            .is_some_and(|panel| panel.shown && panel.wing.is_some_and(|wing| wing.id == id));
        if !current {
            return;
        }
        registry.details.get(label).is_some()
    };
    let appeared = DESKTOP.with_borrow_mut(|desktop| {
        let panel = desktop.panels.get_mut(label)?;
        let limit = panel.wing_limit?;
        let frame = to_rect(layout::fit_wing(limit, width));
        panel.wing_width = Some(frame.size.width);
        panel.closed_frame = Some(frame);
        if !detail_open {
            let target = resting_frame(panel, Layout::CentreWing).unwrap_or(frame);
            update_panel(panel, target);
        }
        (panel.appearance.replace(id) != Some(id)).then_some(())
    });
    if appeared.is_some() {
        if let Some(wing) = state
            .registry
            .lock()
            .unwrap()
            .panels
            .get_mut(label)
            .and_then(|panel| panel.wing.as_mut())
        {
            wing.appeared = true;
        }
        emit_snapshot(app, label);
    }
}

fn native(window: &WebviewWindow) -> Option<&NSWindow> {
    let ptr = window.ns_window().ok()?;
    unsafe { ptr.cast::<NSWindow>().as_ref() }
}

fn convert(window: &NSWindow) -> bool {
    let object: &AnyObject = window.as_ref();
    if !crate::leader::panel::swappable(object.class(), BarPanel::class(), NSWindow::class()) {
        return false;
    }
    unsafe {
        objc2::ffi::object_setClass(std::ptr::from_ref(object).cast_mut(), BarPanel::class())
    };
    crate::leader::panel::keep_app_inactive(window);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Transient
            | NSWindowCollectionBehavior::IgnoresCycle
            | NSWindowCollectionBehavior::FullScreenNone,
    );
    window.setLevel(UNDER_MENU_BAR);
    window.setHidesOnDeactivate(false);
    true
}

fn update_panel(panel: &mut Panel, frame: NSRect) {
    let Some(window) = native(&panel.window) else {
        return;
    };
    if panel.fold.cancel() {
        window.setIgnoresMouseEvents(false);
    }
    if frame_stale(panel.frame, window.frame(), frame) {
        window.setFrame_display(frame, true);
        panel.frame = Some(frame);
        if window.ignoresMouseEvents() {
            window.setIgnoresMouseEvents(false);
        }
    }
    if !panel.shown {
        window.orderFrontRegardless();
        panel.shown = true;
    }
}

fn frame_stale(applied: Option<NSRect>, actual: NSRect, target: NSRect) -> bool {
    applied != Some(target) || actual != target
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Result<T, String> {
    if let Some(mtm) = MainThreadMarker::new() {
        return Ok(work(mtm));
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            let _ = sender.send(work(mtm));
        }
    })
    .map_err(|error| error.to_string())?;
    receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| "The Workspace bar did not answer.".to_owned())
}

pub(super) fn focus(app: &AppHandle, start: Option<&'static str>) -> Result<(), String> {
    let handle = app.clone();
    let target = on_main(app, move |mtm| {
        let wanted = NSScreen::mainScreen(mtm)
            .and_then(|screen| crate::workspace::screen_number(&screen))
            .and_then(crate::workspace::display_uuid);
        let target = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .keyboard_target(wanted.as_deref(), start)?;
        take_keyboard(target)
    })?;
    let label = target.ok_or("No Workspace bar is showing.")?;
    app.emit_to(label, super::FOCUS_EVENT, start)
        .map_err(|error| error.to_string())
}

fn take_keyboard(target: String) -> Option<String> {
    let app = APP.get()?;
    DESKTOP.with_borrow(|desktop| {
        let panel = desktop.panels.get(&target)?;
        let mut backend = AppKit { app };
        if !backend.take_keyboard(panel) {
            return None;
        }
        backend.watch_click_away(&target);
        Some(target)
    })
}

pub(super) fn pass_keyboard(app: &AppHandle, from: &str, forward: bool) -> Result<bool, String> {
    let Some(to) = keyboard_sibling(from) else {
        return Ok(false);
    };
    let handle = app.clone();
    let from = from.to_owned();
    let passed = on_main(app, move |_| {
        let holds = MONITOR.with_borrow(|monitor| {
            monitor
                .active
                .as_ref()
                .is_some_and(|(owner, _)| *owner == from)
        });
        let shown = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .panels
            .get(&to)
            .is_some_and(PanelState::interactive);
        (holds && shown).then(|| take_keyboard(to)).flatten()
    })?;
    let Some(label) = passed else {
        return Ok(false);
    };
    app.emit_to(label, super::FOCUS_EVENT, pass_start(forward))
        .map_err(|error| error.to_string())?;
    Ok(true)
}

pub(super) fn release(app: &AppHandle, label: &str) {
    let label = label.to_owned();
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        stop_monitor_for(&label);
        end_interaction(&handle, &label, true);
    });
}

fn give_back(app: &AppHandle, label: &str) {
    KEYABLE.store(false, Ordering::Relaxed);
    let window = app.get_webview_window(label);
    if let Some(native) = window.as_ref().and_then(native)
        && native.isKeyWindow()
    {
        native.orderOut(None);
        native.orderFrontRegardless();
    }
    send_resigned(label.to_owned());
}

pub(super) fn is_detail_open(app: &AppHandle, id: PanelId) -> bool {
    app.try_state::<State>()
        .is_some_and(|state| state.registry.lock().unwrap().details.is_open(id))
}

pub(crate) fn open_sessions(app: &AppHandle, id: PanelId) -> Vec<(String, u64)> {
    let Some(state) = app.try_state::<State>() else {
        return Vec::new();
    };
    state.registry.lock().unwrap().details.sessions(id)
}

pub(super) fn open_detail(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| show_detail(&handle, &label, id, hover))?
}

fn show_detail(app: &AppHandle, label: &str, id: PanelId, hover: bool) -> Result<(), String> {
    let state = app.state::<State>();
    let (room, session, row_count, switching) = {
        let registry = state.registry.lock().unwrap();
        let panel = registry
            .panels
            .get(label)
            .filter(|panel| panel.interactive())
            .ok_or("This window has no visible Workspace bar.")?;
        if id == PanelId::Overview && !registry.workspaces.managing {
            return Err("Window management is off.".into());
        }
        super::opt_in::check_panel(&panel.display, id)?;
        let rows = registry
            .workspaces
            .rows
            .iter()
            .map(|row| row.display_id.as_deref())
            .collect::<BTreeSet<_>>()
            .len();
        (
            Room::of(&panel.display),
            registry.revision + 1,
            rows,
            registry.details.get(label).is_some(),
        )
    };

    if let Some(previous) = MONITOR
        .with_borrow(|monitor| monitor.active.as_ref().map(|(owner, _)| owner.clone()))
        .filter(|previous| previous != label)
    {
        stop_monitor_for(&previous);
        end_interaction(app, &previous, true);
    }

    let detail = DESKTOP
        .with_borrow_mut(|desktop| {
            let panel = desktop.panels.get_mut(label)?;
            let closed = panel.closed_frame?;
            let visible = panel.visible_frame?;
            let fitted = FITTED.with_borrow(|fitted| fitted.get(&id).copied());
            let (frame, detail) =
                detail_frame(closed, visible, room, id, session, row_count, fitted);
            let frame = match panel.frame {
                Some(current) if room.island && switching => switching_frame(current, frame),
                _ => frame,
            };
            let window = native(&panel.window)?;
            if !hover {
                KEYABLE.store(true, Ordering::Relaxed);
                window.makeKeyWindow();
                KEYABLE.store(false, Ordering::Relaxed);
                if !window.isKeyWindow() {
                    return None;
                }
            }
            update_panel(panel, frame);
            let drawn = panel.island.take().and_then(|island| island.drawn);
            panel.island = room.island.then(|| Island {
                layout: room.layout,
                detail: detail.clone(),
                drawn,
                closing: false,
            });
            Some(detail)
        })
        .ok_or("The Workspace bar could not take the keyboard.")?;
    HOVER.replace(hover.then(|| (label.to_owned(), true)));
    refresh_pointer_watch();

    commit_detail(&state.registry, label, detail, |label| {
        device::send_current(app, label)
    });
    refresh_system_detail(app);
    if id.is_system() {
        system::catch_up_panel(app, label);
    }
    if id == PanelId::AiUsage {
        ai_usage::catch_up_panel(app, label);
    }
    start_monitor(label);
    emit_snapshot(app, label);
    crate::manager::bar_changed();
    recheck_clicks();
    Ok(())
}

pub(super) fn fit_detail(
    app: &AppHandle,
    label: &str,
    session: u64,
    fit: Fit,
) -> Result<(), String> {
    if !fit.height.is_finite() {
        return Err("The panel height must be a number.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| fit_open_detail(&handle, &label, session, fit))?
}

fn fit_open_detail(app: &AppHandle, label: &str, session: u64, fit: Fit) -> Result<(), String> {
    let height = fit.height;
    let state = app.state::<State>();
    let (room, open, rows) = {
        let registry = state.registry.lock().unwrap();
        let Some(open) = registry.details.get_session(label, session).cloned() else {
            return Ok(());
        };
        let Some(panel) = registry.panels.get(label) else {
            return Ok(());
        };
        let rows = registry
            .workspaces
            .rows
            .iter()
            .map(|row| row.display_id.as_deref())
            .collect::<BTreeSet<_>>()
            .len();
        (Room::of(&panel.display), open, rows)
    };
    if !fresh_fit(label, session, fit.seq) {
        return Ok(());
    }
    FITTED.with_borrow_mut(|fitted| fitted.insert(open.id, height));
    let detail = DESKTOP.with_borrow_mut(|desktop| {
        let panel = desktop.panels.get_mut(label)?;
        let closed = panel.closed_frame?;
        let visible = panel.visible_frame?;
        let (frame, detail) = detail_frame(
            closed,
            visible,
            room,
            open.id,
            open.session,
            rows,
            Some(height),
        );
        // A fit changes the size only; the Overview keeps the cards it has.
        let detail = OpenPanel {
            overview: open.overview.clone(),
            ..detail
        };
        if room.island {
            let frame = to_rect(fitted_island_frame(
                panel.frame.map(to_frame),
                to_frame(frame),
                fit.phase,
            ));
            update_panel(panel, frame);
            if let Some(island) = panel.island.as_mut() {
                island.detail = detail.clone();
            }
        }
        if detail == open {
            return None;
        }
        if !room.island {
            update_panel(panel, frame);
        }
        Some(detail)
    });
    if let Some(detail) = detail {
        commit_detail(&state.registry, label, detail, |_| {});
        emit_snapshot(app, label);
    }
    recheck_clicks();
    Ok(())
}

fn detail_frame(
    closed: NSRect,
    visible: NSRect,
    room: impl Into<Room>,
    id: PanelId,
    session: u64,
    rows: usize,
    fit: Option<f64>,
) -> (NSRect, OpenPanel) {
    let (frame, panel) = placement::detail_frame(
        to_frame(closed),
        to_frame(visible),
        room,
        id,
        session,
        rows,
        fit,
    );
    (to_rect(frame), panel)
}

fn switching_frame(current: NSRect, next: NSRect) -> NSRect {
    to_rect(placement::switching_frame(
        to_frame(current),
        to_frame(next),
    ))
}

fn emit_snapshot(app: &AppHandle, label: &str) {
    let state = app.state::<State>();
    let snapshot = {
        let mut registry = state.registry.lock().unwrap();
        registry.revision += 1;
        registry
            .panels
            .get(label)
            .map(|panel| registry.snapshot(label, &panel.display))
    };
    if let Some(snapshot) = snapshot {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

fn refresh_system_detail(app: &AppHandle) {
    let open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .any_system();
    system::set_detail_open(app, open);
    super::registry::follow_opt_in(app);
}

fn forget_detail(app: &AppHandle, label: &str) -> bool {
    if HOVER.with_borrow(|hover| hover.as_ref().is_some_and(|(owner, _)| owner == label)) {
        HOVER.replace(None);
        refresh_pointer_watch();
    }
    let closed = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .close(label);
    if closed {
        refresh_system_detail(app);
    }
    closed
}

fn shrink_detail(app: &AppHandle, label: &str, after_the_page: bool) {
    if forget_detail(app, label) {
        let closing = after_the_page
            .then(|| {
                DESKTOP.with_borrow_mut(|desktop| {
                    let island = desktop.panels.get_mut(label)?.island.as_mut()?;
                    island.closing = true;
                    island.drawn = None;
                    Some(island.detail.session)
                })
            })
            .flatten();
        if let Some(session) = closing {
            let handle = app.clone();
            let owner = label.to_owned();
            std::thread::spawn(move || {
                std::thread::sleep(CLOSE_FALLBACK);
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || finish_closing(&app, &owner, session));
            });
            emit_snapshot(app, label);
            recheck_clicks();
            return;
        }
        let layout = app
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .panels
            .get(label)
            .and_then(|panel| Layout::from_name(panel.display.layout))
            .unwrap_or(Layout::Full);
        DESKTOP.with_borrow_mut(|desktop| {
            if let Some(panel) = desktop.panels.get_mut(label) {
                panel.island = None;
            }
            if let Some(panel) = desktop.panels.get_mut(label)
                && panel.shown
                && !panel.fold.pending()
                && let Some(frame) = resting_frame(panel, layout)
            {
                update_panel(panel, frame);
            }
        });
        emit_snapshot(app, label);
    }
}

pub(super) fn finish_close(app: &AppHandle, label: &str, session: u64) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| finish_closing(&handle, &label, session))
}

fn finish_closing(app: &AppHandle, label: &str, session: u64) {
    let (still_closed, layout) = {
        let state = app.state::<State>();
        let registry = state.registry.lock().unwrap();
        (
            registry.details.get(label).is_none(),
            registry
                .panels
                .get(label)
                .and_then(|panel| Layout::from_name(panel.display.layout))
                .unwrap_or(Layout::Full),
        )
    };
    DESKTOP.with_borrow_mut(|desktop| {
        let Some(panel) = desktop.panels.get_mut(label) else {
            return;
        };
        let closing = panel
            .island
            .as_ref()
            .is_some_and(|island| island.closing && island.detail.session == session);
        if !closing || !still_closed {
            return;
        }
        panel.island = None;
        if panel.shown
            && !panel.fold.pending()
            && let Some(frame) = resting_frame(panel, layout)
        {
            update_panel(panel, frame);
        }
    });
    recheck_clicks();
}

pub(super) fn expand(
    app: &AppHandle,
    label: &str,
    expansion: Expansion,
    expanded: bool,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| {
        let (layout, detail_open) = {
            let state = handle.state::<State>();
            let registry = state.registry.lock().unwrap();
            let Some(panel) = registry.panels.get(&label) else {
                return;
            };
            (
                Layout::from_name(panel.display.layout).unwrap_or(Layout::Full),
                registry.details.get(&label).is_some(),
            )
        };
        DESKTOP.with_borrow_mut(|desktop| {
            let Some(panel) = desktop.panels.get_mut(&label) else {
                return;
            };
            let current = match expansion {
                Expansion::Bench => &mut panel.bench_expanded,
                Expansion::Notice => &mut panel.notice_expanded,
            };
            if *current == expanded {
                return;
            }
            *current = expanded;
            if !detail_open
                && panel.shown
                && !panel.fold.pending()
                && let Some(frame) = resting_frame(panel, layout)
            {
                update_panel(panel, frame);
                if expansion == Expansion::Notice
                    && !expanded
                    && let Some(window) = native(&panel.window)
                {
                    window.setIgnoresMouseEvents(false);
                }
            }
        });
        if expansion == Expansion::Notice {
            refresh_pointer_watch();
            let location = NSEvent::mouseLocation();
            pass_clicks_below_row((location.x, location.y));
        }
    })
}

/// The page reports the parts of its bar it drew, so a click in the empty
/// row beside a pill or between islands reaches the window beneath. AppKit
/// has no input region, so the pointer watch lets the window ignore the
/// mouse while the pointer is beside them.
pub(super) fn place_parts(
    app: &AppHandle,
    label: &str,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    let label = label.to_owned();
    on_main(app, move |_| {
        let changed = DESKTOP.with_borrow_mut(|desktop| {
            let Some(panel) = desktop.panels.get_mut(&label) else {
                return false;
            };
            if panel.parts == parts {
                return false;
            }
            panel.parts = parts;
            if panel.parts.is_empty()
                && let Some(window) = native(&panel.window)
            {
                window.setIgnoresMouseEvents(false);
            }
            true
        });
        if !changed {
            return;
        }
        let wanted = DESKTOP.with_borrow(|desktop| {
            desktop
                .panels
                .values()
                .any(|panel| panel.shown && (panel.shadow_room > 0.0 || !panel.parts.is_empty()))
        });
        POINTER_WANTED.set(POINTER_WANTED.get() || wanted);
        refresh_pointer_watch();
        let location = NSEvent::mouseLocation();
        pass_clicks_below_row((location.x, location.y));
    })
}

pub(super) fn place_drawn(app: &AppHandle, label: &str, drawn: Drawn) -> Result<(), String> {
    let label = label.to_owned();
    on_main(app, move |_| {
        let placed = DESKTOP.with_borrow_mut(|desktop| {
            let Some(island) = desktop
                .panels
                .get_mut(&label)
                .and_then(|panel| panel.island.as_mut())
                .filter(|island| !island.closing && island.detail.session == drawn.session)
            else {
                return false;
            };
            island.drawn = Some(drawn);
            true
        });
        if placed {
            recheck_clicks();
        }
    })
}

pub(super) fn pointer_position(app: &AppHandle, label: &str) -> Result<(f64, f64), String> {
    let label = label.to_owned();
    on_main(app, move |_| {
        DESKTOP.with_borrow(|desktop| {
            let frame = native(&desktop.panels.get(&label)?.window)?.frame();
            let pointer = NSEvent::mouseLocation();
            Some((
                pointer.x - frame.origin.x,
                frame.origin.y + frame.size.height - pointer.y,
            ))
        })
    })?
    .ok_or_else(|| "This window has no Workspace bar.".to_owned())
}

fn end_interaction(app: &AppHandle, label: &str, after_the_page: bool) {
    shrink_detail(app, label, after_the_page);
    give_back(app, label);
}

pub(super) fn close_detail_command(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| {
        if snapshot(&handle, &label).is_none() {
            return Err("This window has no Workspace bar.".into());
        }
        stop_monitor_for(&label);
        end_interaction(&handle, &label, false);
        Ok(())
    })?
}

pub(super) fn snapshot(app: &AppHandle, label: &str) -> Option<Snapshot> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panel = registry.panels.get(label)?;
    Some(registry.snapshot(label, &panel.display))
}

#[cfg(feature = "desktop-tests")]
pub(super) fn probe_panels(app: &AppHandle) -> serde_json::Value {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panels: Vec<_> = registry
        .panels
        .iter()
        .map(|(label, panel)| {
            serde_json::json!({
                "label": label,
                "displayId": panel.display.id,
                "primary": panel.display.primary,
                "layout": panel.display.layout,
                "shown": panel.shown,
                "panel": registry.details.get(label).map(|detail| detail.id),
            })
        })
        .collect();
    serde_json::json!({
        "visible": super::registry::has_visible_panels(),
        "panels": panels,
    })
}

#[cfg(feature = "desktop-tests")]
pub(super) fn primary_label(app: &AppHandle) -> Option<String> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    registry
        .panels
        .iter()
        .find(|(_, panel)| panel.display.primary && panel.shown)
        .or_else(|| registry.panels.iter().find(|(_, panel)| panel.shown))
        .map(|(label, _)| label.clone())
}

fn remove_panel_state(app: &AppHandle, label: &str) -> bool {
    forget_detail(app, label);
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .panels
        .remove(label)
        .is_some()
}

pub(super) fn on_close(app: &AppHandle, label: &str) {
    if !label.starts_with("bar-") {
        return;
    }
    LABELS.with_borrow_mut(|labels| labels.forget(label));
    if remove_panel_state(app, label) {
        DESKTOP.with_borrow_mut(|desktop| {
            desktop.panels.remove(label);
            desktop.parked.remove(label);
            desktop.closed.insert(label.to_owned());
        });
        update_reservations(app);
    }
}

pub(super) fn close(app: &AppHandle, label: &str) {
    if !label.starts_with("bar-") {
        return;
    }
    let panel = DESKTOP.with_borrow_mut(|desktop| {
        desktop.closed.insert(label.to_owned());
        desktop.panels.remove(label)
    });
    if forget_detail(app, label) {
        emit_snapshot(app, label);
    }
    remove_panel_state(app, label);
    if let Some(mut panel) = panel {
        panel.bench_expanded = false;
        panel.notice_expanded = false;
        hide(app, &mut panel, true);
        let now = Instant::now();
        DESKTOP.with_borrow_mut(|desktop| desktop.parked.insert(label.to_owned(), panel, now));
        reap_parked(app);
    }
    update_reservations(app);
}

fn update_reservations(app: &AppHandle) {
    let state = app.state::<State>();
    let ((reservations, visible), ai_widget_visible) = {
        let registry = state.registry.lock().unwrap();
        (
            reservations(&registry.panels),
            registry.has_visible_ai_widget(),
        )
    };
    {
        let mut current = RESERVATIONS.write().unwrap();
        if *current != reservations {
            *current = reservations;
            crate::manager::window_settled();
        }
    }
    if super::registry::follow_visibility(app, visible, ai_widget_visible) {
        crate::manager::bar_changed();
    }
}

pub(super) fn reservation(id: &str) -> Option<Reservation> {
    RESERVATIONS.read().unwrap().get(id).copied()
}

pub(crate) fn publish(app: &AppHandle, workspaces: Workspaces) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if !workspaces.managing {
            for (label, _) in open_sessions(&handle, PanelId::Overview) {
                stop_monitor_for(&label);
                end_interaction(&handle, &label, true);
            }
        }
        let state = handle.state::<State>();
        let Some((tabs_changed, snapshots)) =
            state.registry.lock().unwrap().set_workspaces(workspaces)
        else {
            return;
        };
        for (label, snapshot) in snapshots {
            let _ = handle.emit_to(label, STATE_CHANGED, snapshot);
        }
        if tabs_changed && let Some(mtm) = MainThreadMarker::new() {
            reconcile(&handle, mtm);
        }
    });
}

pub(crate) fn showing_bench_progress(app: &AppHandle) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .showing_bench_progress()
}

pub(crate) fn publish_bench(app: &AppHandle, progress: BenchProgress) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let snapshots = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .set_bench(progress);
        for (label, snapshot) in snapshots {
            let _ = handle.emit_to(label, STATE_CHANGED, snapshot);
        }
    });
}

pub(crate) fn announce_layout(change: crate::tiling::LayoutChange) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let labels = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .layout_notice_targets(&change.display);
        let notice = DESKTOP
            .with_borrow(|desktop| LayoutNotice::new(change, &desktop.settings.layout_notice));
        let Some(notice) = notice else {
            return;
        };
        for label in labels {
            let _ = handle.emit_to(label, LAYOUT_CHANGED, notice.clone());
        }
    });
}

pub(crate) fn publish_overview(app: &AppHandle, sessions: Vec<(String, u64)>, overview: Overview) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        for (label, session) in sessions {
            let changed = handle
                .state::<State>()
                .registry
                .lock()
                .unwrap()
                .details
                .update(&label, session, &overview);
            if changed {
                emit_snapshot(&handle, &label);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::registry::Registry;
    use crate::bar::registry::test_panel as panel;

    #[test]
    fn detail_updates_only_go_to_visible_bars_with_system_open() {
        let (open, mut open_bar) = panel("open", true, 32);
        open_bar.display.narrow = true;
        let ordinary = panel("ordinary", true, 32);
        let hidden = panel("hidden", false, 32);
        let (_, detail) = detail_frame(
            rect(0.0, 950.0),
            rect(0.0, 0.0),
            Layout::Full,
            PanelId::Memory,
            1,
            0,
            None,
        );
        let mut registry = Registry {
            panels: BTreeMap::from([(open.clone(), open_bar), ordinary, hidden.clone()]),
            ..Registry::default()
        };
        registry.details.open(&open, detail.clone());
        registry.details.open(&hidden.0, detail);

        let targets = registry.system_reading_targets(system::Changes {
            detail: true,
            ..system::Changes::default()
        });
        assert_eq!(targets, [(open, true)]);
    }

    #[test]
    fn ai_usage_goes_to_bars_that_show_the_ring_and_panels_that_are_open() {
        let (ring, mut ring_bar) = panel("ring", true, 32);
        ring_bar.display.widgets = vec![settings::WidgetSetting {
            id: "ai".into(),
            enabled: true,
            zone: None,
        }];
        let (open, open_bar) = panel("open", true, 32);
        let plain = panel("plain", true, 32);
        let (hidden, mut hidden_bar) = panel("hidden", false, 32);
        hidden_bar.display.widgets = ring_bar.display.widgets.clone();
        let (_, detail) = detail_frame(
            rect(0.0, 950.0),
            rect(0.0, 0.0),
            Layout::Full,
            PanelId::AiUsage,
            1,
            0,
            None,
        );
        let mut registry = Registry {
            panels: BTreeMap::from([
                (ring.clone(), ring_bar),
                (open.clone(), open_bar),
                plain,
                (hidden, hidden_bar),
            ]),
            ..Registry::default()
        };
        registry.details.open(&open, detail);
        assert!(registry.has_visible_ai_widget());

        let summary = ai_usage::Changes {
            summary: true,
            detail: false,
        };
        assert_eq!(
            registry.ai_usage_targets(summary),
            [(open.clone(), true), (ring.clone(), false)]
        );
        let detail_only = ai_usage::Changes {
            summary: false,
            detail: true,
        };
        assert_eq!(registry.ai_usage_targets(detail_only), [(open, true)]);
        assert!(
            registry
                .ai_usage_targets(ai_usage::Changes::default())
                .is_empty()
        );
        registry.panels.get_mut(&ring).unwrap().shown = false;
        assert!(!registry.has_visible_ai_widget());
    }

    fn rect(x: f64, y: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(1512.0, layout::BAR_HEIGHT))
    }

    #[test]
    fn a_reused_panel_gets_its_frame_even_when_the_target_is_unchanged() {
        let top = rect(0.0, 950.0);
        let moved = rect(0.0, 1400.0);
        assert!(!frame_stale(Some(top), top, top));
        assert!(frame_stale(None, top, top));
        assert!(frame_stale(Some(top), moved, top));
        assert!(frame_stale(Some(top), top, moved));
    }
}
