use std::{ffi::c_void, mem::size_of, time::Duration};

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, ClientToScreen,
                CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
                GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
            },
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            Registry::{
                HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegDeleteKeyValueW, RegGetValueW,
                RegSetKeyValueW,
            },
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
                KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS,
                MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
                MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_D, VK_F4, VK_LCONTROL,
                VK_LEFT, VK_LWIN, VK_RIGHT,
            },
            Shell::{
                ABM_GETSTATE, ABM_GETTASKBARPOS, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE,
                APPBARDATA, IVirtualDesktopManager, SHAppBarMessage, VirtualDesktopManager,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, FindWindowW, GUI_INMOVESIZE, GUITHREADINFO, GWL_EXSTYLE,
                GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
                GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextW,
                GetWindowThreadProcessId, HWND_BROADCAST, IsIconic, IsWindowVisible, IsZoomed,
                PostMessageW, SM_CXSCREEN, SM_CYSCREEN, SMTO_ABORTIFHUNG,
                SPI_GETCLIENTAREAANIMATION, SPI_GETDRAGFULLWINDOWS, SPI_SETCLIENTAREAANIMATION,
                SPI_SETDRAGFULLWINDOWS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageTimeoutW, SetCursorPos,
                SetForegroundWindow, SetWindowPos, SystemParametersInfoW, WM_CLOSE,
                WM_SETTINGCHANGE, WS_EX_NOREDIRECTIONBITMAP,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::changed::Changed;
use crate::session::{Frame, Image, Resizing, wait_until, wait_within};

pub struct System;

fn text(error: windows::core::Error) -> String {
    format!("Windows: {error}")
}

fn send(event: INPUT) -> Result<(), String> {
    if unsafe { SendInput(&[event], size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        Err(format!(
            "Windows refused simulated input. {}",
            windows::core::Error::from_thread()
        ))
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS) -> Result<(), String> {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..MOUSEINPUT::default()
            },
        },
    })
}

fn claim_last_input() -> Result<(), String> {
    send(INPUT {
        r#type: INPUT_MOUSE,
        ..INPUT::default()
    })
}

pub fn has_taskbar() -> bool {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok()
}

