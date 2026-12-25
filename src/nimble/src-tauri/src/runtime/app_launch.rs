use std::env;
use std::iter::repeat_n;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::{
    Win32::{
        Foundation::WAIT_OBJECT_0,
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            },
            Threading::{GetExitCodeProcess, GetProcessId, WaitForSingleObject},
        },
        UI::{
            Shell::{
                SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR},
};

use super::executor::{exit_problem, reports_failure_by_exit};
use crate::win32_handle::OwnedHandle;

const SYSTEM_OPENERS: [&str; 3] = ["explorer.exe", "notepad.exe", "rundll32.exe"];

pub(super) fn locate(program: &str) -> Option<String> {
    if Path::new(program).is_absolute() {
        return is_program(program).then(|| program.to_owned());
    }
    if SYSTEM_OPENERS
        .iter()
        .any(|opener| program.eq_ignore_ascii_case(opener))
    {
        return None;
    }
    let system = env::var_os("SystemRoot").map(PathBuf::from);
    let system = system
        .into_iter()
        .flat_map(|root| [root.join("System32"), root]);
    let path = env::var_os("PATH").unwrap_or_default();
    find_in(program, system.chain(env::split_paths(&path)))
}

fn is_program(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("exe") || extension.eq_ignore_ascii_case("com")
    })
}

fn find_in(program: &str, folders: impl IntoIterator<Item = PathBuf>) -> Option<String> {
    if program.contains(['\\', '/', ':']) {
        return None;
    }
    let file = if Path::new(program).extension().is_some() {
        program.to_owned()
    } else {
        format!("{program}.exe")
    };
    if !is_program(&file) {
        return None;
    }
    folders
        .into_iter()
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(&file))
        .find(|path| path.is_file())
        .and_then(|path| path.into_os_string().into_string().ok())
}

pub(super) fn open(program: &str, args: &[String], grace: Duration) -> Result<u32, String> {
    let parameters = command_line(args);
    if program.contains('\0') || parameters.contains('\0') {
        return Err(format!("{program}: the path or an argument is not valid"));
    }
    let file = HSTRING::from(program);
    let parameters = HSTRING::from(parameters);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let apartment =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let opened = unsafe { ShellExecuteExW(&raw mut info) };
    if apartment {
        unsafe { CoUninitialize() };
    }
    opened.map_err(|e| format!("{program}: {}", e.message()))?;
    if info.hProcess.is_invalid() {
        return Ok(0);
    }
    let process = OwnedHandle(info.hProcess);
    let id = unsafe { GetProcessId(process.0) };
    let wait = u32::try_from(grace.as_millis()).unwrap_or(u32::MAX - 1);
    if unsafe { WaitForSingleObject(process.0, wait) } != WAIT_OBJECT_0 {
        return Ok(id);
    }
    let mut code = 0;
    match unsafe { GetExitCodeProcess(process.0, &raw mut code) } {
        Ok(()) if code != 0 && reports_failure_by_exit(program) => {
            Err(exit_problem(program, code.cast_signed()))
        }
        _ => Ok(id),
    }
}

fn command_line(args: &[String]) -> String {
    args.iter()
        .map(|arg| quoted(arg))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quoted(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_owned();
    }
    let mut text = String::from('"');
    let mut slashes = 0;
    for character in arg.chars() {
        match character {
            '\\' => slashes += 1,
            '"' => {
                text.extend(repeat_n('\\', slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        text.push(character);
    }
    text.extend(repeat_n('\\', slashes));
    text.push('"');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_is_found_in_full_folders_only() {
        let program = env::current_exe().unwrap();
        let folder = program.parent().unwrap().to_path_buf();
        let name = program.file_name().unwrap().to_str().unwrap();
        let stem = program.file_stem().unwrap().to_str().unwrap();
        let found = program.to_str().map(str::to_owned);
        let folders = || [PathBuf::from("."), PathBuf::new(), folder.clone()];
        assert_eq!(find_in(name, folders()), found);
        assert_eq!(find_in(stem, folders()), found);
        assert_eq!(find_in("no-such-program.exe", folders()), None);
        assert_eq!(find_in(&format!(".\\{name}"), folders()), None);
        for opener in SYSTEM_OPENERS {
            assert_eq!(locate(opener), None);
        }
    }

    #[test]
    fn programs_that_may_ask_for_administrator_rights_open_through_windows() {
        let system = env::var("SystemRoot").unwrap();
        let editor = format!("{system}\\regedit.exe");
        let console = format!("{system}\\System32\\mmc.exe");
        for (program, found) in [
            (editor.as_str(), &editor),
            ("regedit", &editor),
            ("REGEDIT.exe", &editor),
            ("mmc.exe", &console),
        ] {
            let route = locate(program);
            assert!(
                route.is_some_and(|path| path.eq_ignore_ascii_case(found)),
                "{program}"
            );
        }
    }

    #[test]
    fn only_programs_open_through_the_shell() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["code.cmd", "code.bat", "notes.js", "notes.lnk", "tool"] {
            let path = dir.path().join(name);
            std::fs::write(&path, "").unwrap();
            assert_eq!(locate(path.to_str().unwrap()), None, "{name}");
            assert_eq!(find_in(name, [dir.path().to_path_buf()]), None, "{name}");
        }
        for path in ["C:\\Apps\\Run.EXE", "C:\\Apps\\run.com"] {
            assert_eq!(locate(path).as_deref(), Some(path));
        }
    }

    #[test]
    fn arguments_reach_the_app_as_they_were_written() {
        let args = [
            "--profile",
            "My Work",
            "C:\\dev\\app",
            "C:\\my dev\\",
            "say \"hi\"",
            "",
        ]
        .map(str::to_owned);
        assert_eq!(
            command_line(&args),
            r#"--profile "My Work" C:\dev\app "C:\my dev\\" "say \"hi\"" """#
        );
    }
}
