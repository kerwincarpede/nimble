use std::{
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    time::Duration,
};

pub(crate) const TIMEOUT: Duration = Duration::from_secs(3);

pub(crate) fn open(path: &Path) -> std::io::Result<UnixStream> {
    let stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    Ok(stream)
}

pub(crate) fn exchange(path: &Path, request: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut stream = open(path)?;
    stream.write_all(request)?;
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply)?;
    Ok(reply)
}

pub(crate) fn server(path: &Path) -> Option<i32> {
    let stream = UnixStream::connect(path).ok()?;
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = size_of::<libc::ucred>() as libc::socklen_t;
    let found = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut peer).cast(),
            &raw mut size,
        )
    };
    (found == 0 && peer.pid > 0).then_some(peer.pid)
}

fn display_socket() -> Option<PathBuf> {
    let display = PathBuf::from(std::env::var_os("WAYLAND_DISPLAY")?);
    if display.is_absolute() {
        return Some(display);
    }
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(display))
}

fn parent(pid: i32) -> Option<i32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat[stat.rfind(')')? + 1..]
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

pub(crate) fn same_session(
    commands: Option<i32>,
    display: Option<i32>,
    parent: impl Fn(i32) -> Option<i32>,
) -> bool {
    let (Some(commands), Some(display)) = (commands, display) else {
        return true;
    };
    let mut pid = commands;
    for _ in 0..8 {
        if pid == display {
            return true;
        }
        match parent(pid) {
            Some(next) if next > 1 => pid = next,
            _ => return false,
        }
    }
    false
}

pub(crate) fn serves_this_session(path: &Path) -> bool {
    same_session(
        server(path),
        display_socket().and_then(|path| server(&path)),
        parent,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_socket_left_over_from_another_session_is_refused() {
        let parents = |pid| match pid {
            30 => Some(20),
            20 => Some(10),
            _ => Some(1),
        };
        assert!(same_session(Some(30), Some(30), parents));
        assert!(same_session(Some(30), Some(10), parents));
        assert!(!same_session(Some(40), Some(30), parents));
        assert!(same_session(None, Some(30), parents));
        assert!(same_session(Some(30), None, parents));
    }
}