impl System {
    pub fn open() -> Result<Self, String> {
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            return Err("Windows could not select per-monitor DPI coordinates.".into());
        }
        Ok(Self)
    }

    fn find(&self, title: &str) -> Option<HWND> {
        unsafe { FindWindowW(None, &HSTRING::from(title)) }.ok()
    }

    fn require(&self, title: &str) -> Result<HWND, String> {
        self.find(title)
            .ok_or_else(|| format!("No window is titled {title}."))
    }

    pub fn frame(&self, title: &str) -> Result<Option<Frame>, String> {
        let Some(window) = self
            .find(title)
            .filter(|window| unsafe { IsWindowVisible(*window) }.as_bool())
        else {
            return Ok(None);
        };
        let mut bounds = RECT::default();
        unsafe {
            DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut bounds).cast(),
                size_of::<RECT>() as u32,
            )
        }
        .map_err(text)?;
        Ok(Some(Frame {
            x: bounds.left,
            y: bounds.top,
            width: bounds.right - bounds.left,
            height: bounds.bottom - bounds.top,
        }))
    }

    /// The taskbar's frame while it keeps its space. An auto-hide taskbar
    /// keeps none, so it counts as no taskbar.
    pub fn taskbar(&self) -> Option<Frame> {
        let mut data = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            ..APPBARDATA::default()
        };
        if taskbar_state() & ABS_AUTOHIDE as usize != 0
            || unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &raw mut data) } == 0
        {
            return None;
        }
        let rc = data.rc;
        Some(Frame {
            x: rc.left,
            y: rc.top,
            width: rc.right - rc.left,
            height: rc.bottom - rc.top,
        })
    }

    pub fn hide_taskbar_automatically(&self, on: bool) -> Result<(), String> {
        TASKBAR_HIDES.remember_if_first(taskbar_state() & ABS_AUTOHIDE as usize != 0)?;
        set_taskbar_hides(on)
    }

    /// The primary monitor's work area: what the taskbar and app bars leave.
    pub fn work_area(&self) -> Result<Frame, String> {
        use windows::Win32::UI::WindowsAndMessaging::SPI_GETWORKAREA;
        let mut work = RECT::default();
        unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&raw mut work).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(text)?;
        Ok(Frame {
            x: work.left,
            y: work.top,
            width: work.right - work.left,
            height: work.bottom - work.top,
        })
    }

    /// Makes the window cover its whole monitor without a frame, the way a
    /// fullscreen game or video does.
    pub fn cover_monitor(&self, title: &str) -> Result<(), String> {
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, HWND_TOP, SWP_FRAMECHANGED, SWP_SHOWWINDOW,
            SetWindowLongPtrW, SetWindowPos, WS_CAPTION, WS_THICKFRAME,
        };
        let window = self.require(title)?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        unsafe {
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(monitor, &raw mut info).as_bool() {
                return Err(format!("Windows did not report the monitor under {title}."));
            }
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            SetWindowLongPtrW(
                window,
                GWL_STYLE,
                style & !((WS_CAPTION.0 | WS_THICKFRAME.0) as isize),
            );
            let bounds = info.rcMonitor;
            SetWindowPos(
                window,
                Some(HWND_TOP),
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            )
            .map_err(text)?;
        }
        self.focus(title)
    }

    pub fn set_dark(&self, dark: bool) -> Result<(), String> {
        APPS_LIGHT_IF_SET.remember_if_first(apps_light()?)?;
        set_apps_light(Some(u32::from(!dark)))
    }

    /// Makes the window fill its monitor's work area, below any bar.
    pub fn fill_work_area(&self, title: &str) -> Result<(), String> {
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        };
        use windows::Win32::UI::WindowsAndMessaging::{HWND_TOP, SWP_SHOWWINDOW, SetWindowPos};
        let window = self.require(title)?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        unsafe {
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(monitor, &raw mut info).as_bool() {
                return Err(format!("Windows did not report the monitor under {title}."));
            }
            let work = info.rcWork;
            SetWindowPos(
                window,
                Some(HWND_TOP),
                work.left,
                work.top,
                work.right - work.left,
                work.bottom - work.top,
                SWP_SHOWWINDOW,
            )
            .map_err(text)?;
        }
        self.focus(title)
    }

    pub fn keep_resizing(&self, title: &str) -> Result<Resizing, String> {
        let window = self.require(title)?;
        let mut bounds = RECT::default();
        unsafe { GetWindowRect(window, &raw mut bounds) }.map_err(text)?;
        let height = bounds.bottom - bounds.top;
        let window = window.0 as isize;
        Ok(Resizing::start(move |width| {
            unsafe {
                SetWindowPos(
                    HWND(window as *mut _),
                    None,
                    0,
                    0,
                    width as i32,
                    height,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .is_ok()
        }))
    }

    pub fn place(&self, title: &str, frame: Frame) -> Result<(), String> {
        unsafe {
            SetWindowPos(
                self.require(title)?,
                None,
                frame.x,
                frame.y,
                frame.width,
                frame.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .map_err(text)
    }

    pub fn resize(&self, title: &str, width: i32) -> Result<(), String> {
        let window = self.require(title)?;
        let mut bounds = RECT::default();
        unsafe { GetWindowRect(window, &raw mut bounds) }.map_err(text)?;
        unsafe {
            SetWindowPos(
                window,
                None,
                0,
                0,
                width,
                bounds.bottom - bounds.top,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .map_err(text)
    }

    pub fn minimised(&self, title: &str) -> Result<bool, String> {
        Ok(unsafe { IsIconic(self.require(title)?) }.as_bool())
    }

    pub fn maximised(&self, title: &str) -> Result<bool, String> {
        Ok(unsafe { IsZoomed(self.require(title)?) }.as_bool())
    }

    pub fn maximise(&self, title: &str, maximise: bool) -> Result<(), String> {
        use windows::Win32::UI::WindowsAndMessaging::{SW_MAXIMIZE, SW_RESTORE, ShowWindow};
        let window = self.require(title)?;
        let command = if maximise { SW_MAXIMIZE } else { SW_RESTORE };
        let _ = unsafe { ShowWindow(window, command) };
        Ok(())
    }

    /// Whether Windows Snap holds the window, maximised or at an edge.
    pub fn snapped(&self, title: &str) -> Result<bool, String> {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn IsWindowArranged(window: HWND) -> windows::core::BOOL;
        }
        let window = self.require(title)?;
        Ok(unsafe { IsZoomed(window).as_bool() || IsWindowArranged(window).as_bool() })
    }

    pub fn shown(&self, title: &str) -> Result<bool, String> {
        Ok(self
            .find(title)
            .is_some_and(|window| unsafe { IsWindowVisible(window) }.as_bool()))
    }

    /// The titles of the visible windows, front to back.
    pub fn stacking(&self) -> Result<Vec<String>, String> {
        visible_titles()
    }

    pub fn focused(&self) -> Result<String, String> {
        let mut title = [0u16; 512];
        let length = unsafe { GetWindowTextW(GetForegroundWindow(), &mut title) };
        Ok(String::from_utf16_lossy(&title[..length.max(0) as usize]))
    }

    pub fn desktop_in_front(&self) -> bool {
        let mut class = [0u16; 32];
        let length = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
        let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
        class == "Progman" || class == "WorkerW"
    }

    fn cloak(&self, title: &str) -> Result<u32, String> {
        let mut cloaked = 0u32;
        unsafe {
            DwmGetWindowAttribute(
                self.require(title)?,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
        }
        .map_err(text)?;
        Ok(cloaked)
    }

    // Windows cloaks a window while it switches virtual desktops.
    pub fn cloaked(&self, title: &str) -> Result<bool, String> {
        Ok(self.cloak(title)? != 0)
    }

    pub fn window_state(&self, title: &str) -> Result<String, String> {
        Ok(format!(
            "{title} cloaked: {}, minimised: {}, maximised: {}.",
            self.cloak(title)?,
            self.minimised(title)?,
            self.maximised(title)?
        ))
    }

    pub fn keyboard_focus(&self) -> Result<String, String> {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..GUITHREADINFO::default()
        };
        unsafe { GetGUIThreadInfo(0, &raw mut info) }.map_err(text)?;
        let mut class = [0u16; 256];
        let length = unsafe { GetClassNameW(info.hwndFocus, &mut class) };
        Ok(format!(
            "{:?} is in front and keys go to class {:?}.",
            self.focused()?,
            String::from_utf16_lossy(&class[..length.max(0) as usize])
        ))
    }

    pub fn focus(&self, title: &str) -> Result<(), String> {
        let window = self.require(title)?;
        wait_until(&format!("{title} has focus"), || {
            if unsafe { GetForegroundWindow() } == window {
                return Ok(true);
            }
            claim_last_input()?;
            let _ = unsafe { SetForegroundWindow(window) };
            Err(format!("{:?} has focus.", self.focused()?))
        })
    }

    pub fn allow_focus(&self, pid: u32) -> Result<(), String> {
        wait_until("Windows lets Nimble take focus", || {
            claim_last_input()?;
            unsafe { AllowSetForegroundWindow(pid) }
                .map(|()| true)
                .map_err(text)
        })
    }

    pub fn client_point(&self, title: &str, x: i32, y: i32) -> Result<(i32, i32), String> {
        let mut point = POINT { x, y };
        if !unsafe { ClientToScreen(self.require(title)?, &mut point) }.as_bool() {
            return Err("Windows could not locate the client point.".into());
        }
        Ok((point.x, point.y))
    }

    pub fn client_fraction(&self, title: &str, x: f64, y: f64) -> Result<(i32, i32), String> {
        let mut rect = RECT::default();
        unsafe { GetClientRect(self.require(title)?, &mut rect) }.map_err(text)?;
        self.client_point(
            title,
            (x * f64::from(rect.right)) as i32,
            (y * f64::from(rect.bottom)) as i32,
        )
    }

    /// Opens a console window whose title contains `name` and waits for it to
    /// show. Windows may prefix the title (as for an administrator) or host the
    /// console differently, so this matches any visible top-level window whose
    /// title contains `name` and keeps the exact title it found.
    pub fn open_console(&self, name: &str) -> Result<Console, String> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        const CREATE_NEW_CONSOLE: u32 = 0x10;
        // The shell exits, closing its window, once its input ends. On CI the
        // tests' own input has already ended, so give it one that stays open.
        let child = Command::new("cmd.exe")
            .args(["/k", "title", name])
            .creation_flags(CREATE_NEW_CONSOLE)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
        let mut console = Console {
            child,
            title: String::new(),
        };
        wait_until(&format!("the console {name} shows"), || {
            let titles = visible_titles()?;
            let Some(title) = titles.iter().find(|title| title.contains(name)) else {
                return Err(format!("Visible windows: {titles:?}"));
            };
            console.title.clone_from(title);
            Ok(true)
        })?;
        Ok(console)
    }

    /// Presses or lets go of the left button where the pointer is.
    pub fn button(&self, down: bool) -> Result<(), String> {
        mouse(if down {
            MOUSEEVENTF_LEFTDOWN
        } else {
            MOUSEEVENTF_LEFTUP
        })?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn drag_to(&self, (x, y): (i32, i32)) -> Result<(), String> {
        let (width, height) =
            unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let absolute = |at: i32, length: i32| (at * 65536 + length - 1) / length;
        send(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: absolute(x, width),
                    dy: absolute(y, height),
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
                    ..MOUSEINPUT::default()
                },
            },
        })
    }

    pub fn resize_with_move_key(
        &self,
        from: (i32, i32),
        path: &[(i32, i32)],
        mut after: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<(), String> {
        self.key("Alt", true)?;
        self.key("Shift", true)?;
        self.press(from)?;
        std::thread::sleep(Duration::from_millis(100));
        let mut at = from;
        let mut follow = || {
            for (index, &to) in path.iter().enumerate() {
                let steps = 10;
                for step in 1..=steps {
                    self.drag_to((
                        at.0 + (to.0 - at.0) * step / steps,
                        at.1 + (to.1 - at.1) * step / steps,
                    ))?;
                    std::thread::sleep(Duration::from_millis(20));
                }
                at = to;
                after(index)?;
            }
            Ok(())
        };
        let followed = follow();
        self.lift(at)?;
        self.key("Shift", false)?;
        self.key("Alt", false)?;
        followed
    }

    pub fn reachable(&self, title: &str, (x, y): (i32, i32)) -> Result<bool, String> {
        use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};
        let window = self.require(title)?;
        let point = windows::Win32::Foundation::POINT { x, y };
        Ok(unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) } == window)
    }

    pub fn highlight_uses_gpu(&self) -> Result<bool, String> {
        let window = unsafe { FindWindowW(w!("NimbleHighlightOverlay"), None) }.map_err(text)?;
        let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
        Ok(style & WS_EX_NOREDIRECTIONBITMAP.0 != 0)
    }

    pub fn display_at(&self, (x, y): (i32, i32)) -> bool {
        use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
        let point = windows::Win32::Foundation::POINT { x, y };
        !unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONULL) }.is_invalid()
    }

    /// How many test windows are open, whichever case opened them.
    pub fn window_count(&self) -> usize {
        visible_titles().map_or(0, |titles| {
            titles
                .iter()
                .filter(|title| {
                    ["Test window", "Other window", "Launched window"]
                        .iter()
                        .any(|prefix| title.starts_with(prefix))
                })
                .count()
        })
    }

    /// Turns **Animation effects** on or off until the case ends.
    pub fn set_animations(&self, on: bool) -> Result<(), String> {
        let mut before = windows::core::BOOL::default();
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut before).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(text)?;
        ANIMATIONS.remember_if_first(before.as_bool())?;
        animate(on)
    }

    pub fn held(&self, title: &str) -> Result<bool, String> {
        let thread = unsafe { GetWindowThreadProcessId(self.require(title)?, None) };
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..GUITHREADINFO::default()
        };
        unsafe { GetGUIThreadInfo(thread, &raw mut info) }.map_err(text)?;
        Ok(info.flags.contains(GUI_INMOVESIZE))
    }

    pub fn show_contents_while_dragging(&self, on: bool) -> Result<(), String> {
        let mut before = windows::core::BOOL::default();
        unsafe {
            SystemParametersInfoW(
                SPI_GETDRAGFULLWINDOWS,
                0,
                Some((&raw mut before).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(text)?;
        if DRAG_CONTENTS.remember_if_first(before.as_bool())? {
            println!(
                "Show window contents while dragging was {} before this case.",
                if before.as_bool() { "on" } else { "off" }
            );
        }
        drag_contents(on)
    }

    pub fn pointer(&self) -> Result<(i32, i32), String> {
        let mut point = POINT::default();
        unsafe { GetCursorPos(&raw mut point) }.map_err(text)?;
        Ok((point.x, point.y))
    }

    /// Moves the pointer without clicking, as a person resting on a widget.
    pub fn point_at(&self, (x, y): (i32, i32)) -> Result<(), String> {
        unsafe { SetCursorPos(x, y) }.map_err(text)
    }

    pub fn click(&self, point: (i32, i32)) -> Result<(), String> {
        self.press(point)?;
        std::thread::sleep(Duration::from_millis(30));
        self.lift(point)
    }

    /// Moves to the point and holds the mouse button down there.
    pub fn press(&self, point: (i32, i32)) -> Result<(), String> {
        self.point_at(point)?;
        mouse(MOUSEEVENTF_LEFTDOWN)
    }

    pub fn lift(&self, _point: (i32, i32)) -> Result<(), String> {
        mouse(MOUSEEVENTF_LEFTUP)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn hover_then_click(&self, point: (i32, i32), hover: Duration) -> Result<(), String> {
        self.point_at(point)?;
        claim_last_input()?;
        std::thread::sleep(hover);
        mouse(MOUSEEVENTF_LEFTDOWN)?;
        std::thread::sleep(Duration::from_millis(20));
        mouse(MOUSEEVENTF_LEFTUP)
    }

    pub fn chord(&self, leader: &str, cut: &str) -> Result<(), String> {
        self.key(leader, true)?;
        let result = self.tap(cut);
        result.and(self.key(leader, false))
    }

    pub fn close(&self, title: &str) -> Result<(), String> {
        if let Some(window) = self.find(title) {
            unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(text)?;
        }
        wait_until(&format!("{title} closes"), || {
            Ok(self.find(title).is_none())
        })
    }

    pub fn virtual_desktop(&self, original_window: &str) -> Result<VirtualDesktop<'_>, String> {
        let desktops = DesktopManager::open()?;
        let original = self.require(original_window)?;
        if !desktops.contains(original)? {
            return Err(format!("{original_window} is off the original desktop."));
        }
        let desktop = VirtualDesktop {
            system: self,
            desktops,
            original,
            other: None,
            created: true,
        };
        desktop_shortcut(VK_D)?;
        wait_until("Windows switches to its new virtual desktop", || {
            Ok(!desktop.desktops.contains(original)?)
        })?;
        Ok(desktop)
    }

    pub fn is_on_current_desktop(&self, title: &str) -> Result<bool, String> {
        DesktopManager::open()?.contains(self.require(title)?)
    }

    pub fn close_focused(&self) -> Result<(), String> {
        unsafe { PostMessageW(Some(GetForegroundWindow()), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .map_err(text)
    }

    pub fn tap(&self, key: &str) -> Result<(), String> {
        self.key(key, true)?;
        self.key(key, false)
    }

    pub fn alt_tab(&self) -> Result<(), String> {
        self.key("Alt", true)?;
        let switched = self.tap("Tab");
        self.key("Alt", false)?;
        switched
    }

    pub fn key(&self, key: &str, down: bool) -> Result<(), String> {
        let key = VIRTUAL_KEY(match key {
            "F2" => 0x71,
            "F8" => 0x77,
            "F9" => 0x78,
            "F10" => 0x79,
            "Escape" => 0x1b,
            "Enter" => 0x0d,
            "Backspace" => 0x08,
            "Tab" => 0x09,
            "Alt" => 0xa4,
            "Control" => 0xa2,
            "Shift" => 0xa0,
            "Numpad1" => 0x61,
            letter if matches!(letter.as_bytes(), [b'A'..=b'Z']) => u16::from(letter.as_bytes()[0]),
            _ => return Err(format!("The desktop tests cannot press {key}.")),
        });
        let flags = if down {
            KEYBD_EVENT_FLAGS::default()
        } else {
            KEYEVENTF_KEYUP
        };
        send(keyboard(key, flags))?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn hold(&self, key: &str, time: Duration) -> Result<(), String> {
        let end = std::time::Instant::now() + time;
        while std::time::Instant::now() < end {
            self.key(key, true)?;
        }
        self.key(key, false)
    }

    pub fn take_shortcut(&self) -> Result<TakenShortcut, String> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, RegisterHotKey};
        unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT, u32::from(b'K')) }
            .map(|()| TakenShortcut)
            .map_err(text)
    }

    pub fn capture(&self) -> Result<Image, String> {
        let (width, height) =
            unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let mut pixels = vec![0u8; width.max(0) as usize * height.max(0) as usize * 4];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let (copied, lines) = unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let previous = SelectObject(memory, bitmap.into());
            let copied = BitBlt(
                memory,
                0,
                0,
                width,
                height,
                Some(screen),
                0,
                0,
                SRCCOPY | CAPTUREBLT,
            );
            SelectObject(memory, previous);
            let lines = GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast::<c_void>()),
                &raw mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            (copied, lines)
        };
        copied.map_err(text)?;
        if lines != height {
            return Err("Windows could not read the screen.".into());
        }
        let (pixels, _) = pixels.as_chunks::<4>();
        Ok(Image {
            width: width as u32,
            height: height as u32,
            scale: 1,
            rgb: pixels
                .iter()
                .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
                .collect(),
        })
    }
}

