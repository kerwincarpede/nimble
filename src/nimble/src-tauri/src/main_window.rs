use crate::tiling::Rect;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;
use tauri::{
    AppHandle, Emitter as _, LogicalPosition, LogicalSize, Manager as _, Runtime, WebviewWindow,
};

pub const MANAGE_SETTING: &str = "manageNimble";

/// Tells the page that the main window is coming back after it was hidden.
pub const SHOWN_EVENT: &str = "main-window://shown";
const SHOW_KEYS_EVENT: &str = "main-window://show-keys";
const NEW_SNIPPET_EVENT: &str = "snippets://new";
const RULE_FROM_WINDOW_EVENT: &str = "main-window://rule-from-window";

static MANAGED: AtomicBool = AtomicBool::new(false);
static STANDALONE: AtomicBool = AtomicBool::new(false);
static STANDALONE_WANTED: AtomicBool = AtomicBool::new(false);
static STANDALONE_TURN: Mutex<()> = Mutex::new(());
static HANDLE: AtomicU64 = AtomicU64::new(0);
/// Set while the main window is closed or hidden. The zone editor hides the
/// window itself and never sets this, so editing on a display keeps the page.
static AWAY: AtomicBool = AtomicBool::new(false);
static HIDDEN_WITH_APP: AtomicBool = AtomicBool::new(false);
type AfterFullScreen = Box<dyn FnOnce() + Send>;
static AFTER_FULL_SCREEN: Mutex<Option<(Instant, AfterFullScreen)>> = Mutex::new(None);
#[cfg(any(test, target_os = "macos"))]
const FULL_SCREEN_WAIT: std::time::Duration = std::time::Duration::from_secs(3);
static OPENED: AtomicBool = AtomicBool::new(false);
static FOCUSED: AtomicBool = AtomicBool::new(false);
static FOCUSED_KNOWN: AtomicBool = AtomicBool::new(false);

pub fn on_window_event<R: Runtime>(window: &tauri::Window<R>, event: &tauri::WindowEvent) {
    if window.label() != crate::background::MAIN {
        return;
    }
    match event {
        tauri::WindowEvent::Focused(focused) => {
            FOCUSED.store(*focused, Ordering::Relaxed);
            FOCUSED_KNOWN.store(true, Ordering::Relaxed);
        }
        tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed => {
            FOCUSED.store(false, Ordering::Relaxed);
            FOCUSED_KNOWN.store(true, Ordering::Relaxed);
        }
        _ => {}
    }
}

pub fn focused_cached<R: Runtime>(app: &AppHandle<R>) -> bool {
    if FOCUSED_KNOWN.load(Ordering::Relaxed) {
        return FOCUSED.load(Ordering::Relaxed);
    }
    focused(app)
}

pub fn prefers_managed() -> bool {
    MANAGED.load(Ordering::Relaxed)
}

pub fn managed() -> bool {
    prefers_managed() && !STANDALONE.load(Ordering::Relaxed)
}

fn tiles_itself() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows")) && prefers_managed()
}

fn opens_on_the_monitor(areas: &[Area]) -> bool {
    areas.is_empty() && tiles_itself() && STANDALONE.load(Ordering::Relaxed) && awaits_placement()
}

pub fn manages(pid: u32, window: u64) -> bool {
    pid != std::process::id()
        || (managed() && window != 0 && HANDLE.load(Ordering::Relaxed) == window)
}

pub fn reload<R: Runtime>(app: &AppHandle<R>) {
    let saved = app
        .try_state::<crate::runtime::RuntimeState>()
        .and_then(|runtime| runtime.setting(MANAGE_SETTING))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    MANAGED.store(saved, Ordering::Relaxed);
}

#[tauri::command]
pub fn manage_nimble() -> bool {
    prefers_managed()
}

#[tauri::command]
pub async fn set_main_window_standalone(app: AppHandle, standalone: bool) {
    STANDALONE_WANTED.store(standalone, Ordering::SeqCst);
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let _turn = STANDALONE_TURN
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let standalone = STANDALONE_WANTED.load(Ordering::SeqCst);
        if STANDALONE.load(Ordering::Relaxed) == standalone {
            return;
        }
        let apply = || STANDALONE.store(standalone, Ordering::Relaxed);
        if !tiles_itself() {
            apply();
        } else if standalone {
            apply();
            crate::manager::land_windows();
            PLACED.store(false, Ordering::Relaxed);
            place(&app);
            crate::manager::wake();
        } else {
            crate::manager::rejoin(HANDLE.load(Ordering::Relaxed), apply);
        }
    })
    .await;
}

