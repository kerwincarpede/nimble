use std::{
    collections::HashSet,
    mem::size_of,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use tauri::AppHandle;
use windows::{
    Win32::{
        Devices::Display::{
            DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
            DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
            DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo,
            GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
        },
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HWND, LPARAM, RECT, WPARAM},
        Graphics::{
            Dwm::{DWM_CLOAKED_SHELL, DWMWA_CLOAKED, DwmGetWindowAttribute},
            Gdi::{
                DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC,
                HMONITOR, MONITOR_DEFAULTTONULL, MONITORINFO, MONITORINFOEXW, MonitorFromRect,
            },
        },
        Storage::{EnhancedStorage::PKEY_AppUserModel_ID, FileSystem::SearchPathW},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
            StructuredStorage::{PropVariantClear, PropVariantToStringAlloc},
        },
        UI::HiDpi::{
            DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor,
            MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
        },
        UI::Shell::{
            IVirtualDesktopManager,
            PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            VirtualDesktopManager,
        },
        UI::WindowsAndMessaging::{
            EDD_GET_DEVICE_INTERFACE_NAME, EnumChildWindows, EnumWindows, GA_ROOTOWNER, GW_OWNER,
            GWL_EXSTYLE, GetAncestor, GetForegroundWindow, GetLastActivePopup, GetWindow,
            GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId,
            IsIconic, IsWindowVisible, IsZoomed, MONITORINFOF_PRIMARY, SMTO_ABORTIFHUNG,
            SW_MINIMIZE, SW_RESTORE, SW_SHOWMAXIMIZED, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS,
            SWP_NOACTIVATE, SWP_NOZORDER, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos,
            ShowWindowAsync, SwitchToThisWindow, WM_NULL, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW,
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};

use crate::{
    runtime::action::AppId,
    tiling::{
        WindowHandle, WindowId,
        win32::{APP_FRAME, CORE_WINDOW, WindowOwner, window_app, window_matches},
        win32_desktop,
    },
    workspace::apps::{
        self,
        windows::{app_of_pid, current_program, process_matches},
    },
};

use super::{
    Display, Rect, RunningApp, Window, WindowAccess,
    display_names::{MonitorName, NameCache, display_name},
    leader::{LeaderWindow, MinimiseRequest},
    managed,
};

const FOCUS_REQUESTS: Duration = Duration::from_millis(900);
const FOCUS_WAIT: Duration = Duration::from_millis(100);
const FOCUS_SETTLE: Duration = Duration::from_millis(30);
const FOCUS_POLL_CAP: Duration = Duration::from_millis(10);
// A window on another virtual desktop is in front before Windows finishes
// switching to it.
const DESKTOP_SWITCH: Duration = Duration::from_secs(2);

const MAXIMISED_TOLERANCE: u32 = 8;

type AppWindow = (HWND, u32, String);

pub(in crate::workspace) struct Desktop(DPI_AWARENESS_CONTEXT);

impl Desktop {
    pub(in crate::workspace) fn open(_: &AppHandle) -> Result<Self, String> {
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            return Err(
                "Windows could not select per-monitor DPI coordinates for placement.".into(),
            );
        }
        Ok(Self(previous))
    }

    pub(in crate::workspace) fn foreground(&self) -> Option<usize> {
        let window = unsafe { GetForegroundWindow() };
        (!window.is_invalid()).then_some(window.0 as usize)
    }

    pub(in crate::workspace) fn cut_key(&self, handle: &(HWND, u32, String)) -> usize {
        handle.0.0 as usize
    }

    /// The app's windows from most to least recently used, which is how Windows lists them.
    pub(in crate::workspace) fn recent_windows(
        &self,
        app: &AppId,
    ) -> Result<Vec<Window<AppWindow>>, String> {
        self.windows(app)
    }

    pub(in crate::workspace) fn check_access(&self) -> Result<(), String> {
        Ok(())
    }

    pub(in crate::workspace) fn running_apps(&self) -> Vec<RunningApp> {
        let mut windows: Vec<HWND> = Vec::new();
        if unsafe { EnumWindows(Some(collect_top), LPARAM(&raw mut windows as isize)) }.is_err() {
            return Vec::new();
        }
        let _com = ComApartment::enter();
        let mut buffer = vec![0; 32_768];
        let mut pids = HashSet::new();
        let mut running: Vec<AppId> = Vec::new();
        for window in windows {
            let pid = window_pid(window);
            if pid != 0
                && pid != std::process::id()
                && normal_window(window)
                && (class_name(window) == APP_FRAME || pids.insert(pid))
            {
                running.extend(window_app(&mut LiveWindow {
                    window,
                    pid,
                    buffer: &mut buffer,
                }));
            }
        }
        if running.is_empty() {
            return Vec::new();
        }
        let names = apps::program_names(apps::installed());
        running
            .into_iter()
            .map(|app| RunningApp {
                name: names
                    .get(&apps::identity_key(&app))
                    .cloned()
                    .unwrap_or_else(|| fallback_name(&app)),
                app,
            })
            .collect()
    }

    pub(in crate::workspace) fn window_key(
        &self,
        (window, _, _): &(HWND, u32, String),
    ) -> Option<String> {
        normal_window(*window).then(|| format!("{:x}", window.0 as usize))
    }

    pub(super) fn leader_windows(&self, app: &AppId) -> Result<Vec<LeaderWindow>, String> {
        let resolved = resolve_leader_app(app);
        let app = resolved.as_ref().unwrap_or(app);
        let mut windows: Vec<HWND> = Vec::new();
        unsafe { EnumWindows(Some(collect_top), LPARAM(&raw mut windows as isize)) }
            .map_err(|error| format!("Could not read Windows application windows. {error}"))?;
        let mut buffer = vec![0; 32_768];
        let _com = ComApartment::enter();
        let desktops: Option<IVirtualDesktopManager> =
            unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).ok() };
        Ok(windows
            .into_iter()
            .filter_map(|window| {
                let pid = window_pid(window);
                (pid != 0
                    && pid != std::process::id()
                    && leader_window(window)
                    && on_virtual_desktop(window, desktops.as_ref())
                    && window_matches(
                        &mut LiveWindow {
                            window,
                            pid,
                            buffer: &mut buffer,
                        },
                        app,
                    ))
                .then_some(LeaderWindow {
                    id: window.0 as usize as u64,
                    pid,
                })
            })
            .collect())
    }

    pub(super) fn leader_owner(&self, window: LeaderWindow) -> u64 {
        window.id
    }

    pub(super) fn leader_front(&self) -> Option<u64> {
        let front = front_leader_window();
        (front != 0).then_some(front)
    }

    pub(super) fn leader_minimised(&self, selected: LeaderWindow) -> bool {
        let window = HWND(selected.id as usize as *mut _);
        window_pid(window) == selected.pid && unsafe { IsIconic(window).as_bool() }
    }

    // A busy app minimises only once it reads its messages. If it answers one and
    // still is not minimised, the user has brought the window back.
    pub(super) fn leader_minimising(&self, selected: LeaderWindow) -> bool {
        let window = HWND(selected.id as usize as *mut _);
        let answered = unsafe {
            SendMessageTimeoutW(
                window,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                100,
                None,
            )
        };
        answered.0 == 0
            || crate::leader::wait_for(
                || self.leader_minimised(selected),
                Duration::from_millis(60),
                Duration::from_millis(10),
            )
    }

    pub(super) fn set_leader_minimised(
        &self,
        selected: LeaderWindow,
        minimise: bool,
    ) -> Result<MinimiseRequest, String> {
        let window = leader_hwnd(selected)?;
        let command = if minimise {
            SW_MINIMIZE
        } else if unsafe { !IsIconic(window).as_bool() && IsZoomed(window).as_bool() } {
            // A late minimise may still be queued. SW_RESTORE would shrink this window.
            SW_SHOWMAXIMIZED
        } else {
            SW_RESTORE
        };
        if !unsafe { ShowWindowAsync(window, command).as_bool() } {
            return Err(
                "Windows refused the request to change the application's minimised state.".into(),
            );
        }
        let observed = crate::backoff::wait_until(
            || {
                window_pid(window) == selected.pid
                    && unsafe { IsIconic(window).as_bool() } == minimise
            },
            Duration::from_millis(450),
            Duration::from_millis(15),
        );
        Ok(MinimiseRequest { observed })
    }

    pub(super) fn focus_leader_window(&self, selected: LeaderWindow) -> Result<(), String> {
        let window = leader_hwnd(selected)?;
        if unsafe { IsIconic(window).as_bool() } {
            self.set_leader_minimised(selected, false)?;
        }
        let target = unsafe {
            let popup = GetLastActivePopup(window);
            if IsWindowVisible(popup).as_bool() && !IsIconic(popup).as_bool() {
                popup
            } else {
                window
            }
        };
        let focused = || {
            front_leader_window() == selected.id
                && cloak(window) == 0
                && !unsafe { IsIconic(window).as_bool() }
        };
        if focused() {
            return Ok(());
        }
        let started = Instant::now();
        let mut switch_tried = false;
        let mut was_in_front = false;
        loop {
            let in_front = front_leader_window() == selected.id;
            was_in_front |= in_front;
            let requesting = started.elapsed() < FOCUS_REQUESTS;
            if !requesting && !was_in_front {
                break;
            }
            if requesting && !in_front {
                leader_hwnd(selected)?;
                crate::foreground::claim();
                // Windows handles the claim on another thread.
                std::thread::sleep(Duration::from_millis(10));
                let _ = unsafe { SetForegroundWindow(target) };
                if !switch_tried && started.elapsed() >= FOCUS_REQUESTS / 3 {
                    switch_tried = true;
                    unsafe { SwitchToThisWindow(target, true) };
                }
            }
            // Another window can take focus back while the closed menu settles.
            if crate::backoff::wait_until(focused, FOCUS_WAIT, FOCUS_POLL_CAP)
                && crate::backoff::holds(focused, FOCUS_SETTLE, FOCUS_POLL_CAP)
            {
                return Ok(());
            }
            if started.elapsed() >= DESKTOP_SWITCH {
                break;
            }
        }
        Err("Windows did not focus the application window.".into())
    }

    pub(in crate::workspace) fn displays(&self) -> Result<Vec<Display>, String> {
        let mut query = DisplayQuery {
            displays: Vec::new(),
            names: monitor_names(),
        };
        let found = unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(collect_display),
                LPARAM(&raw mut query as isize),
            )
        };
        if !found.as_bool() || query.displays.is_empty() {
            return Err("No Windows display work areas could be read.".into());
        }
        Ok(query.displays)
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