fn desktop_shortcut(key: VIRTUAL_KEY) -> Result<(), String> {
    let modifiers = [VK_LWIN, VK_LCONTROL];
    let mut inputs = Vec::with_capacity(6);
    for key in modifiers.into_iter().chain([key]) {
        inputs.push(keyboard(key, KEYBD_EVENT_FLAGS::default()));
    }
    for key in [key].into_iter().chain(modifiers.into_iter().rev()) {
        inputs.push(keyboard(key, KEYEVENTF_KEYUP));
    }
    let count = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if count as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows refused the virtual desktop shortcut.".into())
    }
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct DesktopManager {
    manager: IVirtualDesktopManager,
    _apartment: Apartment,
}

impl DesktopManager {
    fn open() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(text)?;
        let apartment = Apartment;
        let manager =
            unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER) }
                .map_err(text)?;
        Ok(Self {
            manager,
            _apartment: apartment,
        })
    }

    fn contains(&self, window: HWND) -> Result<bool, String> {
        unsafe { self.manager.IsWindowOnCurrentVirtualDesktop(window) }
            .map(|current| current.as_bool())
            .map_err(text)
    }

    fn go_to(&self, window: HWND, direction: VIRTUAL_KEY) -> Result<(), String> {
        for _ in 0..8 {
            if self.contains(window)? {
                return Ok(());
            }
            desktop_shortcut(direction)?;
            if wait_within(
                Duration::from_millis(500),
                "Windows switches desktop",
                || self.contains(window),
            )
            .is_ok()
            {
                return Ok(());
            }
        }
        Err("Windows did not return to the expected virtual desktop.".into())
    }
}