#[tauri::command]
pub fn set_manage_nimble(app: AppHandle, enabled: bool) -> Result<bool, String> {
    if let Some(runtime) = app.try_state::<crate::runtime::RuntimeState>() {
        runtime
            .set_setting(MANAGE_SETTING, serde_json::json!(enabled))
            .map_err(|err| format!("Could not save the setting: {err}"))?;
    }
    MANAGED.store(enabled, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window(crate::background::MAIN) {
        let _ = app.run_on_main_thread(move || remember(&window));
    }
    Ok(enabled)
}

fn remember<R: Runtime>(window: &WebviewWindow<R>) {
    if let Some(handle) = native_handle(window) {
        HANDLE.store(handle, Ordering::Relaxed);
    }
}

#[cfg(target_os = "macos")]
fn native_handle<R: Runtime>(window: &WebviewWindow<R>) -> Option<u64> {
    use objc2_app_kit::NSWindow;
    let pointer = window.ns_window().ok()?;
    let number = unsafe { pointer.cast::<NSWindow>().as_ref() }?.windowNumber();
    u64::try_from(number).ok().filter(|number| *number != 0)
}

#[cfg(target_os = "windows")]
fn native_handle<R: Runtime>(window: &WebviewWindow<R>) -> Option<u64> {
    let handle = window.hwnd().ok()?;
    Some(handle.0 as isize as u64).filter(|handle| *handle != 0)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn native_handle<R: Runtime>(_: &WebviewWindow<R>) -> Option<u64> {
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Area {
    pub id: String,
    pub work_area: Rect,
    pub tiling: Rect,
    pub primary: bool,
}

static AREAS: Mutex<Vec<Area>> = Mutex::new(Vec::new());

pub fn publish(areas: Vec<Area>) -> bool {
    let mut current = AREAS.lock().unwrap_or_else(|poison| poison.into_inner());
    if *current == areas {
        return false;
    }
    *current = areas;
    true
}

static PLACED: AtomicBool = AtomicBool::new(false);

const OPEN_SHARE: (f64, f64) = (0.8, 0.85);
const OPEN_MIN: (i32, i32) = (1200, 640);
const OPEN_MAX: (i32, i32) = (1680, 1050);

pub fn awaits_placement() -> bool {
    !PLACED.load(Ordering::Relaxed)
}

fn areas() -> Vec<Area> {
    AREAS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

fn monitor_area<R: Runtime>(window: &WebviewWindow<R>) -> Option<Area> {
    let monitor = window.current_monitor().ok()??;
    let scale = monitor.scale_factor();
    let position = monitor.work_area().position.to_logical::<f64>(scale);
    let size = monitor.work_area().size.to_logical::<f64>(scale);
    let work_area = Rect {
        x: position.x.round() as i32,
        y: position.y.round() as i32,
        width: size.width.round() as i32,
        height: size.height.round() as i32,
    };
    Some(Area {
        id: String::new(),
        work_area,
        tiling: work_area,
        primary: true,
    })
}

fn area_for(frame: Rect, areas: &[Area]) -> Option<&Area> {
    let (cx, cy) = (frame.x + frame.width / 2, frame.y + frame.height / 2);
    areas
        .iter()
        .find(|area| area.work_area.contains(cx, cy))
        .or_else(|| areas.iter().find(|area| area.primary))
        .or_else(|| areas.first())
}

pub fn fit(frame: Rect, first: bool, areas: &[Area]) -> Option<Rect> {
    let area = area_for(frame, areas)?.tiling;
    if area.width <= 0 || area.height <= 0 {
        return None;
    }
    let target = if first {
        let size = |length: i32, share: f64, least: i32, most: i32| {
            ((f64::from(length) * share).round() as i32)
                .min(most)
                .clamp(least.min(length), length)
        };
        let width = size(area.width, OPEN_SHARE.0, OPEN_MIN.0, OPEN_MAX.0);
        let height = size(area.height, OPEN_SHARE.1, OPEN_MIN.1, OPEN_MAX.1);
        Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y + (area.height - height) / 2,
            width,
            height,
        }
    } else {
        let width = frame.width.min(area.width);
        let height = frame.height.min(area.height);
        Rect {
            x: frame.x.clamp(area.x, area.x + area.width - width),
            y: frame.y.clamp(area.y, area.y + area.height - height),
            width,
            height,
        }
    };
    (target != frame).then_some(target)
}

fn frame<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<(Rect, (f64, f64))> {
    let scale = window.scale_factor()?;
    let position = window.outer_position()?.to_logical::<f64>(scale);
    let outer = window.outer_size()?.to_logical::<f64>(scale);
    let inner = window.inner_size()?.to_logical::<f64>(scale);
    let frame = Rect {
        x: position.x.round() as i32,
        y: position.y.round() as i32,
        width: outer.width.round() as i32,
        height: outer.height.round() as i32,
    };
    let chrome = (
        (outer.width - inner.width).max(0.0),
        (outer.height - inner.height).max(0.0),
    );
    Ok((frame, chrome))
}

static RESTORE: Mutex<Option<Rect>> = Mutex::new(None);

/// Where the window goes when its fill is toggled, and the frame to restore
/// afterwards. A window filling its tiling area returns to the saved frame,
/// kept inside that area; any other window fills the area and remembers
/// where it was.
fn fill(frame: Rect, saved: Option<Rect>, areas: &[Area]) -> Option<(Rect, Option<Rect>)> {
    let area = area_for(frame, areas)?.tiling;
    if area.width <= 0 || area.height <= 0 {
        return None;
    }
    let close = |a: i32, b: i32| (a - b).abs() <= 2;
    let filled = close(frame.x, area.x)
        && close(frame.y, area.y)
        && close(frame.width, area.width)
        && close(frame.height, area.height);
    if !filled {
        return Some((area, Some(frame)));
    }
    let saved = saved?;
    let target = fit(saved, false, areas).unwrap_or(saved);
    Some((target, None))
}

pub fn on_screen<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(crate::background::MAIN)
        .is_some_and(|window| {
            window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
        })
}

pub fn focused<R: Runtime>(app: &AppHandle<R>) -> bool {
    let current = on_screen(app)
        && app
            .get_webview_window(crate::background::MAIN)
            .is_some_and(|window| window.is_focused().unwrap_or(false));
    FOCUSED.store(current, Ordering::Relaxed);
    FOCUSED_KNOWN.store(true, Ordering::Relaxed);
    current
}

/// Toggles Nimble's own window between filling its tiling area and its
/// previous frame. Unless Nimble manages its own window, the tiler leaves it
/// alone, so the fullscreen key lands here when it has focus.
pub fn toggle_fill<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let window = app
        .get_webview_window(crate::background::MAIN)
        .ok_or("Nimble's window is not available.")?;
    if full_screen(&window) {
        return Err("Leave full screen first.".into());
    }
    let areas = areas();
    if areas.is_empty() {
        let maximized = window.is_maximized().map_err(|error| error.to_string())?;
        let result = if maximized {
            window.unmaximize()
        } else {
            window.maximize()
        };
        return result.map_err(|error| error.to_string());
    }
    let (current, (chrome_w, chrome_h)) = frame(&window).map_err(|error| error.to_string())?;
    let mut saved = RESTORE.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some((target, next)) = fill(current, *saved, &areas) else {
        return Ok(());
    };
    *saved = next;
    PLACED.store(true, Ordering::Relaxed);
    window
        .set_position(LogicalPosition::new(
            f64::from(target.x),
            f64::from(target.y),
        ))
        .map_err(|error| error.to_string())?;
    window
        .set_size(LogicalSize::new(
            (f64::from(target.width) - chrome_w).max(1.0),
            (f64::from(target.height) - chrome_h).max(1.0),
        ))
        .map_err(|error| error.to_string())
}

pub fn place<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || place_now(&handle));
}

