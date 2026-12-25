//! Window management on Windows through documented Win32 calls.
//!
//! Windows are identified by their handle, which stays valid for the window's
//! lifetime. Each handle is checked against its process and the process start
//! time, so a reused handle is never taken for the old window.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    convert::Infallible,
    mem::size_of,
    sync::{
        LazyLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWM_CLOAKED_SHELL, DWMWA_CLOAKED, DWMWA_TRANSITIONS_FORCEDISABLED,
                DwmGetWindowAttribute, DwmSetWindowAttribute,
            },
            Gdi::{
                EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
                MONITORINFO, MonitorFromRect, MonitorFromWindow,
            },
        },
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            SystemInformation::GetTickCount,
            Threading::{GetCurrentProcess, GetProcessTimes, OpenProcessToken},
        },
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_MBUTTON,
                VK_RBUTTON,
            },
            Shell::{IVirtualDesktopManager, VirtualDesktopManager},
            WindowsAndMessaging::{
                EnumWindows, GA_PARENT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor,
                GetCursorPos, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindow,
                GetWindowLongW, GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId,
                HWND_TOP, InternalGetWindowText, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
                PostMessageW, SM_CXBORDER, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, SMTO_ABORTIFHUNG,
                SW_MINIMIZE, SW_RESTORE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
                SendMessageTimeoutW, SetCursorPos, SetWindowPos, ShowWindowAsync, WINDOWPLACEMENT,
                WM_CLOSE, WM_NULL, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_THICKFRAME,
            },
        },
    },
    core::{BOOL, s, w},
};

use super::{
    Desktop, FocusedWindowApp, Hiding, Move, Observed, Support, TOLERANCE, WindowHandle,
    WindowTraits,
    animation::AnimationConfig,
    built_in::lasting_title,
    glide::Glides,
    isolation::{Identity, IdentityError, Topology},
    tree::{Rect, WindowId},
    win32::{self, Asked, Candidate, Insets},
    win32_drag::{carried_frame, held_by_hand, picked_up},
    win32_glide::{Flying, Landed, Win32Glider, reduced_motion},
};
use crate::{
    backoff::{self, Rest, SystemClock},
    runtime::action::AppId,
};

const SETTLE: Rest = Rest {
    hold: Duration::from_millis(60),
    limit: Duration::from_millis(600),
    poll: Duration::from_millis(15),
};

#[derive(Clone)]
struct Known {
    pid: u32,
    started: (u64, u64),
    app: Option<AppId>,
    name: String,
    class: String,
    title: String,
    elevated: bool,
}

pub(crate) struct Win32Desktop {
    known: BTreeMap<WindowId, Known>,
    /// Windows Nimble minimised to hide another Workspace. They stay in the
    /// window list while minimised; windows the user minimised do not.
    hidden: BTreeSet<WindowId>,
    /// Names the administrator apps the last scan left floating.
    elevated_note: Option<String>,
    elevated_self: bool,
    /// Each window's invisible borders when last shown, to report a
    /// minimised window's restored frame.
    insets: std::cell::RefCell<BTreeMap<WindowId, win32::Insets>>,
    /// Windows the last scan found filling their monitor without a frame.
    covering: BTreeSet<WindowId>,
    glides: Glides<Win32Glider>,
    placed: BTreeMap<WindowId, Rect>,
    asked: BTreeMap<WindowId, Asked>,
    heading: BTreeMap<WindowId, Rect>,
    app: Option<tauri::AppHandle>,
}

/// The documented virtual desktop manager, opened for one scan on the calling
/// thread, since the manager's tiler is used from more than one thread.
struct VirtualDesktops {
    manager: Option<IVirtualDesktopManager>,
    entered: bool,
}

impl VirtualDesktops {
    fn open() -> Self {
        let entered = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let manager =
            unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER) }.ok();
        Self { manager, entered }
    }

    fn current(&self, window: HWND) -> bool {
        self.manager.as_ref().is_none_or(|desktops| unsafe {
            desktops
                .IsWindowOnCurrentVirtualDesktop(window)
                .map_or(true, |current| current.as_bool())
        })
    }
}

impl Drop for VirtualDesktops {
    fn drop(&mut self) {
        self.manager = None;
        if self.entered {
            unsafe { CoUninitialize() };
        }
    }
}

impl Win32Desktop {
    pub(crate) fn new() -> Self {
        Self {
            known: BTreeMap::new(),
            hidden: BTreeSet::new(),
            elevated_note: None,
            insets: std::cell::RefCell::new(BTreeMap::new()),
            covering: BTreeSet::new(),
            glides: Glides::new(Win32Glider),
            placed: BTreeMap::new(),
            asked: BTreeMap::new(),
            heading: BTreeMap::new(),
            elevated_self: process_elevated(unsafe { GetCurrentProcess() }).unwrap_or(false),
            app: None,
        }
    }

    pub(crate) fn with_app(app: tauri::AppHandle) -> Self {
        Self {
            app: Some(app),
            ..Self::new()
        }
    }