pub struct VirtualDesktop<'a> {
    system: &'a System,
    desktops: DesktopManager,
    original: HWND,
    other: Option<HWND>,
    created: bool,
}

impl VirtualDesktop<'_> {
    pub fn return_to_original(&mut self, other_window: &str) -> Result<(), String> {
        let other = self.system.require(other_window)?;
        // Windows assigns a new window to its desktop just after showing it.
        wait_until(&format!("{other_window} is on the second desktop"), || {
            Ok(self.desktops.contains(other)? && !self.desktops.contains(self.original)?)
        })?;
        self.go_back(other_window)
    }

    pub fn go_back(&mut self, other_window: &str) -> Result<(), String> {
        self.other = Some(self.system.require(other_window)?);
        self.desktops.go_to(self.original, VK_LEFT)
    }

    pub fn finish(mut self) -> Result<(), String> {
        self.remove()
    }

    fn remove(&mut self) -> Result<(), String> {
        if !self.created {
            return self.desktops.go_to(self.original, VK_LEFT);
        }
        let manager = &self.desktops.manager;
        let mut closing = None;
        if let Some(other) = self.other {
            let original_id = unsafe { manager.GetWindowDesktopId(self.original) }.map_err(text)?;
            let other_id = unsafe { manager.GetWindowDesktopId(other) }.map_err(text)?;
            if original_id == other_id {
                return Err("The test window moved to the original desktop.".into());
            }
            self.desktops.go_to(other, VK_RIGHT)?;
            closing = Some((other, other_id));
        }
        // Without a test window, the test never left the desktop it created.
        if self.desktops.contains(self.original)? {
            return Err("Windows is already on the original desktop.".into());
        }
        desktop_shortcut(VK_F4)?;
        self.created = false;
        if let Some((other, other_id)) = closing {
            wait_until("Windows closes the test desktop", || {
                Ok(unsafe { manager.GetWindowDesktopId(other) }.map_err(text)? != other_id)
            })?;
        }
        let _ = wait_within(
            Duration::from_secs(1),
            "Windows returns to the original desktop",
            || self.desktops.contains(self.original),
        );
        self.desktops.go_to(self.original, VK_LEFT)
    }
}

