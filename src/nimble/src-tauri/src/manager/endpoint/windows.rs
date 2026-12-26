use std::{
    ffi::c_void,
    io::{self, Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{
            ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
            GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0, WIN32_ERROR,
        },
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
                GetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT,
            },
            GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
            SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
            FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
            ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
        },
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
                PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
                WaitNamedPipeW,
            },
            Threading::{
                CreateEventW, GetCurrentProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
            },
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

const BUFFER: u32 = 64 * 1024;
const BUSY_WAIT_MS: u32 = 2_000;
const BUSY_ATTEMPTS: usize = 5;

fn is(error: &windows::core::Error, code: WIN32_ERROR) -> bool {
    error.code() == code.to_hresult()
}

fn io_error(error: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(error.code().0 & 0xFFFF)
}

struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0))) };
    }
}

fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = PWSTR::null();
    unsafe { ConvertSidToStringSidW(sid, &mut text) }.map_err(io_error)?;
    let _text = Local(text.0.cast());
    unsafe { text.to_string() }.map_err(io::Error::other)
}

fn user_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.map_err(io_error)?;
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut buffer = [0_u64; 32];
    let mut length = 0;
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            std::mem::size_of_val(&buffer) as u32,
            &mut length,
        )
    }
    .map_err(io_error)?;
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    sid_text(user.User.Sid)
}

fn pipe_name(sid: &str) -> HSTRING {
    let build = if cfg!(feature = "simulated-keys") {
        "-test"
    } else {
        ""
    };
    HSTRING::from(format!(r"\\.\pipe\nimble-v1{build}-{sid}"))
}

pub(super) struct Stream {
    pipe: OwnedHandle,
    event: OwnedHandle,
    read_timeout: Option<Duration>,
    write_timeout: Option<Duration>,
}

impl Stream {
    fn new(pipe: HANDLE) -> io::Result<Self> {
        let pipe = unsafe { OwnedHandle::from_raw_handle(pipe.0) };
        let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(io_error)?;
        Ok(Self {
            pipe,
            event: unsafe { OwnedHandle::from_raw_handle(event.0) },
            read_timeout: None,
            write_timeout: None,
        })
    }

    pub(super) fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        self.read_timeout = timeout;
        Ok(())
    }

    pub(super) fn set_write_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        self.write_timeout = timeout;
        Ok(())
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.pipe.as_raw_handle())
    }

    fn transfer(
        &self,
        timeout: Option<Duration>,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> windows::core::Result<Option<usize>> {
        let event = HANDLE(self.event.as_raw_handle());
        let mut overlapped = OVERLAPPED {
            hEvent: event,
            ..Default::default()
        };
        let overlapped = &raw mut overlapped;
        if let Err(error) = start(self.handle(), overlapped)
            && !is(&error, ERROR_IO_PENDING)
        {
            return Err(error);
        }
        let wait = timeout.map_or(INFINITE, |timeout| {
            u32::try_from(timeout.as_millis()).unwrap_or(INFINITE)
        });
        let finished = unsafe { WaitForSingleObject(event, wait) } == WAIT_OBJECT_0;
        let mut moved = 0;
        if !finished {
            let _ = unsafe { CancelIoEx(self.handle(), Some(overlapped)) };
        }
        match unsafe { GetOverlappedResult(self.handle(), overlapped, &mut moved, !finished) } {
            Ok(()) => Ok(Some(moved as usize)),
            Err(_) if !finished => Ok(None),
            Err(error) => Err(error),
        }
    }
}

fn timed_out() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "Nimble did not answer in time")
}

impl Read for &Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        match self.transfer(self.read_timeout, |pipe, overlapped| unsafe {
            ReadFile(pipe, Some(buffer), None, Some(overlapped))
        }) {
            Ok(moved) => moved.ok_or_else(timed_out),
            Err(error) if is(&error, ERROR_BROKEN_PIPE) => Ok(0),
            Err(error) => Err(io_error(error)),
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buffer)
    }
}

impl Write for Stream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.transfer(self.write_timeout, |pipe, overlapped| unsafe {
            WriteFile(pipe, Some(buffer), None, Some(overlapped))
        })
        .map_err(io_error)?
        .ok_or_else(timed_out)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn instance(name: &HSTRING, sid: &str, first: bool) -> io::Result<Stream> {
    let rules = HSTRING::from(format!("O:{sid}D:P(A;;GA;;;{sid})"));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &rules,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
    }
    .map_err(io_error)?;
    let _descriptor = Local(descriptor.0);
    let security = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    let mut mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if first {
        mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let pipe = unsafe {
        CreateNamedPipeW(
            name,
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            Some(&security),
        )
    };
    if pipe.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    Stream::new(pipe)
}

pub(super) struct Listener {
    name: HSTRING,
    sid: String,
    next: Stream,
    _claim: Stream,
}

impl Listener {
    pub(super) fn open() -> io::Result<Self> {
        let sid = user_sid()?;
        Self::open_at(pipe_name(&sid), sid)
    }