    fn candidate(desktops: Option<&VirtualDesktops>, window: HWND, pid: u32) -> Candidate {
        unsafe {
            let visible = IsWindowVisible(window).as_bool();
            let iconic = IsIconic(window).as_bool();
            let own_process = !crate::main_window::manages(pid, window.0 as isize as u64);
            let style = GetWindowLongW(window, GWL_STYLE) as u32;
            let extended = GetWindowLongW(window, GWL_EXSTYLE) as u32;
            let parent = GetAncestor(window, GA_PARENT);
            let child =
                style & WS_CHILD.0 != 0 || (!parent.is_invalid() && parent != GetDesktopWindow());
            let tool_window = extended & WS_EX_TOOLWINDOW.0 != 0;
            let no_activate = extended & WS_EX_NOACTIVATE.0 != 0;
            let app_window = extended & WS_EX_APPWINDOW.0 != 0;
            let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
            if own_process || child || tool_window || (!app_window && (owned || no_activate)) {
                return Candidate {
                    visible,
                    iconic,
                    cloaked: 0,
                    on_current_desktop: true,
                    owned,
                    tool_window,
                    no_activate,
                    app_window,
                    child,
                    titled: false,
                    class: String::new(),
                    own_process,
                    elevated: false,
                };
            }
            let titled = titled(window);
            if !app_window && !titled {
                return Candidate {
                    visible,
                    iconic,
                    cloaked: 0,
                    on_current_desktop: true,
                    owned,
                    tool_window,
                    no_activate,
                    app_window,
                    child,
                    titled,
                    class: String::new(),
                    own_process,
                    elevated: false,
                };
            }
            let class = class_name(window);
            if win32::part_of_shell(&class) {
                return Candidate {
                    visible,
                    iconic,
                    cloaked: 0,
                    on_current_desktop: true,
                    owned,
                    tool_window,
                    no_activate,
                    app_window,
                    child,
                    titled,
                    class,
                    own_process,
                    elevated: false,
                };
            }
            let cloaked = cloak(window);
            let elsewhere = cloaked & !DWM_CLOAKED_SHELL == 0 && (cloaked != 0 || iconic);
            let on_current_desktop = if !elsewhere {
                true
            } else {
                match desktops {
                    Some(desktops) => desktops.current(window),
                    None if iconic => true,
                    None => VirtualDesktops::open().current(window),
                }
            };
            Candidate {
                visible,
                iconic,
                cloaked,
                on_current_desktop,
                owned,
                tool_window,
                no_activate,
                app_window,
                child,
                titled,
                class,
                own_process,
                elevated: false,
            }
        }
    }

    fn learn_with_starts(
        &mut self,
        window: HWND,
        pid: u32,
        starts: &mut HashMap<u32, Option<(u64, u64)>>,
    ) -> Option<Known> {
        let id = id_of(window);
        let started = (*starts.entry(pid).or_insert_with(|| process_start(pid)))?;
        if let Some(known) = self.known.get_mut(&id)
            && known.pid == pid
            && known.started == started
            && win32::app_settled(&known.class, known.app.as_ref())
        {
            known.title = lasting_title(&known.title, window_title(window));
            return Some(known.clone());
        }
        let class = class_name(window);
        let frame_app = (class == win32::APP_FRAME)
            .then(|| crate::workspace::app_of_frame(window))
            .flatten();
        let app = frame_app.or_else(|| crate::workspace::app_of_pid(pid));
        let known = Known {
            pid,
            started,
            name: app.as_ref().map_or_else(String::new, win32::app_name),
            app,
            class,
            title: window_title(window),
            elevated: !self.elevated_self && pid_elevated(pid),
        };
        if self
            .known
            .insert(id, known.clone())
            .is_some_and(|old| (old.pid, old.started) != (pid, started))
        {
            self.asked.remove(&id);
        }
        Some(known)
    }

    fn learn(&mut self, window: HWND, pid: u32) -> Option<Known> {
        self.learn_with_starts(window, pid, &mut HashMap::new())
    }

    fn scan(&mut self) -> Vec<(HWND, Known)> {
        self.scan_all().0
    }

    fn scan_all(&mut self) -> (Vec<(HWND, Known)>, BTreeSet<WindowId>) {
        let mut windows: Vec<HWND> = Vec::new();
        let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
        let desktops = VirtualDesktops::open();
        let mut scan = win32::Scan::default();
        let mut live = BTreeSet::new();
        let mut starts = HashMap::new();
        for window in windows {
            let pid = window_pid(window);
            if pid == 0 {
                continue;
            }
            let id = id_of(window);
            let mut hidden = self.hidden.contains(&id);
            if !hidden && !unsafe { IsWindowVisible(window) }.as_bool() {
                continue;
            }
            let mut candidate = Self::candidate(Some(&desktops), window, pid);
            if !candidate.recoverable(hidden) {
                continue;
            }
            let Some(known) = self.learn_with_starts(window, pid, &mut starts) else {
                continue;
            };
            candidate.elevated = known.elevated;
            if !known.elevated {
                live.insert(id);
            }
            let iconic = self
                .asked
                .get(&id)
                .and_then(|asked| asked.minimise)
                .unwrap_or(candidate.iconic);
            if hidden && !win32::still_hidden(iconic, candidate.visible) {
                self.hidden.remove(&id);
                hidden = false;
            }
            let app = known.name.clone();
            scan.add(&app, (window, known), &candidate, iconic, hidden);
        }
        self.elevated_note = scan.note();
        (scan.listed, live)
    }

    /// The visible frame of a shown window, or the one a minimised window
    /// will come back to, so a frame Nimble sets reads back the same way
    /// before and after it minimises the window.
    fn frame(&self, window: HWND) -> Option<Rect> {
        self.asked
            .get(&id_of(window))
            .and_then(|asked| asked.frame)
            .or_else(|| self.real_frame(window))
    }

    fn real_frame(&self, window: HWND) -> Option<Rect> {
        if !unsafe { IsIconic(window) }.as_bool() {
            let outer = outer_frame(window)?;
            let visible = visible_frame(window).unwrap_or(outer);
            self.insets
                .borrow_mut()
                .insert(id_of(window), win32::Insets::between(outer, visible));
            return Some(visible);
        }
        normal_frame(window, self.last_insets(window))
    }

    fn last_insets(&self, window: HWND) -> Insets {
        self.insets
            .borrow()
            .get(&id_of(window))
            .copied()
            .unwrap_or_else(|| resize_border(window))
    }

    fn hidden_now(&self, id: WindowId, window: HWND) -> bool {
        self.asked
            .get(&id)
            .and_then(|asked| asked.minimise)
            .unwrap_or_else(|| out_of_sight(window))
    }

