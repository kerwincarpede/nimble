use std::io::Result;
use std::process::{Child, Command};

#[cfg(unix)]
pub(super) struct ProcessTree;

#[cfg(unix)]
impl ProcessTree {
    pub(super) fn spawn(command: &mut Command) -> Result<(Child, Self)> {
        use std::os::unix::process::CommandExt;

        command.process_group(0).spawn().map(|child| (child, Self))
    }

    pub(super) fn kill(&self, child: &Child) {
        unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
    }
}

#[cfg(windows)]
pub(super) struct ProcessTree(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl ProcessTree {
    pub(super) fn spawn(command: &mut Command) -> Result<(Child, Self)> {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::JobObjects::CreateJobObjectW;
        use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
        use windows::core::PCWSTR;

        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }?;
        let tree = Self(unsafe { OwnedHandle::from_raw_handle(job.0) });
        let mut child = command
            .creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0)
            .spawn()?;
        if let Err(error) = tree.adopt(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok((child, tree))
    }

    fn adopt(&self, child: &Child) -> Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::AssignProcessToJobObject;

        unsafe {
            AssignProcessToJobObject(
                HANDLE(self.0.as_raw_handle()),
                HANDLE(child.as_raw_handle()),
            )
        }?;
        resume(child.id())
    }

    pub(super) fn kill(&self, _: &Child) {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::TerminateJobObject;

        let _ = unsafe { TerminateJobObject(HANDLE(self.0.as_raw_handle()), 1) };
    }
}

#[cfg(windows)]
fn resume(process: u32) -> Result<()> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }?;
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot.0) };
    let threads = HANDLE(snapshot.as_raw_handle());
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..THREADENTRY32::default()
    };
    let mut found = unsafe { Thread32First(threads, &mut entry) };
    while found.is_ok() {
        if entry.th32OwnerProcessID == process {
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID) }?;
            let thread = unsafe { OwnedHandle::from_raw_handle(thread.0) };
            if unsafe { ResumeThread(HANDLE(thread.as_raw_handle())) } == u32::MAX {
                return Err(std::io::Error::last_os_error());
            }
            return Ok(());
        }
        found = unsafe { Thread32Next(threads, &mut entry) };
    }
    Err(std::io::Error::other("The process has no thread to start."))
}
