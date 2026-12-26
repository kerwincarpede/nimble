use std::{
    cell::RefCell,
    mem::size_of,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
    },
};

use tauri::{AppHandle, Runtime};
use windows::{
    Win32::{
        Foundation::{ERROR_SUCCESS, HWND, LPARAM, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_BORDER_COLOR, DWMWA_CLOAKED, DwmGetWindowAttribute, DwmSetWindowAttribute,
            },
            Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        },
        System::{
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
            Threading::{GetCurrentThreadId, PROCESS_NAME_WIN32, QueryFullProcessImageNameW},
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::{
                DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
                EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND,
                EVENT_SYSTEM_MOVESIZESTART, GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow,
                GetMessageW, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
                MSG, OBJID_WINDOW, PostThreadMessageW, WINEVENT_OUTOFCONTEXT, WM_APP, WM_QUIT,
                WM_TIMER, WS_CAPTION, WS_EX_TOOLWINDOW,
            },
        },
    },
    core::{PWSTR, w},
};

use super::{Focused, Rect};
use crate::tiling::win32;

const WM_REFRESH: u32 = WM_APP + 0x4e;
pub(super) const WM_DRAW: u32 = WM_APP + 0x4f;
const WM_DROPPED: u32 = WM_APP + 0x50;
const COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
const WINDOWS_11: u32 = 22000;

static THREAD: Mutex<Option<u32>> = Mutex::new(None);
static CARRIED: AtomicBool = AtomicBool::new(false);
static BORDERED: AtomicIsize = AtomicIsize::new(0);
static BORDER_COLOR: AtomicU32 = AtomicU32::new(COLOR_DEFAULT);

pub(super) fn on_watcher_thread() -> bool {
    let current = unsafe { GetCurrentThreadId() };
    *lock(&THREAD) == Some(current)
}

pub(super) fn post_draw() {
    if let Some(id) = *lock(&THREAD) {
        let _ = unsafe { PostThreadMessageW(id, WM_DRAW, WPARAM(0), LPARAM(0)) };
    }
}

pub(super) fn wake() {
    if let Some(id) = *lock(&THREAD) {
        let _ = unsafe { PostThreadMessageW(id, WM_REFRESH, WPARAM(0), LPARAM(0)) };
    }
}

pub(super) fn carried(on: bool) {
    let was = CARRIED.swap(on, Ordering::SeqCst);
    if was
        && !on
        && let Some(id) = *lock(&THREAD)
    {
        let _ = unsafe { PostThreadMessageW(id, WM_DROPPED, WPARAM(0), LPARAM(0)) };
    }
}

pub(super) fn clear_border() {
    restore_border();
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

type BorderColor = dyn Fn(&Focused) -> Option<u32>;

struct Sink {
    report: Box<dyn Fn(Option<Focused>)>,
    drag: Box<dyn Fn(bool)>,
    border: Box<BorderColor>,
    publish: Box<dyn Fn()>,
    foreground: isize,
    moving: Option<isize>,
    last: Option<Option<Focused>>,
    identity: Identity,
}

#[derive(Debug, Default)]
struct Identity {
    key: Option<(isize, u32)>,
    app: String,
    class: String,
}

impl Identity {
    fn of(
        &mut self,
        window: isize,
        pid: u32,
        read: impl FnOnce() -> (String, String),
    ) -> (String, String) {
        if self.key != Some((window, pid)) {
            (self.app, self.class) = read();
            self.key = Some((window, pid));
        }
        (self.app.clone(), self.class.clone())
    }

    fn forget(&mut self) {
        *self = Self::default();
    }

    fn forget_window(&mut self, window: isize) {
        if self.key.is_some_and(|(cached, _)| cached == window) {
            self.forget();
        }
    }
}

fn forget_identity(window: Option<isize>) {
    SINK.with_borrow_mut(|sink| {
        if let Some(sink) = sink {
            match window {
                Some(window) => sink.identity.forget_window(window),
                None => sink.identity.forget(),
            }
        }
    });
}

fn identity(hwnd: HWND, pid: u32) -> (String, String) {
    let read = || (exe_name(pid).unwrap_or_default(), class(hwnd));
    SINK.with_borrow_mut(|sink| match sink {
        Some(sink) => sink.identity.of(hwnd.0 as isize, pid, read),
        None => read(),
    })
}

thread_local! {
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

pub(super) fn corner_radius(build: Option<u32>) -> f64 {
    if build.is_some_and(|build| build < WINDOWS_11) {
        0.0
    } else {
        8.0
    }
}

pub(super) fn build() -> Option<u32> {
    let mut value = [0_u16; 16];
    let mut size = size_of_val(&value) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    let text = String::from_utf16_lossy(&value);
    text.trim_end_matches('\0').parse().ok()
}

pub(super) fn supported() -> bool {
    true
}

pub(super) fn start<R: Runtime>(app: AppHandle<R>) {
    let mut thread = lock(&THREAD);
    if let Some(id) = *thread {
        let _ = unsafe { PostThreadMessageW(id, WM_REFRESH, WPARAM(0), LPARAM(0)) };
        return;
    }
    let (ready, started) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let id = unsafe { GetCurrentThreadId() };
        let _ = ready.send(id);
        run(app);
        let mut thread = lock(&THREAD);
        if *thread == Some(id) {
            *thread = None;
        }
    });
    *thread = started.recv().ok();
}