/// The DPI of the display with this work area, so gaps can follow its scale.
pub(in crate::workspace) fn display_dpi(work_area: Rect) -> Option<u32> {
    let area = RECT {
        left: work_area.x,
        top: work_area.y,
        right: work_area.x + work_area.width,
        bottom: work_area.y + work_area.height,
    };
    let (mut x, mut y) = (0, 0);
    unsafe {
        let monitor = MonitorFromRect(&raw const area, MONITOR_DEFAULTTONULL);
        if monitor.is_invalid() {
            return None;
        }
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut x, &raw mut y).ok()?;
    }
    (x > 0).then_some(x)
}

fn wide(values: &[u16]) -> String {
    String::from_utf16_lossy(values.split(|value| *value == 0).next().unwrap_or_default())
}

fn rectangle(rect: RECT) -> Rect {
    Rect::from_edges(rect.left, rect.top, rect.right, rect.bottom)
}

struct DisplayQuery {
    displays: Vec<Display>,
    names: Vec<MonitorName>,
}

fn display_paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    for _ in 0..3 {
        let (mut path_count, mut mode_count) = (0, 0);
        if unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
        } != ERROR_SUCCESS
        {
            break;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let result = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if result == ERROR_SUCCESS {
            paths.truncate(path_count as usize);
            return paths;
        }
        if result != ERROR_INSUFFICIENT_BUFFER {
            break;
        }
    }
    Vec::new()
}

