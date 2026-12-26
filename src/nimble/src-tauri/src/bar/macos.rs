use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ptr::NonNull;
use std::sync::{
    Arc, Condvar, Mutex,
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
    NSApplicationDidChangeScreenParametersNotification, NSEvent, NSEventMask, NSEventType,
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
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent,
};

use super::appbar::{self, NoticeCard, ScreenRect};
use super::bar_presets::Followed;
use super::bench::BenchProgress;
use super::edge;
use super::island::{Drawn, Fit, fitted_island_frame, fresh_fit};
use super::layout::{self, Frame, Layout};
use super::notice::LayoutNotice;
use super::overview::Overview;
use super::panels::{OpenPanel, PanelId};
use super::park::{Labels, MAX_PARKED, Monitoring, PARK_TTL, ParkedPool};
use super::placement::{self, Room};
use super::registry::{
    self, PanelState, STATE_CHANGED, State, commit_detail, display_label_is_bar, keyboard_sibling,
    label_for, pass_start,
};
use super::screens::{self, Screen};
use super::settings::BarSettings;
use super::window::{self, BarWindows, DisplayArea};
use super::{Expansion, Workspaces, ai_usage, device, front_app, settings, system};

const PARKED: &str = "bar://parked";
const POINTER_LEFT: &str = "bar://pointer-left";
const POINTER_AT: &str = "bar://pointer";
const WHEEL_KIND: &str = "bar://wheel";
const LAYOUT_CHANGED: &str = "bar://layout-changed";
static KEYABLE: AtomicBool = AtomicBool::new(false);
static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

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
        let evicted = desktop.parked.evict(now, PARK_TTL, MAX_PARKED, can_destroy);
        let next = desktop.parked.next_deadline(PARK_TTL, can_destroy);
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
    themes: Followed,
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
    shown: bool,
    layout: Layout,
    /// The parts of the bar the page drew, spans along it in points from
    /// the window's left edge, or its top edge on a rail; a click beside
    /// them passes through. Empty when the whole row takes clicks.
    parts: Vec<(f64, f64)>,
    notice_card: Option<NoticeCard>,
    island: Option<Island>,
    hits: RefCell<Option<(NSRect, Vec<ScreenRect>)>>,
    /// The one frame a bottom or right Halo window keeps, open or not, and
    /// its layout; see [`placement::Room::steady`].
    steady: Option<(NSRect, Layout)>,
    bench_expanded: bool,
    notice_expanded: bool,
    wheel_clicks: Cell<Option<bool>>,
    original_class: Option<&'static objc2::runtime::AnyClass>,
}

impl Panel {
    fn invalidate_hits(&self) {
        self.hits.borrow_mut().take();
    }

    fn passes_clicks_at_rest(&self) -> bool {
        matches!(self.layout, Layout::Capsules | Layout::Bottom) || !self.parts.is_empty()
    }

    fn passes_clicks(&self) -> bool {
        self.passes_clicks_at_rest()
            || self.notice_expanded
            || self.bench_expanded
            || self.island.is_some()
            || self.steady.is_some()
    }
}

struct Island {
    layout: Layout,
    detail: OpenPanel,
    drawn: Option<Drawn>,
    closing: bool,
}

const CLOSE_FALLBACK: std::time::Duration = std::time::Duration::from_millis(700);

