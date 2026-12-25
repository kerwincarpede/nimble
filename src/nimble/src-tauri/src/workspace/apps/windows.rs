use std::{ffi::c_void, mem::size_of, path::Path, thread};

use windows::{
    Win32::{
        Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree, PROPERTYKEY},
        Globalization::{CSTR_EQUAL, CompareStringOrdinal},
        Storage::{
            EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath},
            Packaging::Appx::GetApplicationUserModelId,
        },
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            RemoteDesktop::ProcessIdToSessionId,
            Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW},
        },
        UI::{
            Shell::{
                BHID_EnumItems, CommandLineToArgvW, FOLDERID_AppsFolder, IEnumShellItems,
                IShellItem, IShellItem2, KF_FLAG_DEFAULT, SHGetKnownFolderItem,
                SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
            },
            WindowsAndMessaging::FindWindowW,
        },
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, w},
};

use crate::runtime::action::AppId;
use crate::win32_handle::{OwnedHandle, open_process};

use super::{InstalledApp, is_helper};

const MAX_ENTRIES: usize = 5000;

struct ShellEntry {
    name: String,
    parsing: String,
    target: Option<String>,
    arguments: Option<String>,
}

pub(super) fn installed() -> Vec<InstalledApp> {
    apps_folder().into_iter().filter_map(listed).collect()
}

fn listed(entry: ShellEntry) -> Option<InstalledApp> {
    let mut app = entry_app(&entry)?;
    if let AppId::Exe { path } = &mut app {
        if is_helper_program(path) {
            return None;
        }
        let args = split_arguments(entry.arguments.as_deref().unwrap_or_default());
        if let Some(name) = started_by_updater(path, &args) {
            *path = newest_version(Path::new(path).parent()?, name)?;
        }
    }
    (!is_helper(&entry.name)).then_some(InstalledApp {
        name: entry.name,
        app,
    })
}

fn started_by_updater<'a>(program: &str, args: &'a [String]) -> Option<&'a str> {
    let file = Path::new(program).file_name()?;
    if !file.eq_ignore_ascii_case("Update.exe") {
        return None;
    }
    let flag = args
        .iter()
        .position(|arg| arg.eq_ignore_ascii_case("--processStart"))?;
    args.get(flag + 1).map(String::as_str)
}

fn newest_version(folder: &Path, name: &str) -> Option<String> {
    let version = |entry: std::fs::DirEntry| {
        let folder = entry.file_name().into_string().ok()?;
        let numbers: Vec<u64> = folder
            .strip_prefix("app-")?
            .split(['.', '-'])
            .map_while(|part| part.parse().ok())
            .collect();
        let program = entry.path().join(name);
        program.is_file().then_some((numbers, program))
    };
    let (_, program) = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(version)
        .max()?;
    program.into_os_string().into_string().ok()
}

fn split_arguments(arguments: &str) -> Vec<String> {
    let line = HSTRING::from(format!("app {arguments}"));
    let mut count = 0;
    let values = unsafe { CommandLineToArgvW(&line, &raw mut count) };
    if values.is_null() {
        return Vec::new();
    }
    let args = (1..usize::try_from(count).unwrap_or(0))
        .filter_map(|index| unsafe { (*values.add(index)).to_string() }.ok())
        .collect();
    unsafe { LocalFree(Some(HLOCAL(values.cast()))) };
    args
}

fn entry_app(entry: &ShellEntry) -> Option<AppId> {
    if let Some(target) = &entry.target
        && is_program(target)
        && Path::new(target).is_file()
    {
        return Some(AppId::Exe {
            path: target.clone(),
        });
    }
    is_package_aumid(&entry.parsing).then(|| AppId::Aumid {
        id: entry.parsing.clone(),
    })
}