/// Each connected display's name and whether it is the computer's own panel.
pub(crate) fn cached_display_names(connected: &[(String, String)]) -> Vec<(String, bool)> {
    static NAMES: Mutex<NameCache> = Mutex::new(NameCache::new());
    NAMES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .details(connected, monitor_names)
}

fn monitor_names() -> Vec<MonitorName> {
    display_paths()
        .into_iter()
        .filter_map(|path| {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..DISPLAYCONFIG_SOURCE_DEVICE_NAME::default()
            };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                ..DISPLAYCONFIG_TARGET_DEVICE_NAME::default()
            };
            if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0
                || unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0
            {
                return None;
            }
            const FRIENDLY_NAME_FROM_EDID: u32 = 1;
            let has_model = unsafe { target.flags.Anonymous.value } & FRIENDLY_NAME_FROM_EDID != 0;
            let technology = target.outputTechnology;
            Some(MonitorName {
                built_in: technology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                    || technology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                    || technology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
                source: wide(&source.viewGdiDeviceName),
                path: wide(&target.monitorDevicePath),
                model: if has_model {
                    wide(&target.monitorFriendlyDeviceName)
                } else {
                    String::new()
                },
            })
        })
        .collect()
}

unsafe extern "system" fn collect_display(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..MONITORINFO::default()
        },
        ..MONITORINFOEXW::default()
    };
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..DISPLAY_DEVICEW::default()
    };
    unsafe {
        if GetMonitorInfoW(monitor, &raw mut info.monitorInfo).as_bool() {
            let device_found = EnumDisplayDevicesW(
                PCWSTR(info.szDevice.as_ptr()),
                0,
                &raw mut device,
                EDD_GET_DEVICE_INTERFACE_NAME,
            );
            let device_id = wide(&device.DeviceID);
            let fallback_name = wide(&info.szDevice);
            let id = if device_found.as_bool() && !device_id.is_empty() {
                device_id.clone()
            } else {
                fallback_name.clone()
            };
            let query = &mut *(data.0 as *mut DisplayQuery);
            let (name, former_name) = display_name(&query.names, &fallback_name, &device_id);
            let bounds = rectangle(info.monitorInfo.rcMonitor);
            query.displays.push(Display {
                id,
                name,
                work_area: rectangle(info.monitorInfo.rcWork),
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                former_name,
                screen: super::Screen {
                    built_in: false,
                    resolution: Some((bounds.width, bounds.height)),
                    bounds: Some(bounds),
                },
            });
        }
    }
    true.into()
}