fn resting_frame(panel: &Panel, layout: Layout) -> Option<NSRect> {
    let closed = panel.closed_frame?;
    if panel.bench_expanded || panel.notice_expanded {
        Some(to_rect(layout::bench_frame(to_frame(closed), layout)))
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
    static UNDER_POINTER: RefCell<Option<(String, (i32, i32))>> = const { RefCell::new(None) };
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
    registry::listen_for_settings(app, apply);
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
                let themes_changed = desktop.themes.changed();
                if !themes_changed
                    && desktop.enabled == saved.enabled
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
                bar_area: None,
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
                let panel_state = PanelState {
                    display,
                    shown,
                    reservation,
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
            let geometry_changed =
                panel.closed_frame != Some(frame) || panel.visible_frame != Some(visible);
            let detail_closed = (changed || geometry_changed) && forget_detail(app, &label);
            if detail_closed {
                panel.island = None;
            }
            if detail_closed && shown {
                backend.stop_click_away(&label);
                give_back(app, &label);
            }
            panel.closed_frame = Some(frame);
            panel.visible_frame = Some(visible);
            panel.steady = Layout::from_name(panel_state.display.layout).and_then(|layout| {
                let room = Room::of(&panel_state.display);
                placement::steady_frame(to_frame(frame), to_frame(visible), room)
                    .map(|frame| (to_rect(frame), layout))
            });
            panel.invalidate_hits();
            let layout = Layout::from_name(panel_state.display.layout).unwrap_or(Layout::Full);
            panel.layout = layout;
            if shown {
                let target = if !changed && !geometry_changed {
                    panel
                        .frame
                        .unwrap_or_else(|| resting_frame(&panel, layout).unwrap_or(frame))
                } else {
                    resting_frame(&panel, layout).unwrap_or(frame)
                };
                window::show_or_hide(&mut backend, &mut panel, true, to_frame(target));
            } else {
                window::show_or_hide(&mut backend, &mut panel, false, to_frame(frame));
            }
            if shown && display_label_is_bar(&label) {
                displays.push((label.clone(), full));
            }
            panel_state.notify_after_reconcile(
                previous_state.as_ref(),
                reused,
                geometry_changed,
                detail_closed,
                || registry::emit_snapshot(app, &label),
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
            registry::emit_snapshot(app, &label);
        }
        remove_panel_state(app, &label);
        backend.hide(&mut panel);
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
    let needs_front_app = !next.is_empty()
        && app
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .front_app
            .is_none();
    DESKTOP.with_borrow_mut(|desktop| {
        desktop.panels = next;
        desktop.parked = parked;
    });
    if needs_front_app {
        update_front_app(app);
    }
    reap_parked(app);
    MENU_BAR_HIDES.set(super::menu_bar::always_hides());
    let shadow_rooms = DESKTOP.with_borrow(|desktop| {
        desktop
            .panels
            .values()
            .any(|panel| panel.passes_clicks_at_rest() && panel.shown)
    });
    POINTER_WANTED.set(!displays.is_empty() || shadow_rooms);
    refresh_pointer_watch();
    DISPLAYS.replace(displays);
    set_levels();
    registry::update_reservations(app);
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
    let passing = DESKTOP.with(|desktop| {
        desktop.try_borrow().is_ok_and(|desktop| {
            desktop
                .panels
                .values()
                .any(|panel| panel.passes_clicks() && panel.shown)
        })
    });
    let watch = POINTER_WANTED.get() || HOVER.with_borrow(Option::is_some) || passing;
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
        let turned = unsafe { event.as_ref() };
        if turned.r#type() == NSEventType::ScrollWheel {
            wheel_turned(turned);
        } else {
            pointer_moved();
        }
        event.as_ptr()
    });
    let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
    let local = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            mask | NSEventMask::ScrollWheel,
            &local,
        )
    };
    POINTER.replace(Some(Pointer { global, local }));
}

fn wheel_turned(event: &NSEvent) {
    let Some(app) = APP.get() else {
        return;
    };
    let precise = event.hasPreciseScrollingDeltas();
    let changed = DESKTOP.with(|desktop| {
        let desktop = desktop.try_borrow().ok()?;
        let (label, panel) = desktop.panels.iter().find(|(_, panel)| {
            native(&panel.window)
                .is_some_and(|window| window.windowNumber() == event.windowNumber())
        })?;
        Some((label.clone(), wheel_changed(&panel.wheel_clicks, precise)?))
    });
    if let Some((label, clicks)) = changed {
        let _ = app.emit_to(label, WHEEL_KIND, clicks);
    }
}

fn wheel_changed(known: &Cell<Option<bool>>, precise: bool) -> Option<bool> {
    let clicks = !precise;
    (known.replace(Some(clicks)) != Some(clicks)).then_some(clicks)
}