    fn send(&mut self, change: Move, gliding: bool) -> Option<Sent> {
        let window = self.handle(change.id).ok()?;
        let from = outer_frame(window)?;
        let arranged = arranged(window);
        let insets = if arranged {
            let _ = unsafe { ShowWindowAsync(window, SW_SHOWNOACTIVATE) };
            resize_border(window)
        } else if unsafe { IsIconic(window) }.as_bool() {
            self.last_insets(window)
        } else {
            Insets::between(from, visible_frame(window).unwrap_or(from))
        };
        move_outer(window, insets.outer(change.frame));
        self.placed.remove(&change.id);
        self.heading.remove(&change.id);
        if let Some(asked) = self.asked.get_mut(&change.id) {
            asked.place(change.frame);
            return None;
        }
        Some(Sent {
            id: change.id,
            window,
            frame: change.frame,
            insets,
            from,
            moves_once: !arranged && !gliding,
        })
    }

    fn arrive(&mut self, sent: &[Sent]) {
        let mut left: Vec<&Sent> = sent.iter().collect();
        if all_within(PROMPT, &mut left, |sent| sent.arrived()) {
            return;
        }
        let deadline = Instant::now() + ANSWER;
        left.retain(|sent| {
            let budget = deadline.saturating_duration_since(Instant::now());
            let answered = answers(sent.window, budget);
            if !answered {
                self.asked.entry(sent.id).or_default().place(sent.frame);
            }
            answered
        });
        all_within(PROMPT, &mut left, |sent| sent.arrived());
    }

    fn show_all(&mut self, windows: &[(WindowId, HWND)], minimise: bool) {
        for &(id, window) in windows {
            let command = match win32::showing(minimise, crate::foreground::is_front(window)) {
                win32::Showing::Restore => SW_SHOWNOACTIVATE,
                win32::Showing::Minimise => SW_SHOWMINNOACTIVE,
                win32::Showing::MinimiseFront => SW_MINIMIZE,
            };
            // Skip the animation for this window only. The system-wide setting
            // would stay changed if Nimble were killed.
            set_transitions(window, false);
            let _ = unsafe { ShowWindowAsync(window, command) };
            if minimise {
                self.hidden.insert(id);
            } else {
                self.hidden.remove(&id);
            }
            if let Some(asked) = self.asked.get_mut(&id) {
                asked.show(minimise);
            }
        }
        let mut left = windows.to_vec();
        left.retain(|(id, _)| !self.asked.contains_key(id));
        let done = |&(_, window): &(WindowId, HWND)| out_of_sight(window) == minimise;
        all_within(ANSWER, &mut left, done);
        for (id, _) in left {
            self.asked.entry(id).or_default().show(minimise);
        }
        let deadline = Instant::now() + ANSWER;
        for &(id, window) in windows {
            if !self.asked.contains_key(&id) {
                answers(window, deadline.saturating_duration_since(Instant::now()));
            }
            set_transitions(window, true);
        }
    }

    fn settle_asked(&mut self) {
        for (id, mut asked) in std::mem::take(&mut self.asked) {
            let Ok(window) = self.handle(id) else {
                continue;
            };
            if !answers(window, GLANCE) {
                self.asked.insert(id, asked);
                continue;
            }
            let frame = self.real_frame(window);
            if !asked.settled(out_of_sight(window), frame) {
                self.asked.insert(id, asked);
            } else if let Some(wanted) = asked.frame
                && frame.is_some_and(|frame| frame.near(wanted, TOLERANCE))
            {
                self.placed.insert(id, wanted);
            }
        }
    }

    fn handle(&self, id: WindowId) -> Result<HWND, String> {
        let window = hwnd(id);
        let known = self
            .known
            .get(&id)
            .ok_or("The window is no longer known.")?;
        if !unsafe { IsWindow(Some(window)) }.as_bool()
            || window_pid(window) != known.pid
            || process_start(known.pid) != Some(known.started)
        {
            return Err("The window closed.".into());
        }
        Ok(window)
    }

    fn managed(&self, id: WindowId) -> Option<&Known> {
        self.known.get(&id).filter(|known| !known.elevated)
    }

    fn managed_owner(&self, window: HWND) -> Option<WindowId> {
        std::iter::successors(Some(window), |window| {
            unsafe { GetWindow(*window, GW_OWNER) }
                .ok()
                .filter(|owner| !owner.is_invalid())
        })
        .map(id_of)
        .find(|id| self.managed(*id).is_some())
    }

    fn app_in(&self, window: HWND) -> FocusedWindowApp {
        let managed = self.managed_owner(window);
        let id = managed.unwrap_or_else(|| id_of(window));
        let app = self.known.get(&id).map_or_else(
            || crate::workspace::app_of_pid(window_pid(window)),
            |known| known.app.clone(),
        );
        FocusedWindowApp {
            window: managed,
            name: app.as_ref().map(win32::app_name),
            bundle_id: None,
            app_ids: app.into_iter().collect(),
        }
    }

    fn observed(id: WindowId, known: &Known, frame: Rect) -> Observed {
        Observed {
            id,
            bundle_id: None,
            app_ids: known.app.iter().cloned().collect(),
            app_name: known.name.as_str().into(),
            traits: WindowTraits {
                class: known.class.clone(),
                title: known.title.clone(),
                fixed_size: frame_style(hwnd(id)).fixed_size(),
                // The class Windows gives its standard dialogs.
                dialog: known.class == "#32770",
            },
            frame,
        }
    }
}

impl Desktop for Win32Desktop {
    fn support(&self) -> Support {
        Support {
            management: true,
            layout: true,
            drag: true,
            animation: true,
            automation: true,
        }
    }

    fn covering(&self) -> BTreeSet<WindowId> {
        self.covering.clone()
    }