pub(super) fn stop() {
    if let Some(id) = lock(&THREAD).take() {
        let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
    restore_border();
}

fn run<R: Runtime>(app: AppHandle<R>) {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let report_app = app.clone();
    let drag_app = app.clone();
    let border_app = app.clone();
    let publish_app = app.clone();
    SINK.with_borrow_mut(|sink| {
        *sink = Some(Sink {
            report: Box::new(move |focused| super::report(&report_app, focused)),
            drag: Box::new(move |dragging| super::report_drag(&drag_app, dragging)),
            border: Box::new(move |focused| super::native_border(&border_app, focused)),
            publish: Box::new(move || super::publish_now(&publish_app)),
            foreground: 0,
            moving: None,
            last: None,
            identity: Identity::default(),
        });
    });
    unsafe {
        let hooks = [
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            ),
            SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_HIDE,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            ),
            SetWinEventHook(
                EVENT_OBJECT_CLOAKED,
                EVENT_OBJECT_UNCLOAKED,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            ),
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            ),
        ];
        refresh(GetForegroundWindow());
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WM_REFRESH && msg.hwnd.0.is_null() {
                SINK.with_borrow_mut(|sink| {
                    if let Some(sink) = sink {
                        sink.last = None;
                        sink.identity.forget();
                    }
                });
                refresh(GetForegroundWindow());
            } else if msg.message == WM_DRAW && msg.hwnd.0.is_null() {
                super::windows_overlay::drain();
            } else if msg.message == WM_DROPPED && msg.hwnd.0.is_null() {
                report_moving(None);
            } else if msg.message == WM_TIMER && msg.hwnd.0.is_null() {
                super::windows_overlay::tick_glide();
            } else {
                DispatchMessageW(&msg);
            }
        }
        for hook in hooks {
            if !hook.is_invalid() {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
    super::windows_overlay::clear();
    restore_border();
    SINK.with_borrow_mut(|sink| {
        if let Some(sink) = sink.take() {
            (sink.report)(None);
        }
    });
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if object != OBJID_WINDOW.0 {
        return;
    }
    let (foreground, held) = SINK.with_borrow(|sink| {
        sink.as_ref()
            .map_or((0, None), |sink| (sink.foreground, sink.moving))
    });
    let ours = hwnd.0 as isize == foreground;
    match event {
        EVENT_SYSTEM_FOREGROUND => forget_identity(None),
        EVENT_OBJECT_DESTROY => forget_identity(Some(hwnd.0 as isize)),
        _ => {}
    }
    let carried = CARRIED.load(Ordering::SeqCst);
    if let Some(moving) = moving_after(event, hwnd.0 as isize, foreground, held, carried) {
        report_moving(moving);
    }
    match event {
        EVENT_SYSTEM_FOREGROUND => refresh(hwnd),
        EVENT_SYSTEM_MINIMIZEEND => refresh(unsafe { GetForegroundWindow() }),
        EVENT_SYSTEM_MOVESIZEEND if ours => refresh(hwnd),
        EVENT_SYSTEM_MINIMIZESTART | EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE if ours => {
            refresh(unsafe { GetForegroundWindow() })
        }
        EVENT_OBJECT_LOCATIONCHANGE | EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED if ours => {
            refresh(hwnd)
        }
        _ => {}
    }
}

fn moving_after(
    event: u32,
    window: isize,
    foreground: isize,
    held: Option<isize>,
    carried: bool,
) -> Option<Option<isize>> {
    let ours = window == foreground;
    match event {
        EVENT_SYSTEM_MOVESIZESTART if ours => Some(Some(window)),
        EVENT_OBJECT_LOCATIONCHANGE if ours && carried => Some(Some(window)),
        EVENT_SYSTEM_MOVESIZEEND => Some(None),
        EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE if held == Some(window) => Some(None),
        _ => None,
    }
}

fn report_moving(moving: Option<isize>) {
    SINK.with_borrow_mut(|sink| {
        if let Some(sink) = sink {
            sink.moving = moving;
        }
    });
    SINK.with_borrow(|sink| {
        if let Some(sink) = sink {
            (sink.drag)(moving.is_some());
        }
    });
}

fn follow(hwnd: HWND) {
    SINK.with_borrow_mut(|sink| {
        if let Some(sink) = sink {
            sink.foreground = hwnd.0 as isize;
        }
    });
}

fn refresh(hwnd: HWND) {
    let layout = super::layout_refresh();
    let hidden = layout.is_none() && super::layout_hidden();
    refresh_during(hwnd, layout, hidden);
}

fn refresh_during(hwnd: HWND, layout: Option<u64>, hidden: bool) {
    follow(hwnd);
    if hidden {
        restore_border();
        super::report_native(false);
        return;
    }
    let focused = if hwnd.0.is_null() {
        None
    } else {
        describe(hwnd)
    };
    if let Some(generation) = layout
        && !super::take_layout(generation, focused.clone())
    {
        return;
    }
    let border = focused.as_ref().and_then(|focused| {
        SINK.with_borrow(|sink| sink.as_ref().and_then(|sink| (sink.border)(focused)))
    });
    let previous = BORDERED.load(Ordering::SeqCst);
    if previous != 0 && (previous != hwnd.0 as isize || border.is_none()) {
        restore_border();
    }
    let native = border.is_some_and(|color| {
        if previous == hwnd.0 as isize && BORDER_COLOR.load(Ordering::SeqCst) == color {
            return true;
        }
        if set_border(hwnd, color) {
            BORDER_COLOR.store(color, Ordering::SeqCst);
            true
        } else {
            false
        }
    });
    if native {
        BORDERED.store(hwnd.0 as isize, Ordering::SeqCst);
    }
    super::report_native(native);
    let mut report_focus = None;
    SINK.with_borrow_mut(|sink| {
        if let Some(sink) = sink {
            if layout.is_some() {
                sink.last = Some(focused);
            } else if sink.last.as_ref() != Some(&focused) {
                sink.last = Some(focused.clone());
                report_focus = Some(focused);
            }
        }
    });
    if layout.is_some() {
        SINK.with_borrow(|sink| {
            if let Some(sink) = sink {
                (sink.publish)();
            }
        });
    } else if let Some(focused) = report_focus {
        SINK.with_borrow(|sink| {
            if let Some(sink) = sink {
                (sink.report)(focused);
            }
        });
    }
}

fn set_border(hwnd: HWND, color: u32) -> bool {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const color).cast(),
            size_of::<u32>() as u32,
        )
    }
    .is_ok()
}