pub(super) fn page_asked(app: &AppHandle, label: &str) {
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || {
        DESKTOP.with(|desktop| {
            if let Ok(desktop) = desktop.try_borrow()
                && let Some(panel) = desktop.panels.get(&label)
            {
                panel.wheel_clicks.set(None);
            }
        });
    });
}

fn pointer_moved() {
    let location = NSEvent::mouseLocation();
    pass_clicks_beside_bars((location.x, location.y));
    watch_hover_panel((location.x, location.y));
    step_aside((location.x, location.y));
    report_pointer((location.x, location.y));
}

fn step_aside(pointer: (f64, f64)) {
    if !MENU_BAR_HIDES.get() {
        return;
    }
    let Some(next) = DISPLAYS.with(|displays| {
        let displays = displays.try_borrow().ok()?;
        let current = ASIDE.with_borrow(Clone::clone);
        let next = edge::aside(
            current.as_deref(),
            pointer,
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
        kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowListOptionOnScreenOnly,
        kCGWindowOwnerName,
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
    let Some(list) =
        crate::macos_windows::WindowList::copy(kCGWindowListOptionOnScreenOnly, kCGNullWindowID)
    else {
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
    for info in list.entries() {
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
                let aside = ASIDE.with_borrow(Clone::clone);
                let bars = desktop.panels.iter().filter_map(|(label, panel)| {
                    if !panel.shown {
                        return None;
                    }
                    let frame = native(&panel.window)?.frame();
                    // A steady window at rest hears the pointer only over its row.
                    if panel.island.is_none()
                        && panel.steady.is_some()
                        && beside_hits(panel, frame, pointer)
                    {
                        return None;
                    }
                    Some((label.as_str(), to_frame(frame)))
                });
                window::under_pointer(bars, pointer, MENU_BAR_HIDES.get(), aside.as_deref())
                    .map(|(label, at)| (label.to_owned(), at))
            })
        })
        .flatten();
    #[allow(clippy::cast_possible_truncation)]
    let rounded = |(x, y): (f64, f64)| (x.round() as i32, y.round() as i32);
    let next_under = under
        .as_ref()
        .map(|(label, at)| (label.clone(), rounded(*at)));
    let before = UNDER_POINTER.replace(next_under.clone());
    if let Some((left, _)) = before
        .as_ref()
        .filter(|(label, _)| next_under.as_ref().is_none_or(|(now, _)| now != label))
    {
        let _ = app.emit_to(left.as_str(), POINTER_LEFT, ());
    }
    if let Some((label, at)) = under
        && before != next_under
    {
        let _ = app.emit_to(label.as_str(), POINTER_AT, at);
    }
}

fn pass_clicks_beside_bars(pointer: (f64, f64)) {
    let Some(app) = APP.get() else {
        return;
    };
    let mut backend = AppKit { app };
    DESKTOP.with(|desktop| {
        let Ok(desktop) = desktop.try_borrow() else {
            return;
        };
        for panel in desktop.panels.values() {
            if !panel.passes_clicks() || !panel.shown {
                continue;
            }
            let Some(window) = native(&panel.window) else {
                continue;
            };
            let pass = beside_hits(panel, window.frame(), pointer);
            backend.set_click_through(panel, pass);
        }
    });
}

fn beside_hits(panel: &Panel, frame: NSRect, pointer: (f64, f64)) -> bool {
    let Some((x, y)) = layout::inside(to_frame(frame), pointer) else {
        return false;
    };
    #[allow(clippy::cast_possible_truncation)]
    let point = (x.floor() as i32, y.floor() as i32);
    let mut cached = panel.hits.borrow_mut();
    if cached.as_ref().is_none_or(|(known, _)| *known != frame) {
        *cached = click_areas(panel, frame).map(|hits| (frame, hits));
    }
    cached
        .as_ref()
        .is_some_and(|(_, hits)| !appbar::inside_hits(point, hits))
}

fn click_areas(panel: &Panel, frame: NSRect) -> Option<Vec<ScreenRect>> {
    let closed = panel.closed_frame?;
    #[allow(clippy::cast_possible_truncation)]
    let local = |rect: NSRect| ScreenRect {
        left: 0,
        top: 0,
        right: rect.size.width.round() as i32,
        bottom: rect.size.height.round() as i32,
    };
    let (window, row) = (local(frame), local(closed));
    if frame != closed {
        if let Some(island) = panel.island.as_ref() {
            return Some(if island.closing {
                appbar::island_hits(island.layout, window, row, 1.0, &panel.parts, &[])
            } else {
                appbar::island_open_hits(
                    island.layout,
                    window,
                    row,
                    1.0,
                    &island.detail,
                    &panel.parts,
                    island.drawn.as_ref(),
                )
            });
        }
        if let Some((_, layout)) = panel.steady.filter(|&(steady, _)| steady == frame) {
            return Some(appbar::island_hits(
                layout,
                window,
                row,
                1.0,
                &panel.parts,
                &[],
            ));
        }
    }
    (frame == closed || resting_frame(panel, panel.layout) == Some(frame)).then(|| {
        appbar::resting_hits(
            panel.layout,
            window,
            row,
            &panel.parts,
            panel.bench_expanded,
            panel.notice_card.filter(|_| panel.notice_expanded),
        )
    })
}

fn recheck_clicks() {
    let location = NSEvent::mouseLocation();
    pass_clicks_beside_bars((location.x, location.y));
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

    fn hide(&mut self, panel: &mut Panel) {
        hide(panel);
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
        window.isKeyWindow()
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
            shown: false,
            layout: Layout::Full,
            parts: Vec::new(),
            notice_card: None,
            island: None,
            hits: RefCell::new(None),
            steady: None,
            bench_expanded: false,
            notice_expanded: false,
            wheel_clicks: Cell::new(None),
            original_class,
        });
    }
    remove_panel_state(app, label);
    let _ = window.destroy();
    None
}

