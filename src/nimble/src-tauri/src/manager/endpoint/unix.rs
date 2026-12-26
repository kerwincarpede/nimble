use std::{
    env, fs, io,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
};

pub(super) use std::os::unix::net::UnixStream as Stream;

fn directory() -> io::Result<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("HOME must be an absolute directory"))?;
    Ok(home.join(".nimble-ipc"))
}

fn private(dir: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(dir)?;
    if !metadata.is_dir()
        || metadata.mode() & 0o077 != 0
        || metadata.uid() != unsafe { libc::geteuid() }
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Nimble's IPC directory must be private and owned by this login",
        ));
    }
    Ok(())
}

fn tighten(dir: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(dir)?;
    if metadata.is_dir()
        && metadata.uid() == unsafe { libc::geteuid() }
        && metadata.mode() & 0o777 != 0o700
    {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn listen(dir: &Path) -> io::Result<(UnixListener, fs::File)> {
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    tighten(dir)?;
    private(dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("host.lock"))?;
    lock.try_lock().map_err(|error| match error {
        fs::TryLockError::WouldBlock => super::in_use(),
        fs::TryLockError::Error(error) => error,
    })?;
    let socket = dir.join("v1.sock");
    match fs::symlink_metadata(&socket) {
        Ok(meta) if meta.file_type().is_socket() => fs::remove_file(&socket)?,
        Ok(_) => return Err(io::Error::other("Unrelated file at Nimble socket path")),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    Ok((UnixListener::bind(socket)?, lock))
}

pub(super) struct Listener {
    listener: UnixListener,
    _lock: fs::File,
}

impl Listener {
    pub(super) fn open() -> io::Result<Self> {
        let (listener, lock) = listen(&directory()?)?;
        Ok(Self {
            listener,
            _lock: lock,
        })
    }

    pub(super) fn accept(&mut self) -> io::Result<Stream> {
        self.listener.accept().map(|(stream, _)| stream)
    }
}

fn connect_in(dir: &Path) -> io::Result<Stream> {
    private(dir)?;
    Stream::connect(dir.join("v1.sock"))
}

pub(super) fn connect() -> io::Result<Stream> {
    connect_in(&directory()?)
}

#[cfg(test)]
pub(super) fn pair() -> (Stream, Stream) {
    Stream::pair().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connecting_to_an_unavailable_host_reports_how_to_restart_it() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("ipc");
        let expected = "Nimble isn’t running. Open the Nimble app first.";
        assert_eq!(
            super::super::stopped(connect_in(&dir).unwrap_err()),
            expected
        );
        let (listener, lock) = listen(&dir).unwrap();
        drop((listener, lock));
        for _ in 0..500 {
            if connect_in(&dir).is_err() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            super::super::stopped(connect_in(&dir).unwrap_err()),
            expected
        );
    }

    // Another test starting a process can hold a copy of a closed listener
    // until that process has begun its own program.
    fn listen_once_free(dir: &Path) -> io::Result<(UnixListener, fs::File)> {
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            match listen(dir) {
                Err(error)
                    if error.kind() == io::ErrorKind::AddrInUse
                        && std::time::Instant::now() < limit =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                result => return result,
            }
        }
    }

    #[test]
    fn stale_socket_is_replaced_after_its_owner_exits() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("private");
        let live = listen(&dir).unwrap();
        assert_eq!(listen(&dir).unwrap_err().kind(), io::ErrorKind::AddrInUse);
        assert!(Stream::connect(dir.join("v1.sock")).is_ok());
        drop(live);
        assert!(listen_once_free(&dir).is_ok());
    }

    #[test]
    fn a_folder_others_can_read_is_made_private_again() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("ipc");
        drop(listen(&dir).unwrap());
        for mode in [0o755, 0o777, 0o500] {
            fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
            let live = listen_once_free(&dir).unwrap();
            assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
            assert!(connect_in(&dir).is_ok());
            drop(live);
        }
    }
}