impl Drop for VirtualDesktop<'_> {
    fn drop(&mut self) {
        let _ = self.remove();
    }
}

fn keyboard(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let flags = if [VK_LEFT, VK_RIGHT, VK_LWIN].contains(&key) {
        flags | KEYEVENTF_EXTENDEDKEY
    } else {
        flags
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    }
}

/// Titles of the visible, titled top-level windows, front to back.
fn visible_titles() -> Result<Vec<String>, String> {
    use windows::Win32::UI::WindowsAndMessaging::EnumWindows;
    unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> windows::core::BOOL {
        let titles = unsafe { &mut *(data.0 as *mut Vec<String>) };
        if unsafe { IsWindowVisible(window) }.as_bool() {
            let mut title = [0u16; 512];
            let length = unsafe { GetWindowTextW(window, &mut title) };
            if length > 0 {
                titles.push(String::from_utf16_lossy(&title[..length as usize]));
            }
        }
        true.into()
    }
    let mut titles = Vec::new();
    unsafe { EnumWindows(Some(collect), LPARAM(&raw mut titles as isize)) }.map_err(text)?;
    Ok(titles)
}

/// The **Animation effects** setting a case changed.
static ANIMATIONS: Changed<bool> = Changed::new("animation-effects", settings_before);

static APPS_LIGHT_IF_SET: Changed<Option<u32>> = Changed::new("app-theme", settings_before);