fn hide(panel: &mut Panel) {
    if !panel.shown {
        return;
    }
    KEYABLE.store(false, Ordering::Relaxed);
    let label = panel.window.label().to_owned();
    stop_monitor_for(&label);
    send_resigned(label);
    if let Some(window) = native(&panel.window) {
        window.orderOut(None);
        window.setIgnoresMouseEvents(false);
    }
    panel.shown = false;
    panel.frame = None;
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

pub(super) fn focus(
    app: &AppHandle,
    display: Option<String>,
    start: Option<&'static str>,
) -> Result<(), String> {
    let handle = app.clone();
    let target = on_main(app, move |mtm| {
        let wanted = display.or_else(|| {
            NSScreen::mainScreen(mtm)
                .and_then(|screen| crate::workspace::screen_number(&screen))
                .and_then(crate::workspace::display_uuid)
        });
        let target = {
            let state = handle.state::<State>();
            let registry = state.registry.lock().unwrap();
            registry
                .keyboard_target(wanted.as_deref(), start)
                .ok_or_else(|| registry.no_keyboard_target(start))?
        };
        take_keyboard(target).ok_or_else(|| "No Workspace bar is showing.".to_owned())
    })?;
    let label = target?;
    app.emit_to(label, super::FOCUS_EVENT, start)
        .map_err(|error| error.to_string())
}

fn take_keyboard(target: String) -> Option<String> {
    let app = APP.get()?;
    DESKTOP.with_borrow(|desktop| {
        let panel = desktop.panels.get(&target)?;
        window::hold_keyboard(&mut AppKit { app }, &target, panel).then_some(target)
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
            .is_some_and(|panel| panel.shown);
        (holds && shown).then(|| take_keyboard(to)).flatten()
    })?;
    let Some(label) = passed else {
        return Ok(false);
    };
    app.emit_to(label, super::FOCUS_EVENT, pass_start(forward))
        .map_err(|error| error.to_string())?;
    Ok(true)
}

pub(super) fn shutdown() {}

pub(super) fn on_window_event(window: &Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        super::glass::forget(window.label());
        on_close(window.app_handle(), window.label());
    }
}