fn place_now<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(crate::background::MAIN) else {
        return;
    };
    remember(&window);
    let mut areas = areas();
    if opens_on_the_monitor(&areas) {
        areas.extend(monitor_area(&window));
    }
    if areas.is_empty() || !window.is_visible().unwrap_or(false) {
        return;
    }
    if window.is_minimized().unwrap_or(false) || full_screen(&window) {
        return;
    }
    let Ok((current, (chrome_w, chrome_h))) = frame(&window) else {
        return;
    };
    let first = !PLACED.swap(true, Ordering::Relaxed);
    let Some(target) = fit(current, first, &areas) else {
        return;
    };
    let _ = window.set_position(LogicalPosition::new(
        f64::from(target.x),
        f64::from(target.y),
    ));
    let _ = window.set_size(LogicalSize::new(
        (f64::from(target.width) - chrome_w).max(1.0),
        (f64::from(target.height) - chrome_h).max(1.0),
    ));
}

#[cfg(target_os = "macos")]
fn full_screen<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    use objc2_app_kit::{NSWindow, NSWindowStyleMask};
    let Ok(pointer) = window.ns_window() else {
        return false;
    };
    unsafe { pointer.cast::<NSWindow>().as_ref() }
        .is_some_and(|window| window.styleMask().contains(NSWindowStyleMask::FullScreen))
}