fn is_program(path: &str) -> bool {
    let bytes = path.as_bytes();
    let absolute = (bytes.len() > 3 && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/'))
        || path.starts_with("\\\\");
    absolute && path.to_lowercase().ends_with(".exe")
}

fn is_helper_program(path: &str) -> bool {
    let file = path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    file.starts_with("unins") || file.starts_with("uninst") || file == "setup.exe"
}

fn is_package_aumid(name: &str) -> bool {
    name.split_once('!').is_some_and(|(family, app)| {
        !family.is_empty() && !app.is_empty() && !name.contains(['\\', '/', ':'])
    })
}

pub(super) fn check(apps: &[AppId]) -> Vec<bool> {
    let packaged: Vec<String> = if apps.iter().any(|app| matches!(app, AppId::Aumid { .. })) {
        apps_folder()
            .into_iter()
            .map(|entry| entry.parsing.to_lowercase())
            .collect()
    } else {
        Vec::new()
    };
    apps.iter()
        .map(|app| match app {
            AppId::Exe { path } if !Path::new(path).is_absolute() => true,
            AppId::Exe { path } => is_program(path) && Path::new(path).is_file(),
            AppId::Aumid { id } => packaged.contains(&id.to_lowercase()),
            _ => false,
        })
        .collect()
}

fn apps_folder() -> Vec<ShellEntry> {
    thread::spawn(|| {
        let initialised = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let entries = read_apps_folder().unwrap_or_default();
        if initialised {
            unsafe { CoUninitialize() };
        }
        entries
    })
    .join()
    .unwrap_or_default()
}

fn read_apps_folder() -> windows::core::Result<Vec<ShellEntry>> {
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }?;
    let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }?;
    let mut entries = Vec::new();
    while entries.len() < MAX_ENTRIES {
        let mut batch = [None];
        let mut fetched = 0u32;
        if unsafe { items.Next(&mut batch, Some(&raw mut fetched)) }.is_err() || fetched == 0 {
            break;
        }
        let Some(item) = batch[0].take() else {
            break;
        };
        let name = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }
            .ok()
            .and_then(|value| unsafe { take(value) });
        let parsing = unsafe { item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) }
            .ok()
            .and_then(|value| unsafe { take(value) });
        let (Some(name), Some(parsing)) = (name, parsing) else {
            continue;
        };
        let link = item.cast::<IShellItem2>().ok();
        let property = |key: &PROPERTYKEY| {
            let value = unsafe { link.as_ref()?.GetString(key) }.ok()?;
            unsafe { take(value) }
        };
        entries.push(ShellEntry {
            name,
            parsing,
            target: property(&PKEY_Link_TargetParsingPath),
            arguments: property(&PKEY_Link_Arguments),
        });
    }
    Ok(entries)
}

unsafe fn take(value: PWSTR) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let text = unsafe { value.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(value.as_ptr() as *const c_void)) };
    text.filter(|text| !text.is_empty())
}

pub(in crate::workspace) fn app_of_pid(pid: u32, buffer: &mut [u16]) -> Option<AppId> {
    let handle = open_process(pid)?;
    let output = PWSTR(buffer.as_mut_ptr());
    let mut size = buffer.len() as u32;
    if unsafe { GetApplicationUserModelId(handle.0, &mut size, Some(output)) } == ERROR_SUCCESS
        && let Some(id) = buffer[..size as usize].strip_suffix(&[0])
        && !id.is_empty()
    {
        return String::from_utf16(id).ok().map(|id| AppId::Aumid { id });
    }
    let mut size = buffer.len() as u32;
    unsafe { QueryFullProcessImageNameW(handle.0, PROCESS_NAME_WIN32, output, &mut size) }.ok()?;
    String::from_utf16(&buffer[..size as usize])
        .ok()
        .map(|path| AppId::Exe { path })
}

pub(super) fn same_path(left: &str, right: &str) -> bool {
    let wide = |path: &str| path.replace('/', "\\").encode_utf16().collect::<Vec<_>>();
    unsafe { CompareStringOrdinal(&wide(left), &wide(right), true) == CSTR_EQUAL }
}