pub(super) fn available_area(id: &str, visible: crate::tiling::Rect) -> crate::tiling::Rect {
    window::area_for_windows(
        visible,
        registry::reservation(id).as_ref(),
        window::support(),
    )
}

pub(super) fn release(app: &AppHandle, label: &str) -> bool {
    if registry::snapshot(app, label).is_none() {
        return false;
    }
    let label = label.to_owned();
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        stop_monitor_for(&label);
        end_interaction(&handle, &label, true);
    });
    true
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

pub(super) async fn open_panel(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    open_detail(app, label, id, hover)
}

fn open_detail(app: &AppHandle, label: &str, id: PanelId, hover: bool) -> Result<(), String> {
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
            .filter(|panel| panel.shown)
            .ok_or("This window has no visible Workspace bar.")?;
        if id == PanelId::Overview && !registry.workspaces.managing {
            return Err("Window management is off.".into());
        }
        super::opt_in::check_panel(&panel.display, id)?;
        (
            Room::of(&panel.display),
            registry.revision + 1,
            registry.workspace_rows(),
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
            panel.invalidate_hits();
            Some(detail)
        })
        .ok_or("The Workspace bar could not take the keyboard.")?;
    HOVER.replace(hover.then(|| (label.to_owned(), true)));
    refresh_pointer_watch();

    commit_detail(&state.registry, label, detail, |label| {
        device::send_current(app, label)
    });
    registry::refresh_system_detail(app);
    if id.is_system() {
        system::catch_up_panel(app, label);
    }
    if id == PanelId::AiUsage {
        ai_usage::catch_up_panel(app, label);
    }
    start_monitor(label);
    registry::emit_snapshot(app, label);
    crate::manager::bar_changed();
    recheck_clicks();
    Ok(())
}

pub(super) fn fit_panel(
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
        (Room::of(&panel.display), open, registry.workspace_rows())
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
            panel.invalidate_hits();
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
        registry::emit_snapshot(app, label);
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

fn forget_detail(app: &AppHandle, label: &str) -> bool {
    if HOVER.with_borrow(|hover| hover.as_ref().is_some_and(|(owner, _)| owner == label)) {
        HOVER.replace(None);
        refresh_pointer_watch();
    }
    registry::forget_detail(app, label)
}

fn shrink_detail(app: &AppHandle, label: &str, after_the_page: bool) {
    if forget_detail(app, label) {
        let closing = after_the_page
            .then(|| {
                DESKTOP.with_borrow_mut(|desktop| {
                    let panel = desktop.panels.get_mut(label)?;
                    let session = {
                        let island = panel.island.as_mut()?;
                        island.closing = true;
                        island.drawn = None;
                        island.detail.session
                    };
                    panel.invalidate_hits();
                    Some(session)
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
            registry::emit_snapshot(app, label);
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
                panel.invalidate_hits();
            }
            if let Some(panel) = desktop.panels.get_mut(label)
                && panel.shown
                && let Some(frame) = resting_frame(panel, layout)
            {
                update_panel(panel, frame);
            }
        });
        registry::emit_snapshot(app, label);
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
        panel.invalidate_hits();
        if panel.shown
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
            panel.invalidate_hits();
            if !detail_open
                && panel.shown
                && let Some(frame) = resting_frame(panel, layout)
            {
                update_panel(panel, frame);
                if !expanded && let Some(window) = native(&panel.window) {
                    window.setIgnoresMouseEvents(false);
                }
            }
        });
        refresh_pointer_watch();
        recheck_clicks();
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
            panel.invalidate_hits();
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
                .any(|panel| panel.shown && panel.passes_clicks_at_rest())
        });
        POINTER_WANTED.set(POINTER_WANTED.get() || wanted);
        refresh_pointer_watch();
        let location = NSEvent::mouseLocation();
        pass_clicks_beside_bars((location.x, location.y));
    })
}