    fn resized_by_hand(&self) -> Option<BTreeSet<WindowId>> {
        held_by_hand()
    }

    fn hiding(&self) -> Hiding {
        Hiding::Minimise
    }

    fn minimised(&self, id: WindowId) -> Result<bool, String> {
        let window = self.handle(id)?;
        Ok(self.hidden_now(id, window))
    }

    fn set_minimised(&mut self, id: WindowId, minimise: bool) -> Result<(), String> {
        self.set_all_minimised(&[id], minimise)
    }

    fn set_all_minimised(&mut self, ids: &[WindowId], minimise: bool) -> Result<(), String> {
        let windows = ids
            .iter()
            .map(|&id| self.handle(id).map(|window| (id, window)))
            .collect::<Result<Vec<_>, String>>()?;
        drop(self.glides.stop(ids.iter().copied()));
        let (front, others): (Vec<_>, Vec<_>) = windows
            .into_iter()
            .partition(|&(_, window)| crate::foreground::is_front(window));
        self.show_all(&others, minimise);
        self.show_all(&front, minimise);
        Ok(())
    }

    fn settle(&mut self) -> Result<bool, String> {
        self.glides.land(SETTLE.limit);
        let shown: Vec<HWND> = self.scan().into_iter().map(|(window, _)| window).collect();
        let frames = || -> Result<Vec<_>, Infallible> {
            Ok(shown.iter().map(|&window| self.frame(window)).collect())
        };
        let Ok(()) = backoff::wait_still(&SystemClock, &SETTLE, frames);
        Ok(true)
    }

    fn window_handles(&self) -> Vec<(WindowId, WindowHandle)> {
        self.known
            .keys()
            .map(|&id| (id, WindowHandle::new(id)))
            .collect()
    }