struct WindowQuery<'a> {
    app: &'a AppId,
    windows: Vec<Window<AppWindow>>,
    buffer: Vec<u16>,
}

fn windows_of(app: &AppId) -> Result<Vec<Window<AppWindow>>, String> {
    let _com = ComApartment::enter();
    let mut query = WindowQuery {
        app,
        windows: Vec::new(),
        buffer: vec![0; 32_768],
    };
    unsafe { EnumWindows(Some(collect_window), LPARAM(&raw mut query as isize)) }
        .map_err(|error| format!("Could not read Windows application windows. {error}"))?;
    Ok(query.windows)
}

impl WindowAccess for Desktop {
    type Handle = (HWND, u32, String);

    fn capture_assignment(
        &self,
        (window, _, _): &Self::Handle,
    ) -> (super::CapturedAssignment, Option<Rect>) {
        managed::capture(&managed_handle(*window))
    }

    fn connected_displays(&self) -> Option<Vec<Display>> {
        self.displays().ok()
    }

    fn hidden_by_nimble(&self, (window, _, _): &Self::Handle) -> bool {
        hidden_by_nimble(*window)
    }

    fn kind(&self, (window, _, _): &Self::Handle) -> super::WindowKind {
        if unsafe { IsIconic(*window) }.as_bool() && !hidden_by_nimble(*window) {
            super::WindowKind::Minimised
        } else if !normal_window(*window) {
            super::WindowKind::Other
        } else if win32_desktop::may_open_before_the_main_window(*window) {
            super::WindowKind::Fixed
        } else {
            super::WindowKind::Main
        }
    }

