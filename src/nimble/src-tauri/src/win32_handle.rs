//! One owner for the process and snapshot handles Nimble opens on Windows.
//! Each handle closes when its owner goes out of scope, so no read can
//! leak one on an early return.

use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::{HHOOK, UnhookWindowsHookEx},
};

pub(crate) struct OwnedHandle(pub(crate) HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Opens a process for limited queries (its path, times, token and exit
/// code), the only access Nimble asks for, or nothing when Windows refuses.
pub(crate) fn open_process(pid: u32) -> Option<OwnedHandle> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(OwnedHandle)
}

pub(crate) fn renew_hook(hook: &mut HHOOK, install: impl FnOnce() -> windows::core::Result<HHOOK>) {
    if let Ok(renewed) = install() {
        let _ = unsafe { UnhookWindowsHookEx(std::mem::replace(hook, renewed)) };
    }
}