    fn identify(&mut self, pid: i32, window: &WindowHandle) -> Result<WindowId, String> {
        let id = *window
            .native::<WindowId>()
            .ok_or("Window identity is unavailable.")?;
        let pid = u32::try_from(pid).map_err(|_| "Window identity is unavailable.")?;
        self.learn(hwnd(id), pid)
            .ok_or("Window identity is unavailable.")?;
        Ok(id)
    }

    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        self.settle_asked();
        let (windows, live) = self.scan_all();
        self.known
            .retain(|id, known| known.elevated || live.contains(id));
        self.hidden.retain(|id| live.contains(id));
        self.insets.get_mut().retain(|id, _| live.contains(id));
        self.placed.retain(|id, _| live.contains(id));
        self.asked.retain(|id, _| live.contains(id));
        self.heading.retain(|id, _| live.contains(id));
        let maximised_tile = |window: HWND| {
            self.placed.contains_key(&id_of(window)) && unsafe { IsZoomed(window) }.as_bool()
        };
        self.covering = windows
            .iter()
            .map(|(window, _)| *window)
            .filter(|window| covers_monitor(*window) || maximised_tile(*window))
            .map(id_of)
            .collect();
        Ok(windows
            .into_iter()
            .filter_map(|(window, known)| {
                Some(Self::observed(id_of(window), &known, self.frame(window)?))
            })
            .collect())
    }

    fn complete_windows(&mut self) -> Result<Vec<Observed>, String> {
        self.glides.land(SETTLE.limit);
        self.windows()
    }

    fn focused(&self) -> Result<WindowId, String> {
        let window = unsafe { GetForegroundWindow() };
        self.managed_owner(window)
            .ok_or_else(|| "No eligible focused window.".into())
    }

    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        let window = unsafe { GetForegroundWindow() };
        if window.is_invalid() {
            return None;
        }
        Some(self.app_in(window))
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        let mut point = POINT::default();
        unsafe { GetCursorPos(&raw mut point) }.ok()?;
        Some((point.x, point.y))
    }

    fn pointer_moves(&self) -> Result<(), String> {
        Ok(())
    }

    fn focus_follows_pointer(&self) -> bool {
        true
    }

    fn key_down(&self) -> bool {
        key_down()
    }

    fn pointer_holds(&self, at: (i32, i32)) -> super::pointer::Holds {
        let under = window_under(at);
        let over_nimble = under.is_some_and(|window| window_pid(window) == std::process::id());
        super::pointer::Holds {
            surface: menu_open() || over_nimble,
            covered: !under.is_some_and(|window| self.managed(id_of(window)).is_some()),
            ..Default::default()
        }
    }

    fn move_pointer(&self, (x, y): (i32, i32)) -> Result<(), String> {
        unsafe { SetCursorPos(x, y) }
            .map_err(|error| format!("Windows refused to move the pointer. {error}"))
    }

    fn button_down(&self) -> bool {
        // The move key's hook swallows the press, so the keys never see it.
        super::pointer::dragging()
            || [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
                .into_iter()
                .any(|button| unsafe { GetAsyncKeyState(i32::from(button.0)) } < 0)
    }

    fn window_number(&self, id: WindowId) -> Option<u32> {
        self.known.get(&id).and_then(|_| u32::try_from(id).ok())
    }

    fn frontmost(&self, candidates: &[WindowId]) -> Option<WindowId> {
        let mut windows: Vec<HWND> = Vec::new();
        let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
        windows
            .into_iter()
            .map(id_of)
            .find(|id| candidates.contains(id))
    }

    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        self.frame(self.handle(id)?)
            .ok_or_else(|| "Window frame is unavailable.".into())
    }

    fn drag_frame(&self, id: WindowId) -> Option<Rect> {
        self.live_frame(id).ok().map(|live| carried_frame(id, live))
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        let window = self.handle(id)?;
        let restoring = self.asked.get(&id).and_then(|asked| asked.minimise) == Some(false);
        if !restoring && unsafe { IsIconic(window) }.as_bool() {
            let _ = unsafe { ShowWindowAsync(window, SW_RESTORE) };
            backoff::wait_until(
                || !unsafe { IsIconic(window) }.as_bool(),
                ANSWER,
                backoff::FIRST_STEP,
            );
        }
        // Windows may refuse focus while another app holds the foreground
        // lock; `activate` uses the documented ways around it and reports
        // whether the window came to the front.
        if crate::foreground::is_front(window) {
            self.raise(id)?;
        }
        if crate::foreground::activate(window) {
            Ok(())
        } else {
            Err("Windows kept another window in front.".into())
        }
    }

    fn focus_desktop(&self) {
        let shell = unsafe { GetShellWindow() };
        if !shell.is_invalid() {
            crate::foreground::activate(shell);
        }
    }

    fn raise(&self, id: WindowId) -> Result<(), String> {
        let window = self.handle(id)?;
        if self.asked.contains_key(&id) || !answers(window, ANSWER) {
            return Ok(());
        }
        unsafe {
            SetWindowPos(
                window,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            )
        }
        .map_err(|error| format!("Windows did not raise the window. {error}"))
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        let window = self.handle(id)?;
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .map_err(|error| format!("Windows did not close the window. {error}"))
    }

    fn unmanaged_note(&self) -> Option<String> {
        self.elevated_note.clone()
    }

    fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        Some(self.known.keys().copied().collect())
    }

    fn isolation_topology(&self) -> Result<Topology, String> {
        display_topology()
    }

    fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
        let known = self.known.get(&id).ok_or(IdentityError::Window {
            number: None,
            reason: "This window has no recoverable identity.",
        })?;
        let number = u32::try_from(id).map_err(|_| IdentityError::Window {
            number: None,
            reason: "This window has no recoverable identity.",
        })?;
        self.handle(id).map_err(|_| IdentityError::Window {
            number: Some(number),
            reason: "The window closed.",
        })?;
        Ok(Identity {
            pid: known.pid as i32,
            started: known.started,
            bundle_id: known
                .app
                .as_ref()
                .map(crate::workspace::app_key)
                .unwrap_or_default(),
            identifier: known.class.clone(),
            number,
        })
    }

    fn resolve_isolation(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        let id = WindowId::from(identity.number);
        let window = hwnd(id);
        let pid = u32::try_from(identity.pid).unwrap_or_default();
        if !unsafe { IsWindow(Some(window)) }.as_bool()
            || window_pid(window) != pid
            || process_start(pid) != Some(identity.started)
            || class_name(window) != identity.identifier
            || !Self::candidate(None, window, pid).recoverable(true)
        {
            return Ok(None);
        }
        let Some(_) = self.learn(window, pid) else {
            return Ok(None);
        };
        // A window recovery recorded and still out of sight is one Nimble
        // hid, including after a restart.
        if self.hidden_now(id, window) {
            self.hidden.insert(id);
        }
        let frame = self
            .frame(window)
            .ok_or_else(|| IdentityError::Read("Could not read a hidden window's frame.".into()))?;
        Ok(Some((id, frame)))
    }

    fn isolation_window_visible(&self, identity: &Identity, _: &Topology) -> bool {
        let window = hwnd(WindowId::from(identity.number));
        unsafe {
            IsWindow(Some(window)).as_bool()
                && IsWindowVisible(window).as_bool()
                && !IsIconic(window).as_bool()
        }
    }

    fn gliding(&self) -> BTreeSet<WindowId> {
        self.glides.gliding()
    }

    fn land_glides(&mut self, _: &[Move]) {
        self.glides.land(SETTLE.limit);
    }

    fn finished_glides(&mut self) -> Vec<(WindowId, Rect)> {
        let mut finished = self.glides.finished_glides();
        finished.retain(|&(id, frame)| {
            let missed = self
                .heading
                .remove(&id)
                .filter(|wanted| !frame.near(*wanted, TOLERANCE) && !answers(hwnd(id), GLANCE));
            if let Some(wanted) = missed {
                self.asked.entry(id).or_default().place(wanted);
            }
            missed.is_none()
        });
        self.placed.extend(finished.iter().copied());
        // Windows can report a drag once the window has already left its tile.
        finished.extend(
            picked_up().map(|(id, frame)| (id, self.placed.get(&id).copied().unwrap_or(frame))),
        );
        finished
    }

    fn apply_animated(&mut self, moves: &[Move], animation: &AnimationConfig) {
        if moves.is_empty() {
            return;
        }
        if !animation.enabled() || reduced_motion() {
            self.apply(moves);
            return;
        }
        let windows: Vec<(Move, HWND)> = moves
            .iter()
            .filter_map(|change| Some((*change, self.handle(change.id).ok()?)))
            .collect();
        let mut held: Vec<HWND> = windows
            .iter()
            .filter(|(change, window)| !self.asked.contains_key(&change.id) && arranged(*window))
            .map(|&(_, window)| window)
            .collect();
        for &window in &held {
            let _ = unsafe { ShowWindowAsync(window, SW_SHOWNOACTIVATE) };
        }
        all_within(ANSWER, &mut held, |&window| !arranged(window));
        let now = Instant::now();
        let mut instant = Vec::new();
        for (change, window) in windows {
            if self.asked.contains_key(&change.id) || held.contains(&window) {
                drop(self.glides.stop([change.id]));
                self.asked.entry(change.id).or_default();
                self.send(change, false);
                continue;
            }
            let gliding =
                outer_frame(window)
                    .zip(visible_frame(window))
                    .is_some_and(|(outer, visible)| {
                        self.glides.begin(
                            change.id,
                            Flying::new(change.id, Insets::between(outer, visible)),
                            (visible, change.frame),
                            animation,
                            now,
                        )
                    });
            if gliding {
                self.placed.remove(&change.id);
                self.heading.insert(change.id, change.frame);
            } else {
                instant.push(change);
            }
        }
        if !instant.is_empty() {
            self.apply(&instant);
        }
        self.glides.run(Landed);
    }

    fn layout_change(&self) -> Option<crate::highlight::LayoutChange> {
        self.app.as_ref().map(crate::highlight::begin_layout_change)
    }

    fn apply(&mut self, moves: &[Move]) {
        let gliding = self.glides.gliding();
        drop(self.glides.stop(moves.iter().map(|change| change.id)));
        let mut sent: Vec<Sent> = moves
            .iter()
            .filter_map(|change| self.send(*change, gliding.contains(&change.id)))
            .collect();
        self.arrive(&sent);
        sent.retain_mut(|sent| !self.asked.contains_key(&sent.id) && sent.refit());
        self.arrive(&sent);
        for change in moves {
            if !self.asked.contains_key(&change.id)
                && visible_frame(hwnd(change.id))
                    .is_some_and(|seen| seen.near(change.frame, TOLERANCE))
            {
                self.placed.insert(change.id, change.frame);
            }
        }
    }
}