    fn send_to_desk(&self, (window, pid, _): &Self::Handle, desk: &str) -> Result<(), String> {
        managed::send(*pid as i32, &managed_handle(*window), desk)
    }

    fn order_desk(&self, desk: &str, windows: &[Self::Handle]) -> Result<(), String> {
        let windows: Vec<_> = windows
            .iter()
            .map(|(window, pid, _)| (*pid as i32, managed_handle(*window)))
            .collect();
        managed::order(desk, &windows)
    }

    fn place_bench_frame(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        managed::place(window.1 as i32, &managed_handle(window.0), rect, || {
            self.place(window, app, rect)
        })
    }

    fn routes_desks(&self) -> bool {
        true
    }

    fn manages_desks(&self) -> bool {
        managed::available()
    }

    fn desk_note(&self, desk: Option<&str>) -> Option<String> {
        managed::note(desk)
    }

    fn select_desk(&self, desk: &str) -> Result<(), String> {
        managed::select(desk)
    }

    fn set_desk_layout(&self, desk: &str, mode: crate::tiling::tree::Mode) -> Result<(), String> {
        managed::set_layout(desk, mode)
    }

    fn focus_visible(&self) {
        crate::manager::focus_visible_after_bench();
    }

    fn window_identity(
        &self,
        (window, pid, _): &Self::Handle,
        _app: &AppId,
    ) -> super::WindowIdentity {
        let _com = ComApartment::enter();
        super::WindowIdentity {
            app: window_app(&mut LiveWindow {
                window: *window,
                pid: *pid,
                buffer: &mut vec![0; 32_768],
            }),
            ..super::WindowIdentity::default()
        }
    }

    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        windows_of(app)
    }

    fn place(
        &self,
        (window, pid, title): &Self::Handle,
        app: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        verify_window(*window, *pid, app, title)?;
        if unsafe { IsIconic(*window) }.as_bool() {
            return Err("Restore the minimised window and run the Bench again.".into());
        }
        if unsafe { IsZoomed(*window) }.as_bool() {
            if win32_desktop::covers_monitor(*window) {
                return Err("Leave full screen and run the Bench again.".into());
            }
            if shown_frame(*window).is_some_and(|frame| frame.near(rect, MAXIMISED_TOLERANCE)) {
                return Ok(());
            }
            unmaximise(*window)?;
            move_to(*window, rect)?;
            if fills_work_area(rect) {
                let _ = unsafe { ShowWindowAsync(*window, SW_SHOWMAXIMIZED) };
            }
            return Ok(());
        }
        move_to(*window, rect)
    }

    fn focus(&self, (window, pid, title): &Self::Handle, app: &AppId) -> Result<(), String> {
        verify_window(*window, *pid, app, title)?;
        if unsafe { IsIconic(*window) }.as_bool() {
            let _ = unsafe { ShowWindowAsync(*window, SW_RESTORE) };
        }
        crate::foreground::activate(*window);
        Ok(())
    }
}

fn managed_handle(window: HWND) -> WindowHandle {
    WindowHandle::new(window.0 as usize as WindowId)
}

fn hidden_by_nimble(window: HWND) -> bool {
    crate::manager::hidden_windows()
        .minimised
        .contains(&(window.0 as usize as WindowId))
}

fn verify_window(window: HWND, pid: u32, app: &AppId, title: &str) -> Result<(), String> {
    let _com = ComApartment::enter();
    if window_pid(window) != pid
        || !window_matches(
            &mut LiveWindow {
                window,
                pid,
                buffer: &mut vec![0; 32_768],
            },
            app,
        )
        || window_title(window) != title
    {
        return Err("The window changed before it could be moved.".into());
    }
    Ok(())
}

fn shown_frame(window: HWND) -> Option<Rect> {
    visible_frame(window).or_else(|| outer_frame(window))
}

fn unmaximise(window: HWND) -> Result<(), String> {
    let _ = unsafe { ShowWindowAsync(window, SW_SHOWNOACTIVATE) };
    crate::backoff::wait_until(
        || !unsafe { IsZoomed(window) }.as_bool(),
        Duration::from_millis(900),
        Duration::from_millis(15),
    )
    .then_some(())
    .ok_or_else(|| "The window stayed maximised. Restore it and run the Bench again.".into())
}