#[cfg(not(target_os = "macos"))]
fn full_screen<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    window.is_fullscreen().unwrap_or(false)
}

const SETTLE: std::time::Duration = std::time::Duration::from_millis(350);

static MOVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn settle<R: Runtime>(app: &AppHandle<R>) {
    if managed() {
        return;
    }
    let generation = MOVES.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SETTLE);
            if MOVES.load(Ordering::Relaxed) != generation {
                return;
            }
            if !mouse_down() {
                break;
            }
        }
        place(&app);
    });
}

#[cfg(target_os = "macos")]
fn mouse_down() -> bool {
    objc2_app_kit::NSEvent::pressedMouseButtons() != 0
}

#[cfg(not(target_os = "macos"))]
fn mouse_down() -> bool {
    false
}

pub fn went_away() {
    HIDDEN_WITH_APP.store(false, Ordering::Relaxed);
    AWAY.store(true, Ordering::Relaxed);
    FOCUSED.store(false, Ordering::Relaxed);
    FOCUSED_KNOWN.store(true, Ordering::Relaxed);
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) fn was_opened() -> bool {
    OPENED.load(Ordering::Relaxed)
}

fn came_back<R: Runtime>(app: &AppHandle<R>) {
    waiting_for_full_screen().take();
    HIDDEN_WITH_APP.store(false, Ordering::Relaxed);
    if AWAY.swap(false, Ordering::Relaxed) {
        let _ = app.emit_to(crate::background::MAIN, SHOWN_EVENT, ());
    }
}

/// Follows ⌘H, the Hide menu item and anything else that hides all of Nimble.
#[cfg(target_os = "macos")]
pub fn watch_app_hiding<R: Runtime>(app: &AppHandle<R>) {
    use block2::RcBlock;
    use objc2_app_kit::{
        NSApplicationDidBecomeActiveNotification, NSApplicationDidUnhideNotification,
        NSApplicationWillHideNotification,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter};
    use std::ptr::NonNull;

    let hiding = app.clone();
    let on_hide = RcBlock::new(move |_: NonNull<NSNotification>| {
        let Some(window) = visible_main(&hiding) else {
            return;
        };
        if has_sheet(&window) || full_screen(&window) {
            went_away();
        } else {
            hide_with_app(&window);
        }
    });
    let showing = app.clone();
    let on_unhide = RcBlock::new(move |_: NonNull<NSNotification>| {
        if visible_main(&showing).is_some() {
            came_back(&showing);
        }
    });
    let returning = app.clone();
    let on_active = RcBlock::new(move |_: NonNull<NSNotification>| {
        if HIDDEN_WITH_APP.load(Ordering::Relaxed) {
            show(&returning);
        }
    });
    let center = NSNotificationCenter::defaultCenter();
    unsafe {
        for (name, block) in [
            (NSApplicationWillHideNotification, &on_hide),
            (NSApplicationDidUnhideNotification, &on_unhide),
            (NSApplicationDidBecomeActiveNotification, &on_active),
        ] {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, block);
        }
    }
}

#[cfg(target_os = "macos")]
fn visible_main<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    app.get_webview_window(crate::background::MAIN)
        .filter(|window| window.is_visible().unwrap_or(false))
}

#[cfg(target_os = "macos")]
fn has_sheet<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    window.ns_window().is_ok_and(|pointer| {
        unsafe { pointer.cast::<objc2_app_kit::NSWindow>().as_ref() }
            .is_some_and(|window| window.attachedSheet().is_some())
    })
}

#[cfg(any(test, target_os = "macos"))]
fn hide_with_app<R: Runtime>(window: &WebviewWindow<R>) {
    if window.hide().is_ok() {
        went_away();
        HIDDEN_WITH_APP.store(true, Ordering::Relaxed);
    }
}

