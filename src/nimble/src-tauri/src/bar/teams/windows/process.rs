use ::windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE},
        Storage::Packaging::Appx::GetPackageFamilyName,
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            RemoteDesktop::ProcessIdToSessionId,
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    },
    core::PWSTR,
};

use super::FAMILY;

const EXECUTABLE: &str = "ms-teams.exe";
const FAMILY_LENGTH: usize = 256;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(super) fn is_running() -> Option<bool> {
    let session = session_of(std::process::id())?;
    let snapshot = Handle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    unsafe { Process32FirstW(snapshot.0, &mut entry) }.ok()?;
    loop {
        let pid = entry.th32ProcessID;
        if is_teams_executable(&entry.szExeFile)
            && session_of(pid) == Some(session)
            && family_of(pid).as_deref() == Some(FAMILY)
        {
            return Some(true);
        }
        if unsafe { Process32NextW(snapshot.0, &mut entry) }.is_err() {
            return Some(false);
        }
    }
}

fn is_teams_executable(name: &[u16]) -> bool {
    let length = name
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(name.len());
    String::from_utf16_lossy(&name[..length]).eq_ignore_ascii_case(EXECUTABLE)
}

fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0;
    unsafe { ProcessIdToSessionId(pid, &mut session) }.ok()?;
    Some(session)
}

fn family_of(pid: u32) -> Option<String> {
    let process =
        Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut buffer = [0_u16; FAMILY_LENGTH];
    let mut length = buffer.len() as u32;
    let result =
        unsafe { GetPackageFamilyName(process.0, &mut length, Some(PWSTR(buffer.as_mut_ptr()))) };
    if result != ERROR_SUCCESS {
        return None;
    }
    String::from_utf16(buffer.get(..length as usize)?.strip_suffix(&[0])?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_app_itself_counts_as_teams() {
        let name = |text: &str| text.encode_utf16().chain([0, 65]).collect::<Vec<_>>();
        assert!(is_teams_executable(&name("ms-teams.exe")));
        assert!(is_teams_executable(&name("MS-Teams.exe")));
        assert!(!is_teams_executable(&name("ms-teamsupdate.exe")));
    }
}