fn fills_work_area(rect: Rect) -> bool {
    let area = RECT {
        left: rect.x,
        top: rect.y,
        right: rect.x + rect.width,
        bottom: rect.y + rect.height,
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    let found = unsafe {
        let monitor = MonitorFromRect(&raw const area, MONITOR_DEFAULTTONULL);
        GetMonitorInfoW(monitor, &raw mut info).as_bool()
    };
    found && rectangle(info.rcWork).near(rect, MAXIMISED_TOLERANCE)
}

fn move_to(window: HWND, rect: Rect) -> Result<(), String> {
    for _ in 0..2 {
        set_frame(window, rect)?;
        for _ in 0..8 {
            if shown_frame(window).is_some_and(|frame| frame.near(rect, 2)) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(60));
        }
    }
    if shown_frame(window).is_some_and(|frame| super::settled_near(frame, rect)) {
        return Ok(());
    }
    Err("The window did not accept the requested position or size. Check its minimum size and display scaling.".into())
}

fn set_frame(window: HWND, rect: Rect) -> Result<(), String> {
    let outer = outer_frame(window).ok_or("Could not read the Windows window bounds.")?;
    let frame = visible_frame(window).unwrap_or(outer);
    unsafe {
        SetWindowPos(
            window,
            None,
            rect.x - (frame.x - outer.x),
            rect.y - (frame.y - outer.y),
            (rect.width + outer.width - frame.width).max(1),
            (rect.height + outer.height - frame.height).max(1),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        )
    }
    .map_err(|error| {
        format!(
            "Windows denied the window move. Check whether the application is elevated. {error}"
        )
    })
}

fn window_title(window: HWND) -> String {
    crate::win32_window::title(window, &mut vec![0; 32_768])
}

fn outer_frame(window: HWND) -> Option<Rect> {
    let mut bounds = RECT::default();
    unsafe { GetWindowRect(window, &raw mut bounds) }.ok()?;
    Some(rectangle(bounds))
}

fn visible_frame(window: HWND) -> Option<Rect> {
    crate::win32_window::visible_bounds(window).map(rectangle)
}

fn fallback_name(app: &AppId) -> String {
    match app {
        AppId::Exe { path } => {
            let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
            file.strip_suffix(".exe")
                .or_else(|| file.strip_suffix(".EXE"))
                .unwrap_or(file)
                .to_owned()
        }
        AppId::Aumid { id } => id
            .split_once('!')
            .map_or(id.as_str(), |(family, _)| family)
            .split('_')
            .next()
            .unwrap_or(id)
            .to_owned(),
        AppId::BundleId { id } | AppId::DesktopId { id } => id.clone(),
    }
}

fn ignored_class(class: &str) -> bool {
    crate::tiling::win32::part_of_shell(class)
}

fn class_name(window: HWND) -> String {
    crate::win32_window::class_name(window)
}

struct ComApartment(bool);

impl ComApartment {
    fn enter() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn on_virtual_desktop(window: HWND, desktops: Option<&IVirtualDesktopManager>) -> bool {
    if cloak(window) == 0 {
        return true;
    }
    desktops.is_some_and(|desktops| unsafe {
        desktops
            .IsWindowOnCurrentVirtualDesktop(window)
            .is_ok_and(|current| !current.as_bool())
    })
}

pub(in crate::workspace) fn frame_app_id(window: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(window).ok()?;
        let mut value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let raw = PropVariantToStringAlloc(&value);
        let _ = PropVariantClear(&raw mut value);
        let raw = raw.ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        id.filter(|id| !id.is_empty())
    }
}

struct LiveWindow<'a> {
    window: HWND,
    pid: u32,
    buffer: &'a mut [u16],
}

