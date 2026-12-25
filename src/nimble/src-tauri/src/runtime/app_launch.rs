use std::iter::repeat_n;
use std::mem::size_of;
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