const PROMPT: Duration = Duration::from_millis(20);
const ANSWER: Duration = Duration::from_millis(100);
const GLANCE: Duration = Duration::from_millis(10);

struct Sent {
    id: WindowId,
    window: HWND,
    frame: Rect,
    insets: Insets,
    from: Rect,
    moves_once: bool,
}

impl Sent {
    fn arrived(&self) -> bool {
        outer_frame(self.window).is_none_or(|outer| {
            outer == self.insets.outer(self.frame) || (self.moves_once && outer != self.from)
        })
    }

    fn refit(&mut self) -> bool {
        let window = self.window;
        if unsafe { IsIconic(window) }.as_bool() {
            return false;
        }
        let Some((outer, visible)) = outer_frame(window).zip(visible_frame(window)) else {
            return false;
        };
        let insets = Insets::between(outer, visible);
        if visible == self.frame || insets == self.insets {
            return false;
        }
        (self.insets, self.from, self.moves_once) = (insets, outer, true);
        move_outer(window, insets.outer(self.frame));
        true
    }
}

fn all_within<T>(limit: Duration, left: &mut Vec<T>, done: impl Fn(&T) -> bool) -> bool {
    backoff::wait_until(
        || {
            left.retain(|item| !done(item));
            left.is_empty()
        },
        limit,
        backoff::FIRST_STEP,
    )
}

fn set_transitions(window: HWND, on: bool) {
    let off = BOOL::from(!on);
    let _ = unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const off).cast(),
            size_of::<BOOL>() as u32,
        )
    };
}

pub(super) fn arranged(window: HWND) -> bool {
    unsafe { IsZoomed(window) }.as_bool() || snapped(window)
}

fn answers(window: HWND, within: Duration) -> bool {
    let answered = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            within.as_millis().max(1) as u32,
            None,
        )
    };
    answered.0 != 0
}

fn out_of_sight(window: HWND) -> bool {
    win32::still_hidden(
        unsafe { IsIconic(window) }.as_bool(),
        unsafe { IsWindowVisible(window) }.as_bool(),
    )
}

/// Whether Windows Snap holds the window. Early versions of Windows 10 lack
/// this call, so it is looked up by name.
fn snapped(window: HWND) -> bool {
    type IsWindowArranged = unsafe extern "system" fn(HWND) -> BOOL;
    static ARRANGED: LazyLock<Option<IsWindowArranged>> = LazyLock::new(|| unsafe {
        let module = GetModuleHandleW(w!("user32.dll")).ok()?;
        let found = GetProcAddress(module, s!("IsWindowArranged"))?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            IsWindowArranged,
        >(found))
    });
    ARRANGED.is_some_and(|arranged| unsafe { arranged(window) }.as_bool())
}

/// Places a window's outer rectangle. Nimble runs unelevated, so Windows
/// refuses to move an administrator's window; that window stays where it is.
pub(super) fn move_outer(window: HWND, outer: Rect) {
    let _ = unsafe {
        SetWindowPos(
            window,
            None,
            outer.x,
            outer.y,
            outer.width,
            outer.height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
        )
    };
}

/// The normal windows on the zone editor's display, front to back, so the
/// editor can draw them as a reference.
pub(super) fn zone_reference_windows(area: Rect) -> Vec<super::zone_overlay::ZoneReferenceWindow> {
    let mut desktop = Win32Desktop::new();
    desktop
        .scan()
        .into_iter()
        .filter_map(|(window, known)| {
            let frame = visible_frame(window)?;
            win32::overlaps(frame, area).then_some(super::zone_overlay::ZoneReferenceWindow {
                app: known.name,
                frame,
            })
        })
        .take(128)
        .collect()
}

pub(super) fn id_of(window: HWND) -> WindowId {
    window.0 as usize as WindowId
}

pub(super) fn hwnd(id: WindowId) -> HWND {
    HWND(id as usize as *mut _)
}

fn window_pid(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    pid
}

fn class_name(window: HWND) -> String {
    crate::win32_window::class_name(window)
}

fn cloak(window: HWND) -> u32 {
    let mut cloaked = 0u32;
    let _ = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    cloaked
}