/// The tiling window manager already running in this session, if any.
pub(in crate::workspace) fn window_manager_conflict() -> Option<String> {
    let session = session_of(std::process::id())?;
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Some("Cannot determine whether another window manager is running".into());
    };
    let snapshot = OwnedHandle(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    let mut names = Vec::new();
    let mut found = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while found.is_ok() {
        if session_of(entry.th32ProcessID) == Some(session) {
            let name = &entry.szExeFile;
            let length = name
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(name.len());
            names.push(String::from_utf16_lossy(&name[..length]));
        }
        found = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    crate::tiling::win32::conflict(names.iter().map(String::as_str))
}

fn is_file_explorer(app: &AppId) -> bool {
    let AppId::Exe { path } = app else {
        return false;
    };
    let system = std::env::var("SystemRoot").unwrap_or_default();
    same_path(path, "explorer.exe") || same_path(path, &format!("{system}\\explorer.exe"))
}

fn file_explorer_open() -> bool {
    unsafe { FindWindowW(w!("CabinetWClass"), PCWSTR::null()) }.is_ok()
}

pub(super) fn is_running(app: &AppId) -> bool {
    if is_file_explorer(app) {
        return file_explorer_open();
    }
    let Some(session) = session_of(std::process::id()) else {
        return false;
    };
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return false;
    };
    let snapshot = OwnedHandle(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    let mut buffer = vec![0; 32_768];
    let mut found = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while found.is_ok() {
        let pid = entry.th32ProcessID;
        if session_of(pid) == Some(session) && process_matches(pid, app, &mut buffer) {
            return true;
        }
        found = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    false
}

fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0;
    unsafe { ProcessIdToSessionId(pid, &mut session) }.ok()?;
    Some(session)
}

pub(in crate::workspace) fn process_matches(pid: u32, app: &AppId, buffer: &mut [u16]) -> bool {
    let Some(handle) = open_process(pid) else {
        return false;
    };
    let mut size = buffer.len() as u32;
    let output = PWSTR(buffer.as_mut_ptr());

    match app {
        AppId::Exe { path } => {
            let result = unsafe {
                QueryFullProcessImageNameW(handle.0, PROCESS_NAME_WIN32, output, &mut size)
            };
            result.is_ok()
                && String::from_utf16(&buffer[..size as usize])
                    .is_ok_and(|running| same_path(path, &running))
        }
        AppId::Aumid { id } => {
            let result = unsafe { GetApplicationUserModelId(handle.0, &mut size, Some(output)) };
            result == ERROR_SUCCESS
                && buffer[..size as usize]
                    .strip_suffix(&[0])
                    .is_some_and(|running| running.iter().copied().eq(id.encode_utf16()))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_explorer_counts_as_running_only_while_one_of_its_windows_is_open() {
        let exe = |path: &str| AppId::Exe { path: path.into() };
        let system = std::env::var("SystemRoot").unwrap();
        let explorer = exe(&format!("{system}\\explorer.exe"));
        assert!(is_file_explorer(&explorer));
        assert!(is_file_explorer(&exe("Explorer.EXE")));
        assert!(is_file_explorer(&exe(
            &format!("{system}/Explorer.EXE").to_lowercase()
        )));
        assert_eq!(is_running(&explorer), file_explorer_open());
        for other in ["C:\\Tools\\my-explorer.exe", "C:\\Tools\\explorer.exe"] {
            assert!(!is_file_explorer(&exe(other)), "{other}");
            assert!(!is_running(&exe(other)), "{other}");
        }
    }

    #[test]
    fn an_app_its_updater_starts_is_listed_as_the_program_that_owns_its_window() {
        let dir = tempfile::tempdir().unwrap();
        let updater = dir.path().join("Update.exe");
        std::fs::write(&updater, "").unwrap();
        let entry = || ShellEntry {
            name: "Chat".into(),
            parsing: "Chat".into(),
            target: updater.to_str().map(Into::into),
            arguments: Some("--processStart Chat.exe".into()),
        };
        assert_eq!(listed(entry()), None);
        for version in ["app-1.0.9", "app-1.0.10", "app-1.0.11"] {
            std::fs::create_dir(dir.path().join(version)).unwrap();
        }
        let current = dir.path().join("app-1.0.10").join("Chat.exe");
        std::fs::write(dir.path().join("app-1.0.9").join("Chat.exe"), "").unwrap();
        std::fs::write(&current, "").unwrap();
        assert_eq!(
            listed(entry()),
            Some(InstalledApp {
                name: "Chat".into(),
                app: AppId::Exe {
                    path: current.to_str().unwrap().into(),
                },
            })
        );
    }

    #[test]
    fn apps_folder_entries_launch_by_program_or_package() {
        let entry = |parsing: &str, target: Option<&str>| ShellEntry {
            name: "App".into(),
            parsing: parsing.into(),
            target: target.map(Into::into),
            arguments: None,
        };
        assert_eq!(
            entry_app(&entry(
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                None
            )),
            Some(AppId::Aumid {
                id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into()
            })
        );
        assert_eq!(entry_app(&entry("Chrome", None)), None);
        assert_eq!(entry_app(&entry("https://example.com", None)), None);
        assert_eq!(
            entry_app(&entry("Docs", Some("C:\\Missing\\readme.txt"))),
            None
        );
        assert!(is_program("C:\\Program Files\\App\\app.EXE"));
        assert!(!is_program("app.exe"));
        assert!(!is_program("C:\\Program Files\\App\\readme.txt"));
        assert!(is_helper_program("C:\\Program Files\\App\\unins000.exe"));
        assert!(!is_helper_program("C:\\Program Files\\App\\app.exe"));
        assert!(!is_package_aumid("{GUID}\\App\\x!y.exe"));
    }
}
