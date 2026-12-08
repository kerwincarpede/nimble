use windows::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE},
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            FILE_TYPE_UNKNOWN, GetFileType, OPEN_EXISTING,
        },
        System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
            STD_OUTPUT_HANDLE, SetStdHandle,
        },
    },
    core::w,
};

fn usable(stream: STD_HANDLE) -> Option<HANDLE> {
    unsafe { GetStdHandle(stream) }.ok().filter(|handle| {
        !handle.is_invalid() && unsafe { GetFileType(*handle) } != FILE_TYPE_UNKNOWN
    })
}

pub(super) fn attach() {
    let streams = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|stream| (stream, usable(stream)));
    if streams.iter().all(|(_, handle)| handle.is_some()) {
        return;
    }
    let attached = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok();
    for (stream, redirected) in streams {
        let handle = redirected.or_else(|| {
            if !attached {
                return None;
            }
            unsafe {
                CreateFileW(
                    w!("CONOUT$"),
                    GENERIC_READ.0 | GENERIC_WRITE.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )
            }
            .ok()
        });
        if let Some(handle) = handle {
            let _ = unsafe { SetStdHandle(stream, handle) };
        }
    }
}