impl LiveWindow<'_> {
    fn content_pids(&self) -> Vec<u32> {
        let mut children: Vec<HWND> = Vec::new();
        let _ = unsafe {
            EnumChildWindows(
                Some(self.window),
                Some(collect_top),
                LPARAM(&raw mut children as isize),
            )
        };
        children
            .into_iter()
            .filter(|child| class_name(*child) == CORE_WINDOW)
            .map(window_pid)
            .collect()
    }
}

impl WindowOwner for LiveWindow<'_> {
    fn class(&self) -> String {
        class_name(self.window)
    }

    fn frame_id(&self) -> Option<String> {
        frame_app_id(self.window)
    }

    fn content_matches(&mut self, app: &AppId) -> bool {
        self.content_pids()
            .into_iter()
            .any(|pid| process_matches(pid, app, self.buffer))
    }

    fn content_app(&mut self) -> Option<AppId> {
        self.content_pids()
            .into_iter()
            .filter_map(|pid| app_of_pid(pid, self.buffer))
            .find(|app| matches!(app, AppId::Aumid { .. }))
    }

    fn process_matches(&mut self, app: &AppId) -> bool {
        process_matches(self.pid, app, self.buffer)
    }

    fn process_app(&mut self) -> Option<AppId> {
        app_of_pid(self.pid, self.buffer)
    }
}

fn window_pid(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    pid
}

pub(super) fn front_leader_window() -> u64 {
    leader_window_id(unsafe { GetForegroundWindow() })
}

pub(super) fn leader_window_id(foreground: HWND) -> u64 {
    unsafe {
        if foreground.0.is_null() {
            return 0;
        }
        let root = GetAncestor(foreground, GA_ROOTOWNER);
        if root.0.is_null() || leader_window(foreground) {
            foreground.0 as usize as u64
        } else {
            root.0 as usize as u64
        }
    }
}

fn leader_hwnd(selected: LeaderWindow) -> Result<HWND, String> {
    let window = HWND(selected.id as usize as *mut _);
    if window_pid(window) == selected.pid && leader_window(window) {
        Ok(window)
    } else {
        Err("The application window closed or changed.".into())
    }
}

fn resolve_leader_app(app: &AppId) -> Option<AppId> {
    let AppId::Exe { path } = app else {
        return None;
    };
    if std::path::Path::new(path).is_absolute() {
        return current_program(path, &[]).map(|path| AppId::Exe { path });
    }
    let mut buffer = vec![0; 32_768];
    let len = unsafe {
        SearchPathW(
            PCWSTR::null(),
            &HSTRING::from(path),
            w!(".exe"),
            Some(&mut buffer),
            None,
        )
    } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    Some(AppId::Exe {
        path: String::from_utf16(&buffer[..len]).ok()?,
    })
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

fn leader_window(window: HWND) -> bool {
    unsafe {
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        let class = class_name(window);
        let taskbar = style & WS_EX_APPWINDOW.0 != 0;
        IsWindowVisible(window).as_bool()
            && cloak(window) & !DWM_CLOAKED_SHELL == 0
            && (taskbar
                || (GetWindow(window, GW_OWNER).is_err()
                    && style & WS_EX_NOACTIVATE.0 == 0
                    && GetWindowTextLengthW(window) != 0))
            && style & WS_EX_TOOLWINDOW.0 == 0
            && !ignored_class(&class)
            && class != "Shell_SecondaryTrayWnd"
    }
}

fn normal_window(window: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        IsWindowVisible(window).as_bool()
            && cloaked == 0
            && (!IsIconic(window).as_bool() || hidden_by_nimble(window))
            && GetWindow(window, GW_OWNER).is_err()
            && style & WS_EX_TOOLWINDOW.0 == 0
            && !window_title(window).trim().is_empty()
            && !ignored_class(&class_name(window))
    }
}

unsafe extern "system" fn collect_top(window: HWND, data: LPARAM) -> BOOL {
    let windows = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    windows.push(window);
    true.into()
}

fn helper_window(window: HWND) -> bool {
    let helper = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    style & helper == helper
}