fn restore_border() {
    let previous = BORDERED.swap(0, Ordering::SeqCst);
    BORDER_COLOR.store(COLOR_DEFAULT, Ordering::SeqCst);
    if previous != 0 {
        let _ = set_border(HWND(previous as *mut _), COLOR_DEFAULT);
    }
}

fn describe(hwnd: HWND) -> Option<Focused> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || cloaked(hwnd) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
        let (app, class) = identity(hwnd, pid);
        let extended = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let panel = pid == std::process::id() && extended & WS_EX_TOOLWINDOW.0 != 0;
        if unmarked(&class, panel) {
            return None;
        }
        let captioned = GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        let bounds = crate::win32_window::visible_bounds(hwnd)?;
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let screen = GetMonitorInfoW(monitor, &raw mut info)
            .as_bool()
            .then_some(edges(info.rcMonitor));
        let window = edges(bounds);
        Some(Focused {
            full_screen: screen.is_some_and(|screen| covers(window, screen))
                && leaves_its_tile(&class, captioned),
            rect: to_logical(window, 1.0),
            app,
            app_name: String::new(),
            title: if pid == std::process::id() {
                title(hwnd)
            } else {
                String::new()
            },
            pid,
            window: hwnd.0 as usize as u64,
            corner_radius: None,
        })
    }
}