static TASKBAR_HIDES: Changed<bool> = Changed::new("taskbar-hides", settings_before);

fn taskbar_state() -> usize {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        ..APPBARDATA::default()
    };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &raw mut data) }
}

fn set_taskbar_hides(on: bool) -> Result<(), String> {
    let state = if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP };
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.map_err(text)?,
        lParam: LPARAM(state as isize),
        ..APPBARDATA::default()
    };
    unsafe { SHAppBarMessage(ABM_SETSTATE, &raw mut data) };
    wait_until("the taskbar takes its new setting", || {
        Ok((taskbar_state() & ABS_AUTOHIDE as usize != 0) == on)
    })
}

fn settings_before() -> std::path::PathBuf {
    std::env::temp_dir().join("nimble-desktop-settings-before")
}

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const APPS_LIGHT: PCWSTR = w!("AppsUseLightTheme");

fn apps_light() -> Result<Option<u32>, String> {
    let mut light = 0_u32;
    let mut size = size_of::<u32>() as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            APPS_LIGHT,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&raw mut size),
        )
    };
    if read == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    read.ok().map_err(text)?;
    Ok(Some(light))
}

fn set_apps_light(light: Option<u32>) -> Result<(), String> {
    let written = match &light {
        Some(light) => unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PERSONALIZE,
                APPS_LIGHT,
                REG_DWORD.0,
                Some((&raw const *light).cast()),
                size_of::<u32>() as u32,
            )
        },
        None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PERSONALIZE, APPS_LIGHT) },
    };
    if light.is_some() || written != ERROR_FILE_NOT_FOUND {
        written.ok().map_err(text)?;
    }
    let area = w!("ImmersiveColorSet");
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(area.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            2000,
            None,
        );
    }
    Ok(())
}