pub(super) fn place_drawn(app: &AppHandle, label: &str, drawn: Drawn) -> Result<(), String> {
    let label = label.to_owned();
    on_main(app, move |_| {
        let placed = DESKTOP.with_borrow_mut(|desktop| {
            let Some(panel) = desktop.panels.get_mut(&label) else {
                return false;
            };
            let Some(island) = panel
                .island
                .as_mut()
                .filter(|island| !island.closing && island.detail.session == drawn.session)
            else {
                return false;
            };
            island.drawn = Some(drawn);
            panel.invalidate_hits();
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

pub(super) fn place_card(
    _app: &AppHandle,
    _label: &str,
    _session: u64,
    _start: f64,
) -> Result<(), String> {
    Ok(())
}

pub(super) fn place_notice(app: &AppHandle, label: &str, card: NoticeCard) -> Result<(), String> {
    let label = label.to_owned();
    on_main(app, move |_| {
        let placed = DESKTOP.with_borrow_mut(|desktop| {
            let Some(panel) = desktop.panels.get_mut(&label) else {
                return false;
            };
            panel.invalidate_hits();
            panel.notice_card.replace(card) != Some(card)
        });
        if placed {
            recheck_clicks();
        }
    })
}

pub(super) fn pin_panel(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| {
        let open = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .details
            .get(&label)
            .is_some();
        let pinned = DESKTOP.with_borrow(|desktop| {
            window::pin_panel(
                &mut AppKit { app: &handle },
                &label,
                desktop.panels.get(&label).filter(|panel| panel.shown),
                open,
            )
        });
        if pinned {
            HOVER.replace(None);
            refresh_pointer_watch();
        }
        if pinned || !open {
            Ok(())
        } else {
            Err("The Workspace bar could not take the keyboard.".into())
        }
    })?
}

pub(super) fn close_panel(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move |_| {
        if registry::snapshot(&handle, &label).is_none() {
            return Err("This window has no Workspace bar.".into());
        }
        stop_monitor_for(&label);
        end_interaction(&handle, &label, false);
        Ok(())
    })?
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_state(app: &AppHandle) -> serde_json::Value {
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
pub(crate) fn probe_open_panel(app: &AppHandle, id: PanelId) -> Result<(), String> {
    let label = registry::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    open_detail(app, &label, id, false)
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_close_panel(app: &AppHandle) -> Result<(), String> {
    let label = registry::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    close_panel(app, &label)
}

fn remove_panel_state(app: &AppHandle, label: &str) -> bool {
    forget_detail(app, label);
    registry::remove_panel(app, label)
}

fn on_close(app: &AppHandle, label: &str) {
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
        registry::update_reservations(app);
    }
}

pub(crate) fn publish(app: &AppHandle, workspaces: Workspaces) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let tabs_changed = registry::publish_workspaces(&handle, workspaces, |open| {
            for (label, _) in open {
                stop_monitor_for(&label);
                end_interaction(&handle, &label, true);
            }
        });
        if tabs_changed && let Some(mtm) = MainThreadMarker::new() {
            reconcile(&handle, mtm);
        }
    });
}

pub(crate) fn showing_bench_progress(app: &AppHandle) -> bool {
    registry::showing_bench_progress(app)
}

pub(crate) fn publish_bench(app: &AppHandle, progress: BenchProgress) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || registry::publish_bench(&handle, progress));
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
    let _ = app.run_on_main_thread(move || registry::publish_overview(&handle, sessions, overview));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::registry::Registry;
    use crate::bar::registry::test_panel as panel;

    #[test]
    fn a_bar_hears_once_when_a_clicking_wheel_takes_over_from_a_trackpad() {
        let known = Cell::new(None);
        assert_eq!(wheel_changed(&known, true), Some(false));
        assert_eq!(wheel_changed(&known, true), None);
        assert_eq!(wheel_changed(&known, false), Some(true));
        assert_eq!(wheel_changed(&known, false), None);
        assert_eq!(wheel_changed(&known, true), Some(false));
        known.set(None);
        assert_eq!(wheel_changed(&known, true), Some(false));
    }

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