fn class(hwnd: HWND) -> String {
    crate::win32_window::class_name(hwnd)
}

pub(crate) fn dialog(class: &str) -> bool {
    class == "#32770"
}

fn unmarked(class: &str, own_panel: bool) -> bool {
    own_panel || dialog(class) || win32::part_of_shell(class)
}

fn leaves_its_tile(class: &str, captioned: bool) -> bool {
    !captioned || class == win32::APP_FRAME
}

fn cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    read.is_ok() && cloaked != 0
}

fn title(hwnd: HWND) -> String {
    crate::win32_window::title(hwnd, &mut [0; 512])
}

fn exe_name(pid: u32) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    let path = unsafe {
        let handle = crate::win32_handle::open_process(pid)?;
        let read = QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        drop(handle);
        read.ok()?;
        String::from_utf16_lossy(&buffer[..size as usize])
    };
    Some(file_name(&path).to_owned())
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn edges(rect: RECT) -> (i32, i32, i32, i32) {
    (rect.left, rect.top, rect.right, rect.bottom)
}

pub(crate) fn covers(window: (i32, i32, i32, i32), monitor: (i32, i32, i32, i32)) -> bool {
    window.0 <= monitor.0 && window.1 <= monitor.1 && window.2 >= monitor.2 && window.3 >= monitor.3
}

