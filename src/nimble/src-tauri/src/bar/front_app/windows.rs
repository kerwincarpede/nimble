//! The app in front on Windows: the process that owns the foreground
//! window, named as Windows names it, with the icon Nimble already reads
//! for Leader Cuts.

use windows::Win32::Foundation::{HWND, STILL_ACTIVE};
use windows::Win32::Storage::EnhancedStorage::PKEY_FileDescription;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, PROCESS_NAME_WIN32, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{HSTRING, PWSTR};

use super::FrontApp;
use crate::runtime::action::AppId;

pub(in crate::bar) fn executable(pid: u32) -> Option<String> {
    unsafe {
        let process = crate::win32_handle::open_process(pid)?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let read = QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        );
        drop(process);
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

const MAX_SHOWN_NAMES: usize = 64;

static SHOWN_NAMES: std::sync::Mutex<Vec<(AppId, String)>> = std::sync::Mutex::new(Vec::new());

fn shown_name(app: &AppId) -> Option<String> {
    {
        let mut cache = SHOWN_NAMES
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(index) = cache.iter().position(|(key, _)| key == app) {
            let entry = cache.remove(index);
            let value = entry.1.clone();
            cache.push(entry);
            return Some(value);
        }
    }
    let (location, described) = match app {
        AppId::Exe { path } => (path.clone(), true),
        AppId::Aumid { id } => (format!("shell:AppsFolder\\{id}"), false),
        AppId::BundleId { .. } | AppId::DesktopId { .. } => return None,
    };
    let name = std::thread::spawn(move || {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .ok()?;
        let name = read_name(&HSTRING::from(location), described);
        unsafe { CoUninitialize() };
        name
    })
    .join()
    .ok()
    .flatten()
    .map(|name| name.trim().to_owned())
    .filter(|name| !name.is_empty())?;
    let mut cache = SHOWN_NAMES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if let Some(index) = cache.iter().position(|(key, _)| key == app) {
        cache.remove(index);
    } else if cache.len() >= MAX_SHOWN_NAMES {
        cache.remove(0);
    }
    cache.push((app.clone(), name.clone()));
    Some(name)
}

fn read_name(location: &HSTRING, described: bool) -> Option<String> {
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(location, None::<&IBindCtx>).ok()?;
        let text = if described {
            item.GetString(&PKEY_FileDescription)
        } else {
            item.GetDisplayName(SIGDN_NORMALDISPLAY)
        }
        .ok()?;
        let name = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        name
    }
}

fn app_of(window: HWND, pid: u32) -> Option<AppId> {
    let class = crate::win32_window::class_name(window);
    if class == crate::tiling::win32::APP_FRAME {
        return crate::workspace::app_of_frame(window);
    }
    executable(pid).map(|path| AppId::Exe { path })
}

pub(in crate::bar) fn is_running(pid: i32) -> bool {
    let Ok(pid) = u32::try_from(pid) else {
        return false;
    };
    unsafe {
        let Some(process) = crate::win32_handle::open_process(pid) else {
            return false;
        };
        let mut code = 0;
        let alive =
            GetExitCodeProcess(process.0, &raw mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        drop(process);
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
        .filter(|(front, app)| {
            *front == window.0 as isize && app.pid == i32::try_from(pid).unwrap_or(-1)
        })
        .map(|(_, app)| app)
    {
        return Some(app.clone());
    }
    let id = app_of(window, pid)?;
    // Reading an icon touches the disk, so it happens once per app switch.
    let icon = crate::app_icon::of(&id);
    let name = shown_name(&id).unwrap_or_else(|| match &id {
        AppId::Exe { path } => name_of(path),
        other => crate::tiling::win32::app_name(other),
    });
    let app = FrontApp {
        pid: i32::try_from(pid).ok()?,
        name,
        bundle_id: None,
        icon,
    };
    *last = Some((window.0 as isize, app.clone()));
    Some(app)
}

pub(super) fn front_names() -> Vec<String> {
    let Some(app) = current_front_app() else {
        return Vec::new();
    };
    let file = u32::try_from(app.pid)
        .ok()
        .and_then(executable)
        .map(|path| name_of(&path));
    let program = file.as_ref().map(|name| format!("{name}.exe"));
    [Some(app.name), file, program]
        .into_iter()
        .flatten()
        .collect()
}

/// The app last read, so polling the same app costs no icon read.
static LAST: std::sync::Mutex<Option<(isize, FrontApp)>> = std::sync::Mutex::new(None);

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