fn rectangle(rect: RECT) -> Rect {
    Rect {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

/// Whether `window` fills its monitor without a title bar, as a fullscreen
/// app does, so the manager leaves it where it is.
fn covers_monitor(window: HWND) -> bool {
    let Some(outer) = outer_frame(window) else {
        return false;
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &raw mut info).as_bool() {
            return false;
        }
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        win32::covers_monitor(
            style & WS_CAPTION.0 == WS_CAPTION.0,
            IsIconic(window).as_bool(),
            outer,
            rectangle(info.rcMonitor),
        )
    }
}

fn window_title(window: HWND) -> String {
    crate::win32_window::cached_title(window, &mut [0; 256])
}

fn frame_style(window: HWND) -> win32::FrameStyle {
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    win32::FrameStyle {
        title_bar: style & WS_CAPTION.0 == WS_CAPTION.0,
        resize_border: style & WS_THICKFRAME.0 != 0,
        maximise_button: style & WS_MAXIMIZEBOX.0 != 0,
    }
}

pub(super) fn passing(window: HWND) -> bool {
    let extended = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    win32::passing(&class_name(window), extended & WS_EX_TOOLWINDOW.0 != 0)
}

pub(super) fn normal_frame(window: HWND, insets: Insets) -> Option<Rect> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(window, &raw mut placement) }.ok()?;
    let tool = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32 & WS_EX_TOOLWINDOW.0 != 0;
    let offset = if tool {
        (0, 0)
    } else {
        let monitor = unsafe {
            MonitorFromRect(
                &raw const placement.rcNormalPosition,
                MONITOR_DEFAULTTONEAREST,
            )
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
            return None;
        }
        (
            info.rcWork.left - info.rcMonitor.left,
            info.rcWork.top - info.rcMonitor.top,
        )
    };
    Some(win32::restored_frame(
        rectangle(placement.rcNormalPosition),
        offset,
        insets,
    ))
}

pub(super) fn resize_border(window: HWND) -> Insets {
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    if style & WS_THICKFRAME.0 == 0 {
        return Insets::default();
    }
    let metric = |index| unsafe { GetSystemMetricsForDpi(index, GetDpiForWindow(window)) };
    Insets::resize_border(
        metric(SM_CXSIZEFRAME) + metric(SM_CXPADDEDBORDER),
        metric(SM_CXBORDER),
    )
}

fn titled(window: HWND) -> bool {
    let mut start = [0u16; 2];
    unsafe { InternalGetWindowText(window, &mut start) > 0 }
}

pub(super) fn outer_frame(window: HWND) -> Option<Rect> {
    let mut bounds = RECT::default();
    unsafe { GetWindowRect(window, &raw mut bounds) }.ok()?;
    Some(rectangle(bounds))
}

pub(super) fn visible_frame(window: HWND) -> Option<Rect> {
    crate::win32_window::visible_bounds(window)
        .map(rectangle)
        .or_else(|| outer_frame(window))
}

fn process_start(pid: u32) -> Option<(u64, u64)> {
    let process = crate::win32_handle::open_process(pid)?;
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let read = unsafe {
        GetProcessTimes(
            process.0,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )
    };
    drop(process);
    read.ok()?;
    Some(win32::start_time(
        (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
    ))
}

fn pid_elevated(pid: u32) -> bool {
    let Some(process) = crate::win32_handle::open_process(pid) else {
        // Windows refuses even a limited query on some protected processes;
        // treat them like administrator windows and leave them alone.
        return true;
    };
    let elevated = process_elevated(process.0).unwrap_or(true);
    drop(process);
    elevated
}

fn process_elevated(process: HANDLE) -> Option<bool> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &raw mut token).ok()?;
        let mut elevation = TOKEN_ELEVATION::default();
        let mut length = 0;
        let result = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut length,
        );
        let _ = CloseHandle(token);
        result.ok()?;
        Some(elevation.TokenIsElevated != 0)
    }
}

fn display_topology() -> Result<Topology, String> {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&raw mut monitors as isize),
        )
    }
    .ok()
    .map_err(|error| format!("Could not read every connected display. {error}"))?;
    let mut topology = Vec::new();
    for monitor in monitors {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
            return Err("Could not read a connected display.".into());
        }
        let bounds = rectangle(info.rcMonitor);
        topology.push((monitor.0 as usize as u32, bounds));
    }
    if topology.is_empty() {
        return Err("No display is available for Workspace recovery.".into());
    }
    topology.sort_unstable_by_key(|&(id, _)| id);
    Ok(topology)
}

unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    let windows = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    windows.push(window);
    true.into()
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let monitors = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    monitors.push(monitor);
    true.into()
}

static LAST_INPUT_SETTLED: AtomicU64 = AtomicU64::new(u64::MAX);
static LAST_KEY_DOWN: AtomicBool = AtomicBool::new(false);

/// Any keyboard key is down. Mouse buttons are left to `button_down`.
fn key_down() -> bool {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&raw mut info) }.as_bool() {
        let tick = u64::from(info.dwTime);
        if LAST_INPUT_SETTLED.load(Ordering::Relaxed) == tick
            && !LAST_KEY_DOWN.load(Ordering::Relaxed)
        {
            return false;
        }
        let down = (0x08..=0xFE_u8)
            .filter(|key| !matches!(key, 0x01 | 0x02 | 0x04 | 0x05 | 0x06))
            .any(|key| unsafe { GetAsyncKeyState(i32::from(key)) } < 0);
        LAST_KEY_DOWN.store(down, Ordering::Relaxed);
        let elapsed = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
        if !down && elapsed >= 2 {
            LAST_INPUT_SETTLED.store(tick, Ordering::Relaxed);
        } else {
            LAST_INPUT_SETTLED.store(u64::MAX, Ordering::Relaxed);
        }
        return down;
    }
    (0x08..=0xFE_u8)
        .filter(|key| !matches!(key, 0x01 | 0x02 | 0x04 | 0x05 | 0x06))
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key)) } < 0)
}

/// The foreground app has a menu or popup menu open.
fn menu_open() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GUI_INMENUMODE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE, GUITHREADINFO, GetGUIThreadInfo,
    };
    let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) };
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetGUIThreadInfo(thread, &raw mut info) }.is_ok()
        && (info.flags.0 & (GUI_INMENUMODE.0 | GUI_POPUPMENUMODE.0 | GUI_SYSTEMMENUMODE.0)) != 0
}