unsafe extern "system" fn collect_window(window: HWND, data: LPARAM) -> BOOL {
    let query = unsafe { &mut *(data.0 as *mut WindowQuery<'_>) };
    let mut pid = 0;
    let mut cloaked = 0u32;
    unsafe {
        GetWindowThreadProcessId(window, Some(&raw mut pid));
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        if IsWindowVisible(window).as_bool()
            && cloaked == 0
            && pid != std::process::id()
            && !helper_window(window)
            && !ignored_class(&class_name(window))
            && window_matches(
                &mut LiveWindow {
                    window,
                    pid,
                    buffer: &mut query.buffer,
                },
                query.app,
            )
            && let Some(frame) = visible_frame(window).or_else(|| outer_frame(window))
        {
            let title = window_title(window);
            query.windows.push(Window {
                handle: (window, pid, title.clone()),
                frame,
                title,
            });
        }
    }
    true.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_explorer_windows_leave_out_the_taskbar_and_the_desktop() {
        let system = std::env::var("SystemRoot").unwrap();
        let explorer = AppId::Exe {
            path: format!("{system}\\explorer.exe"),
        };
        for window in windows_of(&explorer).unwrap() {
            let class = class_name(window.handle.0);
            assert!(!ignored_class(&class), "{class}");
        }
    }

    #[test]
    fn an_apps_invisible_helper_window_does_not_count_as_a_second_window() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, ShowWindow, WINDOW_EX_STYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
            WS_POPUP,
        };
        use windows::core::w;

        const APP: &str = "NIMBLE_TEST_APP_WITH_HELPER";
        if std::env::var_os(APP).is_some() {
            let helper = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW;
            for (style, title) in [(helper, w!("")), (WINDOW_EX_STYLE(0), w!("Notes"))] {
                unsafe {
                    let window = CreateWindowExW(
                        style,
                        w!("Static"),
                        title,
                        WS_POPUP,
                        -30_000,
                        -30_000,
                        40,
                        40,
                        None,
                        None,
                        None,
                        None,
                    )
                    .unwrap();
                    let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                }
            }
            println!("\nwindows open");
            let _ = std::io::stdin().read_line(&mut String::new());
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("notes.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let name = "workspace::layout::windows::tests::\
            an_apps_invisible_helper_window_does_not_count_as_a_second_window";
        let mut running = Command::new(&program)
            .args(["--exact", name, "--nocapture"])
            .env(APP, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(running.stdout.take().unwrap());
        assert!(
            output
                .lines()
                .map_while(Result::ok)
                .any(|line| line == "windows open")
        );
        let app = AppId::Exe {
            path: program.to_str().unwrap().into(),
        };
        let titles: Vec<_> = windows_of(&app)
            .unwrap()
            .into_iter()
            .map(|window| window.title)
            .collect();
        drop(running.stdin.take());
        running.wait().unwrap();
        assert_eq!(titles, ["Notes"]);
    }

    #[test]
    fn a_leader_cut_finds_the_version_of_an_app_installed_now() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("app-1.0.10");
        std::fs::create_dir(&current).unwrap();
        std::fs::write(current.join("Chat.exe"), "").unwrap();
        std::fs::write(dir.path().join("Update.exe"), "").unwrap();
        let exe = |path: std::path::PathBuf| AppId::Exe {
            path: path.to_str().unwrap().into(),
        };
        assert_eq!(
            resolve_leader_app(&exe(dir.path().join("app-1.0.9").join("Chat.exe"))),
            Some(exe(current.join("Chat.exe")))
        );
    }

    #[test]
    fn running_apps_fall_back_to_readable_names() {
        assert_eq!(
            fallback_name(&AppId::Exe {
                path: "C:\\Program Files\\Tool\\Tool.exe".into()
            }),
            "Tool"
        );
        assert_eq!(
            fallback_name(&AppId::Aumid {
                id: "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into()
            }),
            "Microsoft.WindowsTerminal"
        );
        assert!(ignored_class("Progman"));
        assert!(ignored_class("Shell_SecondaryTrayWnd"));
        assert!(ignored_class(CORE_WINDOW));
        assert!(!ignored_class(APP_FRAME));
        assert!(!ignored_class("CabinetWClass"));
        assert!(!ignored_class("Chrome_WidgetWin_1"));
    }
}