fn animate(on: bool) -> Result<(), String> {
    unsafe {
        SystemParametersInfoW(
            SPI_SETCLIENTAREAANIMATION,
            0,
            Some(usize::from(on) as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(text)
}

static DRAG_CONTENTS: Changed<bool> = Changed::new("drag-full-windows", settings_before);

fn drag_contents(on: bool) -> Result<(), String> {
    unsafe {
        SystemParametersInfoW(
            SPI_SETDRAGFULLWINDOWS,
            u32::from(on),
            None,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(text)
}

/// Lets go of the mouse button and keys a case that ran out of time still
/// holds, and puts back the setting it changed, so this desktop stays usable.
pub fn let_go() -> Result<(), String> {
    let independent_steps = [
        release_input(),
        ANIMATIONS.put_back_or_keep(animate),
        DRAG_CONTENTS.put_back_or_keep(drag_contents),
        APPS_LIGHT_IF_SET.put_back_or_keep(set_apps_light),
        TASKBAR_HIDES.put_back_or_keep(set_taskbar_hides),
    ];
    independent_steps.into_iter().collect()
}

fn release_input() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_K, VK_LBUTTON, VK_LMENU, VK_LSHIFT,
    };
    let held = |key: VIRTUAL_KEY| {
        let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
        state < 0
    };
    if held(VK_LBUTTON) {
        mouse(MOUSEEVENTF_LEFTUP)?;
    }
    for key in [VK_LCONTROL, VK_LSHIFT, VK_LMENU, VK_K] {
        if held(key) {
            send(keyboard(key, KEYEVENTF_KEYUP))?;
        }
    }
    Ok(())
}

pub struct TakenShortcut;

impl Drop for TakenShortcut {
    fn drop(&mut self) {
        use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
        let _ = unsafe { UnregisterHotKey(None, 1) };
    }
}

/// A console window the case opened, closed when dropped.
pub struct Console {
    child: std::process::Child,
    pub title: String,
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