fn window_under((x, y): (i32, i32)) -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, WindowFromPoint};
    let window = unsafe { WindowFromPoint(POINT { x, y }) };
    (!window.is_invalid()).then(|| unsafe { GetAncestor(window, GA_ROOT) })
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
            WINDOW_EX_STYLE, WINDOW_STYLE, WS_VISIBLE,
        },
        core::w,
    };

    use super::*;

    fn known(pid: u32, elevated: bool) -> Known {
        Known {
            pid,
            started: (1, 0),
            app: None,
            name: "app".into(),
            class: "App".into(),
            title: "App".into(),
            elevated,
        }
    }

    #[test]
    fn window_keys_treat_an_administrator_window_in_front_as_unmanaged() {
        let mut desktop = Win32Desktop::new();
        desktop.known.insert(41, known(7, false));
        desktop.known.insert(42, known(7, true));
        assert_eq!(desktop.app_in(hwnd(41)).window, Some(41));
        assert_eq!(desktop.app_in(hwnd(42)).window, None);
        assert_eq!(desktop.app_in(hwnd(43)).window, None);
    }

    fn window_owned_by(owner: Option<HWND>) -> HWND {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Test"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                owner,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    #[test]
    fn a_dialog_in_front_counts_as_the_window_it_belongs_to() {
        let editor = window_owned_by(None);
        let save_as = window_owned_by(Some(editor));
        let overwrite = window_owned_by(Some(save_as));
        let id = id_of(editor);
        let mut desktop = Win32Desktop::new();
        assert_eq!(desktop.managed_owner(overwrite), None);
        desktop.known.insert(id, known(7, false));
        for window in [editor, save_as, overwrite] {
            assert_eq!(desktop.managed_owner(window), Some(id));
            assert_eq!(desktop.app_in(window).window, Some(id));
        }
        desktop.known.insert(id, known(7, true));
        assert_eq!(desktop.managed_owner(save_as), None);
        let _ = unsafe { DestroyWindow(editor) };
    }

    fn beside_a_busy_app<T: Send + 'static>(
        ask: impl FnOnce(HWND, mpsc::Sender<()>) -> T + Send + 'static,
    ) -> Result<T, mpsc::RecvTimeoutError> {
        let (created, window) = mpsc::channel();
        let (wake, woken) = mpsc::channel::<()>();
        let owner = std::thread::spawn(move || {
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!("Busy"),
                    WS_VISIBLE,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a window");
            created.send(window.0 as isize).unwrap();
            let _ = woken.recv();
            let mut message = MSG::default();
            loop {
                while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&raw const message) };
                }
                if woken.recv_timeout(Duration::from_millis(1))
                    == Err(mpsc::RecvTimeoutError::Disconnected)
                {
                    break;
                }
            }
            let _ = unsafe { DestroyWindow(window) };
        });
        let window = window.recv().unwrap();
        let (answer, answered) = mpsc::channel();
        let waker = wake.clone();
        std::thread::spawn(move || {
            let _ = answer.send(ask(HWND(window as *mut _), waker));
        });
        let read = answered.recv_timeout(Duration::from_secs(2));
        let _ = wake.send(());
        drop(wake);
        owner.join().unwrap();
        read
    }

    #[test]
    fn a_window_is_checked_for_a_title_while_its_own_thread_is_busy() {
        assert_eq!(beside_a_busy_app(|window, _| titled(window)), Ok(true));
    }

    #[test]
    fn an_app_that_stops_answering_is_asked_to_move_without_holding_up_the_others() {
        let tile = Rect {
            x: 40,
            y: 60,
            width: 500,
            height: 400,
        };
        let read = beside_a_busy_app(move |window, _| {
            let mut desktop = Win32Desktop::new();
            desktop.learn(window, std::process::id()).unwrap();
            let id = id_of(window);
            desktop.apply(&[Move { id, frame: tile }]);
            desktop.live_frame(id)
        });
        assert_eq!(read, Ok(Ok(tile)));
    }

    #[test]
    fn an_app_that_stops_answering_does_not_hold_up_a_workspace_switch() {
        let read = beside_a_busy_app(|window, _| {
            let mut desktop = Win32Desktop::new();
            desktop.learn(window, std::process::id()).unwrap();
            let id = id_of(window);
            [true, false].map(|minimise| {
                desktop.set_minimised(id, minimise).unwrap();
                desktop.minimised(id).unwrap()
            })
        });
        assert_eq!(read, Ok([true, false]));
    }

    #[test]
    fn a_window_hidden_while_its_app_was_busy_stays_shown_once_you_come_back_to_it() {
        let read = beside_a_busy_app(|window, wake| {
            let mut desktop = Win32Desktop::new();
            desktop.learn(window, std::process::id()).unwrap();
            let id = id_of(window);
            desktop.set_minimised(id, true).unwrap();
            wake.send(()).unwrap();
            desktop.set_minimised(id, false).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            let settled = backoff::wait_until(
                || {
                    desktop.settle_asked();
                    desktop.asked.is_empty()
                },
                Duration::from_secs(1),
                Duration::from_millis(20),
            );
            (out_of_sight(window), settled)
        });
        assert_eq!(read, Ok((false, true)));
    }

    #[test]
    fn a_window_that_reuses_a_handle_is_not_taken_for_the_one_asked_to_move() {
        let tile = Rect {
            x: 40,
            y: 60,
            width: 500,
            height: 400,
        };
        let read = beside_a_busy_app(move |window, _| {
            let mut desktop = Win32Desktop::new();
            desktop.learn(window, std::process::id()).unwrap();
            let id = id_of(window);
            desktop.known.get_mut(&id).unwrap().pid += 1;
            desktop.asked.entry(id).or_default().place(tile);
            desktop.learn(window, std::process::id()).unwrap();
            desktop.live_frame(id).unwrap() == tile
        });
        assert_eq!(read, Ok(false));
    }
}