#[cfg(target_os = "macos")]
pub fn watch_full_screen() {
    use block2::RcBlock;
    use objc2_app_kit::{
        NSWindowDidExitFullScreenNotification, NSWindowWillEnterFullScreenNotification,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter};
    use std::ptr::NonNull;

    let on_exit = RcBlock::new(|_: NonNull<NSNotification>| left_full_screen(Instant::now()));
    let on_enter = RcBlock::new(|_: NonNull<NSNotification>| {
        waiting_for_full_screen().take();
    });
    let center = NSNotificationCenter::defaultCenter();
    unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidExitFullScreenNotification),
            None,
            None,
            &on_exit,
        );
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWindowWillEnterFullScreenNotification),
            None,
            None,
            &on_enter,
        );
    }
}

pub fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(crate::background::MAIN) {
        OPENED.store(true, Ordering::Relaxed);
        #[cfg(target_os = "macos")]
        if HIDDEN_WITH_APP.swap(false, Ordering::Relaxed) {
            let _ = app.show();
        }
        came_back(app);
        #[cfg(target_os = "macos")]
        crate::background::follow_main_window(app, true);
        let _ = window.unminimize();
        let _ = window.show();
        place(app);
        let _ = window.set_focus();
        #[cfg(target_os = "linux")]
        crate::wayland::focus_main_window();
    }
}

/// Shows the main window in front of the app in use. macOS refuses that to an
/// app that started in the background, so there it opens Nimble's own bundle,
/// as a click in the Dock does.
pub fn come_forward<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    show(app);
    #[cfg(target_os = "macos")]
    if let Some(bundle) = std::env::current_exe().ok().as_deref().and_then(bundle_of) {
        use crate::runtime::executor::{Launcher, SystemLauncher};
        SystemLauncher.spawn_detached("/usr/bin/open", &[bundle])?;
    }
    Ok(())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn bundle_of(program: &std::path::Path) -> Option<String> {
    let contents = program.parent()?.parent()?;
    let bundle = contents.parent()?;
    (contents.ends_with("Contents") && bundle.extension()? == "app")
        .then(|| bundle.to_string_lossy().into_owned())
}

pub fn show_keys<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let was_focused = focused(app);
    if !was_focused {
        show(app);
    }
    app.emit_to(
        crate::background::MAIN,
        SHOW_KEYS_EVENT,
        serde_json::json!({ "toggle": was_focused }),
    )
    .map_err(|error| error.to_string())
}

/// Shows Nimble at **Add rule**, filled from the window that had focus.
pub(crate) fn rule_from_window<R: Runtime>(
    app: &AppHandle<R>,
    source: &crate::manager::RuleSource,
) -> Result<(), String> {
    show(app);
    app.emit_to(crate::background::MAIN, RULE_FROM_WINDOW_EVENT, source)
        .map_err(|error| error.to_string())
}

pub(crate) fn new_snippet<R: Runtime>(app: &AppHandle<R>, name: &str) -> Result<(), String> {
    come_forward(app)?;
    app.emit_to(
        crate::background::MAIN,
        NEW_SNIPPET_EVENT,
        serde_json::json!({ "name": name }),
    )
    .map_err(|error| error.to_string())
}

pub fn toggle<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let window = app
        .get_webview_window(crate::background::MAIN)
        .ok_or("Nimble's window is not available.")?;
    if focused(app) {
        put_away(&window)
    } else {
        show(app);
        Ok(())
    }
}

/// Hides the main window, as closing it does, and gives focus back to the app
/// in use when the window had it. Nimble keeps running in the background.
pub fn put_away<R: Runtime>(window: &WebviewWindow<R>) -> Result<(), String> {
    put_away_from(window, cfg!(target_os = "macos") && full_screen(window))
}

fn put_away_from<R: Runtime>(window: &WebviewWindow<R>, own_space: bool) -> Result<(), String> {
    let had_focus = window.is_focused().unwrap_or(false);
    if !own_space {
        return hide(window, had_focus);
    }
    let leaving = window.clone();
    after_full_screen(window, move || {
        let _ = hide(&leaving, had_focus);
    })
}

fn after_full_screen<R: Runtime>(
    window: &WebviewWindow<R>,
    work: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    *waiting_for_full_screen() = Some((Instant::now(), Box::new(work)));
    window.set_fullscreen(false).map_err(|error| {
        waiting_for_full_screen().take();
        error.to_string()
    })
}

fn waiting_for_full_screen() -> std::sync::MutexGuard<'static, Option<(Instant, AfterFullScreen)>> {
    AFTER_FULL_SCREEN
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