pub(crate) fn to_logical(edges: (i32, i32, i32, i32), scale: f64) -> Rect {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let (left, top, right, bottom) = edges;
    Rect {
        x: f64::from(left) / scale,
        y: f64::from(top) / scale,
        width: f64::from(right - left).max(0.0) / scale,
        height: f64::from(bottom - top).max(0.0) / scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_full_screen_only_when_it_covers_its_monitor() {
        let monitor = (0, 0, 1920, 1080);
        assert!(covers((0, 0, 1920, 1080), monitor));
        assert!(covers((-8, -8, 1928, 1088), monitor));
        assert!(!covers((0, 0, 1920, 1040), monitor));
        assert!(!covers((1920, 0, 3840, 1080), monitor));
    }

    #[test]
    fn physical_edges_become_points_by_the_monitor_s_scale() {
        assert_eq!(
            to_logical((300, 150, 1500, 1050), 1.5),
            Rect {
                x: 200.0,
                y: 100.0,
                width: 800.0,
                height: 600.0
            }
        );
        assert_eq!(to_logical((10, 10, 5, 5), 0.0).width, 0.0);
    }

    #[test]
    fn automatic_roundness_is_square_on_windows_10_and_rounded_on_windows_11() {
        assert_eq!(corner_radius(Some(19045)), 0.0);
        assert_eq!(corner_radius(Some(22000)), 8.0);
        assert_eq!(corner_radius(Some(26100)), 8.0);
        assert_eq!(corner_radius(None), 8.0);
        assert!(build().is_some_and(|build| build >= 10240));
    }

    #[test]
    fn dialog_boxes_get_no_mark() {
        assert!(dialog("#32770"));
        for class in [
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "Progman",
            "WorkerW",
        ] {
            assert!(unmarked(class, false), "{class}");
        }
        assert!(unmarked("Tauri Window", true), "the Workspace bar");
        assert!(!unmarked("Tauri Window", false), "Nimble's own window");
        assert!(!leaves_its_tile("Notepad", true), "a lone tile");
        assert!(leaves_its_tile("Chrome_WidgetWin_1", false));
        assert!(leaves_its_tile(win32::APP_FRAME, true));
        assert!(!dialog("Chrome_WidgetWin_1"));
        assert!(!dialog("Notepad"));
    }

    #[test]
    fn a_window_moves_until_it_is_let_go_or_closes() {
        let front = 7;
        for start in [EVENT_SYSTEM_MOVESIZESTART, EVENT_OBJECT_LOCATIONCHANGE] {
            assert_eq!(moving_after(start, 7, front, None, true), Some(Some(7)));
            assert_eq!(moving_after(start, 8, front, None, true), None);
        }
        let placed = moving_after(EVENT_OBJECT_LOCATIONCHANGE, 7, front, None, false);
        assert_eq!(placed, None, "a window an app or Nimble places");
        let let_go = moving_after(EVENT_SYSTEM_MOVESIZEEND, 7, 8, Some(7), false);
        assert_eq!(let_go, Some(None), "after another window took focus");
        for gone in [EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE] {
            for front in [7, 8] {
                assert_eq!(moving_after(gone, 7, front, Some(7), false), Some(None));
            }
            assert_eq!(moving_after(gone, 8, front, Some(7), false), None);
        }
    }

    #[test]
    fn the_window_that_took_focus_is_followed_while_a_layout_change_hides_the_mark() {
        SINK.set(Some(Sink {
            report: Box::new(|_| {}),
            drag: Box::new(|_| {}),
            border: Box::new(|_| None),
            publish: Box::new(|| {}),
            foreground: 7,
            moving: None,
            last: None,
            identity: Identity::default(),
        }));
        refresh_during(HWND(9 as *mut _), None, true);
        assert_eq!(SINK.take().map(|sink| sink.foreground), Some(9));
    }

    #[test]
    fn moving_the_same_window_reads_its_process_only_once() {
        let mut identity = Identity::default();
        let reads = std::cell::Cell::new(0);
        let read = |app: &str| {
            reads.set(reads.get() + 1);
            (app.to_owned(), "Notepad".to_owned())
        };
        for _ in 0..60 {
            assert_eq!(
                identity.of(7, 42, || read("notepad.exe")),
                ("notepad.exe".to_owned(), "Notepad".to_owned())
            );
        }
        assert_eq!(reads.get(), 1);
        assert_eq!(identity.of(8, 42, || read("other.exe")).0, "other.exe");
        assert_eq!(identity.of(8, 43, || read("reused.exe")).0, "reused.exe");
        assert_eq!(reads.get(), 3);
    }

    #[test]
    fn a_new_foreground_or_a_destroyed_window_forgets_its_process() {
        let mut identity = Identity::default();
        let reads = std::cell::Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            ("code.exe".to_owned(), "Chrome_WidgetWin_1".to_owned())
        };
        identity.of(7, 42, read);
        identity.forget_window(9);
        identity.of(7, 42, read);
        assert_eq!(reads.get(), 1);
        identity.forget_window(7);
        identity.of(7, 42, read);
        assert_eq!(reads.get(), 2);
        identity.forget();
        identity.of(7, 42, read);
        assert_eq!(reads.get(), 3);
    }

    #[test]
    fn the_app_is_the_executable_s_file_name() {
        assert_eq!(file_name(r"C:\Program Files\Code\Code.exe"), "Code.exe");
        assert_eq!(file_name("notepad.exe"), "notepad.exe");
    }
}
