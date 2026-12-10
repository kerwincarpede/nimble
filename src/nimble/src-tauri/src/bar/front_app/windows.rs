//! The app in front on Windows: the process that owns the foreground
//! window, named after its executable, with the icon Nimble already reads
//! for Leader Cuts.

use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::PWSTR;

use super::FrontApp;
use crate::runtime::action::AppId;

fn executable(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        );
        let _ = CloseHandle(process);
        read.ok()?;
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// The name people know an app by: its executable without the folder or
/// the `.exe`.
fn name_of(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file)
        .to_owned()
}

pub(in crate::bar) fn is_running(pid: i32) -> bool {
    let Ok(pid) = u32::try_from(pid) else {
        return false;
    };
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0;
        let alive =
            GetExitCodeProcess(process, &raw mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(process);
        alive
    }
}

pub(in crate::bar) fn current_front_app() -> Option<FrontApp> {
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    if pid == 0 {
        return None;
    }
    let mut last = LAST.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some(app) = last
        .as_ref()
        .filter(|app| app.pid == i32::try_from(pid).unwrap_or(-1))
    {
        return Some(app.clone());
    }
    let path = executable(pid)?;
    // Reading an icon touches the disk, so it happens once per app switch.
    let icon = crate::app_icon::of(&AppId::Exe { path: path.clone() });
    let app = FrontApp {
        pid: i32::try_from(pid).ok()?,
        name: name_of(&path),
        bundle_id: None,
        icon,
    };
    *last = Some(app.clone());
    Some(app)
}

/// The app last read, so polling the same app costs no icon read.
static LAST: std::sync::Mutex<Option<FrontApp>> = std::sync::Mutex::new(None);

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn an_app_is_named_after_its_executable() {
        assert_eq!(
            name_of(r"C:\Program Files\Notepad++\notepad++.exe"),
            "notepad++"
        );
        assert_eq!(name_of(r"C:\Windows\EXPLORER.EXE"), "EXPLORER");
        assert_eq!(name_of("code"), "code");
    }
}