#[cfg(any(test, target_os = "macos"))]
fn left_full_screen(now: Instant) {
    let work = waiting_for_full_screen().take();
    if let Some((asked, work)) = work
        && now.saturating_duration_since(asked) <= FULL_SCREEN_WAIT
    {
        work();
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn leave_full_screen<R: Runtime>(window: &WebviewWindow<R>) {
    let (done, left) = std::sync::mpsc::channel();
    let leaving = window.clone();
    let asked = window.run_on_main_thread(move || {
        if full_screen(&leaving) {
            let _ = after_full_screen(&leaving, move || {
                let _ = done.send(());
            });
        }
    });
    if asked.is_ok() {
        let _ = left.recv_timeout(FULL_SCREEN_WAIT);
    }
}

fn hide<R: Runtime>(window: &WebviewWindow<R>, had_focus: bool) -> Result<(), String> {
    window.hide().map_err(|error| error.to_string())?;
    went_away();
    #[cfg(target_os = "macos")]
    crate::background::follow_main_window(window.app_handle(), false);
    if had_focus {
        activate_previous_app();
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn activate_previous_app() {
    use core_foundation::{base::TCFType, number::CFNumber, string::CFString};
    use core_graphics::window::{
        kCGNullWindowID, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
    };
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

    let own = i64::from(std::process::id());
    let Some(list) = crate::macos_windows::WindowList::copy(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    ) else {
        return;
    };
    let (owner, layer) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
            CFString::wrap_under_get_rule(kCGWindowLayer),
        )
    };
    for info in list.entries() {
        let int = |key: &CFString| {
            info.find(key)
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| value.to_i64())
        };
        let Some(pid) = int(&owner) else { continue };
        if int(&layer) != Some(0) || pid == own {
            continue;
        }
        let Ok(pid) = i32::try_from(pid) else {
            continue;
        };
        let activated = autoreleasepool(|_| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::empty()))
        });
        if activated {
            return;
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn activate_previous_app() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::AtomicUsize};
    use tauri::Listener as _;

    #[test]
    fn only_a_program_inside_an_app_bundle_has_one_to_open() {
        let bundle = |path: &str| bundle_of(std::path::Path::new(path));
        assert_eq!(
            bundle("/Applications/Nimble.app/Contents/MacOS/nimble").as_deref(),
            Some("/Applications/Nimble.app")
        );
        assert_eq!(bundle("/repo/target/debug/nimble"), None);
        assert_eq!(bundle("/repo/Nimble.app/other/MacOS/nimble"), None);
    }

    static MAIN_WINDOW: Mutex<()> = Mutex::new(());

    #[test]
    fn a_full_screen_window_is_put_away_only_once_it_has_left_full_screen() {
        let _turn = MAIN_WINDOW
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let main = tauri::WebviewWindowBuilder::new(
            &app,
            crate::background::MAIN,
            tauri::WebviewUrl::default(),
        )
        .build()
        .unwrap();
        AWAY.store(false, Ordering::Relaxed);

        put_away_from(&main, true).unwrap();
        assert!(!AWAY.load(Ordering::Relaxed));
        left_full_screen(Instant::now());
        assert!(AWAY.load(Ordering::Relaxed));

        AWAY.store(false, Ordering::Relaxed);
        left_full_screen(Instant::now());
        assert!(!AWAY.load(Ordering::Relaxed));

        put_away_from(&main, false).unwrap();
        assert!(AWAY.swap(false, Ordering::Relaxed));
    }

    #[test]
    fn a_window_that_never_left_full_screen_is_not_put_away_by_a_later_exit() {
        let _turn = MAIN_WINDOW
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let main = tauri::WebviewWindowBuilder::new(
            &app,
            crate::background::MAIN,
            tauri::WebviewUrl::default(),
        )
        .build()
        .unwrap();
        AWAY.store(false, Ordering::Relaxed);

        put_away_from(&main, true).unwrap();
        left_full_screen(Instant::now() + FULL_SCREEN_WAIT * 2);
        left_full_screen(Instant::now());
        assert!(!AWAY.load(Ordering::Relaxed));
    }

    #[test]
    fn a_window_hidden_with_the_app_comes_back_only_when_the_user_returns_to_it() {
        let _turn = MAIN_WINDOW
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let main = tauri::WebviewWindowBuilder::new(
            &app,
            crate::background::MAIN,
            tauri::WebviewUrl::default(),
        )
        .build()
        .unwrap();

        hide_with_app(&main);
        assert!(AWAY.load(Ordering::Relaxed));
        assert!(HIDDEN_WITH_APP.load(Ordering::Relaxed));

        put_away_from(&main, false).unwrap();
        assert!(!HIDDEN_WITH_APP.load(Ordering::Relaxed));

        hide_with_app(&main);
        came_back(app.handle());
        assert!(!HIDDEN_WITH_APP.load(Ordering::Relaxed));
        assert!(!AWAY.load(Ordering::Relaxed));
    }

    #[test]
    fn a_window_shown_again_while_it_leaves_full_screen_stays() {
        let _turn = MAIN_WINDOW
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let main = tauri::WebviewWindowBuilder::new(
            &app,
            crate::background::MAIN,
            tauri::WebviewUrl::default(),
        )
        .build()
        .unwrap();
        AWAY.store(false, Ordering::Relaxed);

        put_away_from(&main, true).unwrap();
        came_back(app.handle());
        left_full_screen(Instant::now());
        assert!(!AWAY.load(Ordering::Relaxed));
    }

    /// With Tauri's own file drop handler on, macOS and Windows never tell the
    /// page about a drag, so its drag and drop does nothing.
    #[test]
    fn the_page_gets_its_own_drags() {
        let config: tauri::Config =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let main = config
            .app
            .windows
            .iter()
            .find(|window| window.label == crate::background::MAIN)
            .unwrap();
        assert!(!main.drag_drop_enabled);
    }

    #[test]
    fn the_page_hears_the_window_come_back_only_after_it_went_away() {
        let _turn = MAIN_WINDOW
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let main = tauri::WebviewWindowBuilder::new(
            &app,
            crate::background::MAIN,
            tauri::WebviewUrl::default(),
        )
        .build()
        .unwrap();
        let heard = Arc::new(AtomicUsize::new(0));
        let count = heard.clone();
        main.listen(SHOWN_EVENT, move |_| {
            count.fetch_add(1, Ordering::Relaxed);
        });

        came_back(app.handle());
        assert_eq!(heard.load(Ordering::Relaxed), 0);
        went_away();
        came_back(app.handle());
        came_back(app.handle());
        assert_eq!(heard.load(Ordering::Relaxed), 1);

        // The zone editor hides the window directly, so nothing is heard.
        main.hide().unwrap();
        came_back(app.handle());
        assert_eq!(heard.load(Ordering::Relaxed), 1);
    }

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn laptop() -> Area {
        Area {
            id: "laptop".into(),
            work_area: rect(0, 25, 1440, 875),
            tiling: rect(10, 75, 1420, 815),
            primary: true,
        }
    }

    fn external() -> Area {
        Area {
            id: "external".into(),
            work_area: rect(1440, 0, 2560, 1440),
            tiling: rect(1450, 10, 2540, 1420),
            primary: false,
        }
    }

    #[test]
    fn a_window_inside_the_tiling_area_stays_put() {
        assert_eq!(fit(rect(100, 100, 960, 640), false, &[laptop()]), None);
    }

    #[test]
    fn a_window_under_the_bar_moves_down_without_resizing() {
        assert_eq!(
            fit(rect(240, 25, 960, 640), false, &[laptop()]),
            Some(rect(240, 75, 960, 640))
        );
        assert_eq!(
            fit(rect(1000, 500, 960, 640), false, &[laptop()]),
            Some(rect(470, 250, 960, 640))
        );
    }

    #[test]
    fn a_zoomed_or_oversized_window_fills_the_tiling_area() {
        assert_eq!(
            fit(rect(0, 25, 1440, 875), false, &[laptop()]),
            Some(laptop().tiling)
        );
        assert_eq!(
            fit(rect(0, 0, 2000, 1200), false, &[laptop(), external()]),
            Some(laptop().tiling)
        );
        assert_eq!(fit(laptop().tiling, false, &[laptop()]), None);
    }

    #[test]
    fn a_window_opens_floating_in_the_middle_of_the_tiling_area() {
        assert_eq!(
            fit(rect(2000, 300, 960, 640), true, &[laptop(), external()]),
            Some(rect(1880, 195, 1680, 1050))
        );
        assert_eq!(
            fit(rect(100, 100, 960, 640), true, &[laptop()]),
            Some(rect(120, 136, 1200, 693))
        );
    }

    #[test]
    fn a_window_opening_on_a_wide_display_keeps_a_comfortable_size() {
        let wide = Area {
            id: "wide".into(),
            work_area: rect(0, 0, 5120, 1440),
            tiling: rect(10, 50, 5100, 1380),
            primary: true,
        };
        assert_eq!(
            fit(rect(100, 100, 960, 640), true, &[wide]),
            Some(rect(1720, 215, 1680, 1050))
        );
    }

    #[test]
    fn only_nimbles_own_window_joins_the_tiles_and_only_when_asked() {
        let own = std::process::id();
        HANDLE.store(42, Ordering::Relaxed);
        MANAGED.store(false, Ordering::Relaxed);
        assert!(manages(own + 1, 7));
        assert!(!manages(own, 42));
        MANAGED.store(true, Ordering::Relaxed);
        assert!(manages(own, 42));
        assert!(!manages(own, 43));
        assert!(!manages(own, 0));

        STANDALONE.store(true, Ordering::Relaxed);
        assert!(!manages(own, 42));
        assert!(manages(own + 1, 7));
        assert!(prefers_managed());

        PLACED.store(false, Ordering::Relaxed);
        assert_eq!(
            opens_on_the_monitor(&[]),
            cfg!(any(target_os = "macos", target_os = "windows"))
        );
        assert!(!opens_on_the_monitor(&[laptop()]));
        PLACED.store(true, Ordering::Relaxed);
        assert!(!opens_on_the_monitor(&[]));
        PLACED.store(false, Ordering::Relaxed);
        MANAGED.store(false, Ordering::Relaxed);
        assert!(!opens_on_the_monitor(&[]));
        MANAGED.store(true, Ordering::Relaxed);

        STANDALONE.store(false, Ordering::Relaxed);
        assert!(manages(own, 42));
        MANAGED.store(false, Ordering::Relaxed);
    }

    #[test]
    fn the_window_keeps_to_the_display_holding_its_centre() {
        assert_eq!(
            fit(rect(1400, 0, 800, 600), false, &[laptop(), external()]),
            Some(rect(1450, 10, 800, 600))
        );
    }

    #[test]
    fn an_offscreen_window_comes_back_to_the_main_display() {
        assert_eq!(
            fit(rect(-3000, 40, 960, 640), false, &[external(), laptop()]),
            Some(rect(10, 75, 960, 640))
        );
    }

    #[test]
    fn nothing_moves_without_a_usable_area() {
        assert_eq!(fit(rect(0, 0, 960, 640), false, &[]), None);
        let empty = Area {
            tiling: rect(0, 0, 0, 0),
            ..laptop()
        };
        assert_eq!(fit(rect(0, 0, 960, 640), false, &[empty]), None);
    }

    #[test]
    fn filling_remembers_the_frame_and_restoring_brings_it_back() {
        let small = rect(100, 100, 960, 640);
        assert_eq!(
            fill(small, None, &[laptop()]),
            Some((laptop().tiling, Some(small)))
        );
        assert_eq!(
            fill(laptop().tiling, Some(small), &[laptop()]),
            Some((small, None))
        );
    }

    #[test]
    fn filling_uses_the_display_holding_the_window() {
        let small = rect(2000, 300, 960, 640);
        assert_eq!(
            fill(small, None, &[laptop(), external()]),
            Some((external().tiling, Some(small)))
        );
    }

    #[test]
    fn a_filled_window_within_a_few_points_counts_as_filled() {
        let nearly = rect(11, 76, 1418, 814);
        let small = rect(100, 100, 960, 640);
        assert_eq!(fill(nearly, Some(small), &[laptop()]), Some((small, None)));
    }

    #[test]
    fn a_restored_frame_stays_inside_the_tiling_area() {
        let under_bar = rect(240, 25, 960, 640);
        assert_eq!(
            fill(laptop().tiling, Some(under_bar), &[laptop()]),
            Some((rect(240, 75, 960, 640), None))
        );
    }

    #[test]
    fn a_filled_window_with_nothing_saved_stays_put() {
        assert_eq!(fill(laptop().tiling, None, &[laptop()]), None);
        assert_eq!(fill(rect(0, 0, 960, 640), None, &[]), None);
    }

    #[test]
    fn publishing_reports_only_changes() {
        publish(Vec::new());
        assert!(publish(vec![laptop()]));
        assert!(!publish(vec![laptop()]));
        assert_eq!(areas(), vec![laptop()]);
        assert!(publish(Vec::new()));
    }
}