    fn open_at(name: HSTRING, sid: String) -> io::Result<Self> {
        let claim =
            instance(&HSTRING::from(format!("{name}-host")), &sid, true).map_err(|error| {
                if error.kind() == io::ErrorKind::PermissionDenied {
                    super::in_use()
                } else {
                    error
                }
            })?;
        let next = instance(&name, &sid, false)?;
        require_owner(&next, &sid)?;
        Ok(Self {
            name,
            sid,
            next,
            _claim: claim,
        })
    }

    pub(super) fn accept(&mut self) -> io::Result<Stream> {
        let connected = self.next.transfer(None, |pipe, overlapped| unsafe {
            ConnectNamedPipe(pipe, Some(overlapped))
        });
        if let Err(error) = connected
            && !is(&error, ERROR_PIPE_CONNECTED)
        {
            let _ = unsafe { DisconnectNamedPipe(self.next.handle()) };
            return Err(io_error(error));
        }
        let next = instance(&self.name, &self.sid, false)?;
        Ok(std::mem::replace(&mut self.next, next))
    }
}

fn owner(pipe: HANDLE) -> io::Result<String> {
    let mut sid = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        GetSecurityInfo(
            pipe,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut sid),
            None,
            None,
            None,
            Some(&mut descriptor),
        )
    }
    .ok()
    .map_err(io_error)?;
    let _descriptor = Local(descriptor.0);
    sid_text(sid)
}

fn require_owner(stream: &Stream, sid: &str) -> io::Result<()> {
    if owner(stream.handle())? == sid {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Nimble's pipe must be owned by this login",
    ))
}

fn connect_at(name: &HSTRING, sid: &str) -> io::Result<Stream> {
    let flags: FILE_FLAGS_AND_ATTRIBUTES =
        FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    for _ in 0..BUSY_ATTEMPTS {
        let opened = unsafe {
            CreateFileW(
                name,
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                flags,
                None,
            )
        };
        match opened {
            Ok(pipe) => {
                let stream = Stream::new(pipe)?;
                require_owner(&stream, sid)?;
                return Ok(stream);
            }
            Err(error) if is(&error, ERROR_PIPE_BUSY) => {
                let _ = unsafe { WaitNamedPipeW(name, BUSY_WAIT_MS) };
            }
            Err(error) => return Err(io_error(error)),
        }
    }
    Err(timed_out())
}

pub(super) fn connect() -> io::Result<Stream> {
    let sid = user_sid()?;
    connect_at(&pipe_name(&sid), &sid)
}

#[cfg(test)]
fn test_name() -> HSTRING {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    HSTRING::from(format!(
        r"\\.\pipe\nimble-unit-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

#[cfg(test)]
pub(super) fn pair() -> (Stream, Stream) {
    let sid = user_sid().unwrap();
    let mut listener = Listener::open_at(test_name(), sid.clone()).unwrap();
    let client = connect_at(&listener.name, &sid).unwrap();
    (client, listener.accept().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_host_owns_the_pipe_and_a_stopped_host_is_reported() {
        let (name, sid) = (test_name(), user_sid().unwrap());
        let expected = "Nimble isn’t running. Open the Nimble app first.";
        let stopped = |result: io::Result<Stream>| super::super::stopped(result.err().unwrap());
        assert_eq!(stopped(connect_at(&name, &sid)), expected);
        let listener = Listener::open_at(name.clone(), sid.clone()).unwrap();
        assert!(Listener::open_at(name.clone(), sid.clone()).is_err());
        drop(listener);
        assert_eq!(stopped(connect_at(&name, &sid)), expected);
        assert!(Listener::open_at(name, sid).is_ok());
    }

    #[test]
    fn a_new_host_starts_while_a_client_of_the_old_one_is_still_open() {
        let (name, sid) = (test_name(), user_sid().unwrap());
        let mut old = Listener::open_at(name.clone(), sid.clone()).unwrap();
        let mut stalled = connect_at(&name, &sid).unwrap();
        let accepted = old.accept().unwrap();
        drop((old, accepted));

        let mut host = Listener::open_at(name.clone(), sid.clone()).unwrap();
        assert!(Listener::open_at(name.clone(), sid.clone()).is_err());
        let mut client = connect_at(&name, &sid).unwrap();
        let mut server = host.accept().unwrap();
        server.write_all(b"reply\n").unwrap();
        drop(server);
        let mut text = String::new();
        client.read_to_string(&mut text).unwrap();
        assert_eq!(text, "reply\n");
        assert_eq!(stalled.read(&mut [0; 8]).unwrap(), 0);
    }

    #[test]
    fn a_pipe_owned_by_another_login_is_refused() {
        let (name, sid) = (test_name(), user_sid().unwrap());
        let _listener = Listener::open_at(name.clone(), sid).unwrap();
        let refused = connect_at(&name, "S-1-5-18").err().unwrap();
        assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn replies_survive_the_host_closing_and_a_silent_host_times_out() {
        let (mut client, mut server) = pair();
        server.write_all(b"reply\n").unwrap();
        drop(server);
        let mut text = String::new();
        client.read_to_string(&mut text).unwrap();
        assert_eq!(text, "reply\n");

        let (mut client, _server) = pair();
        client
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let error = client.read(&mut [0; 8]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }
}
