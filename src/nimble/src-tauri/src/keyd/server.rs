//! The helper's main loop. One thread polls the keyboards, their virtual
//! copies, the socket and `/dev/input`. It holds the keyboards only while Nimble
//! is connected, has spoken in the last second, belongs to the active session
//! and has keys to match. Otherwise every keyboard is let go: the kernel also
//! lets go if the helper stops, and systemd stops it if this loop hangs.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixDatagram, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::access;
use super::protocol::{
    EMERGENCY_EXIT, Event, QUIET_LIMIT_MS, Request, SOCKET, VERSION, decode, encode, take_lines,
};
use super::router::{Output, Router};
use super::uapi::{self, EV_KEY, EV_LED, EV_SYN, Keyboard, Virtual};

const LINE_LIMIT: usize = 64 * 1024;
const SEAT_EVERY: Duration = Duration::from_millis(250);

struct Client {
    stream: UnixStream,
    uid: u32,
    buffer: Vec<u8>,
    heard: Instant,
}

impl Client {
    fn send(&mut self, event: &Event) {
        let _ = self.stream.write_all(&encode(event));
    }
}

struct Device {
    keyboard: Keyboard,
    copy: Option<Virtual>,
}

struct Server {
    listener: UnixListener,
    inotify: RawFd,
    client: Option<Client>,
    devices: Vec<Device>,
    router: Router,
    grabbed: bool,
    active_uid: Option<u32>,
    seat_read: Instant,
    last_device: usize,
    clients: Vec<PathBuf>,
    reason: String,
}

pub fn main() -> i32 {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("serve") => match serve() {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("nimble-keyd: {error}");
                1
            }
        },
        Some(command @ ("on" | "off")) => match super::setup::run(command) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        },
        Some("--version") => {
            println!("{VERSION}");
            0
        }
        _ => {
            eprintln!("Usage: nimble-keyd serve | on | off");
            2
        }
    }
}

fn serve() -> std::io::Result<()> {
    let _ = std::fs::remove_file(SOCKET);
    let listener = UnixListener::bind(SOCKET)?;
    std::fs::set_permissions(SOCKET, std::fs::Permissions::from_mode(0o666))?;
    listener.set_nonblocking(true)?;
    // SAFETY: plain syscalls with constant arguments and a valid C string.
    let inotify = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if inotify >= 0 {
        let folder = c"/dev/input";
        // SAFETY: `inotify` is open and `folder` is a valid C string.
        unsafe {
            libc::inotify_add_watch(
                inotify,
                folder.as_ptr(),
                libc::IN_CREATE | libc::IN_ATTRIB | libc::IN_DELETE,
            )
        };
    }
    let mut server = Server {
        listener,
        inotify,
        client: None,
        devices: Vec::new(),
        router: Router::default(),
        grabbed: false,
        active_uid: access::seat_active_uid(),
        seat_read: Instant::now(),
        last_device: 0,
        clients: access::allowed_clients(std::env::var("NIMBLE_KEYD_CLIENTS").ok().as_deref()),
        reason: "Nimble isn't connected.".into(),
    };
    server.rescan();
    notify("READY=1");
    loop {
        notify("WATCHDOG=1");
        server.poll();
        server.settle();
    }
}

/// Tells systemd the loop is alive, so a hang ends in a restart that lets the
/// keyboards go.
fn notify(state: &str) {
    let Some(path) = std::env::var_os("NOTIFY_SOCKET") else {
        return;
    };
    let Ok(socket) = UnixDatagram::unbound() else {
        return;
    };
    let path = PathBuf::from(path);
    if let Some(name) = path.to_str().and_then(|path| path.strip_prefix('@')) {
        use std::os::linux::net::SocketAddrExt;
        if let Ok(address) = std::os::unix::net::SocketAddr::from_abstract_name(name) {
            let _ = socket.send_to_addr(state.as_bytes(), &address);
        }
    } else {
        let _ = socket.send_to(state.as_bytes(), path);
    }
}

fn peer(stream: &UnixStream) -> Option<(u32, Option<PathBuf>)> {
    let mut credentials = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: `credentials` and `length` match what SO_PEERCRED writes.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut credentials).cast(),
            &raw mut length,
        )
    };
    (result == 0).then(|| {
        let exe = std::fs::read_link(format!("/proc/{}/exe", credentials.pid)).ok();
        (credentials.uid, exe)
    })
}

/// True when a package update replaced the binary this process runs.
fn replaced() -> bool {
    std::fs::read_link("/proc/self/exe")
        .is_ok_and(|exe| exe.to_string_lossy().ends_with(" (deleted)"))
}

impl Server {
    fn poll(&mut self) {
        let mut fds = vec![pollfd(self.listener.as_raw_fd()), pollfd(self.inotify)];
        if let Some(client) = &self.client {
            fds.push(pollfd(client.stream.as_raw_fd()));
        }
        for device in &self.devices {
            fds.push(pollfd(device.keyboard.fd()));
            if let Some(copy) = &device.copy {
                fds.push(pollfd(copy.fd()));
            }
        }
        let now = Instant::now();
        let wait = self
            .router
            .deadline()
            .map_or(Duration::from_millis(100), |at| {
                at.saturating_duration_since(now)
            })
            .min(Duration::from_millis(100));
        // SAFETY: `fds` is a valid, writable array of `pollfd`.
        unsafe {
            libc::poll(
                fds.as_mut_ptr(),
                fds.len() as libc::nfds_t,
                i32::try_from(wait.as_millis()).unwrap_or(100),
            )
        };
        self.accept();
        self.drain_inotify();
        self.read_client();
        self.read_devices();
        let outputs = self.router.tick(Instant::now());
        self.deliver(outputs, self.last_device);
    }

    fn accept(&mut self) {
        while let Ok((stream, _)) = self.listener.accept() {
            let Some((uid, exe)) = peer(&stream) else {
                continue;
            };
            let mut client = Client {
                stream,
                uid,
                buffer: Vec::new(),
                heard: Instant::now(),
            };
            self.active_uid = access::seat_active_uid();
            if let Err(refusal) = access::check(uid, self.active_uid, exe.as_deref(), &self.clients)
            {
                let reason = match refusal {
                    access::Refusal::NotActiveUser => {
                        "Only the user at the screen can use the keyboard helper."
                    }
                    access::Refusal::NotNimble => "Only Nimble can use the keyboard helper.",
                };
                let _ = client.stream.set_nonblocking(false);
                client.send(&Event::Released {
                    reason: reason.into(),
                });
                continue;
            }
            let _ = client.stream.set_nonblocking(true);
            self.let_go("Nimble connected again.");
            self.router.configure(Default::default());
            self.client = Some(client);
        }
    }

    fn read_client(&mut self) {
        let Some(client) = &mut self.client else {
            return;
        };
        let mut chunk = [0_u8; 4096];
        let mut closed = false;
        loop {
            match client.stream.read(&mut chunk) {
                Ok(0) => {
                    closed = true;
                    break;
                }
                Ok(read) => client.buffer.extend_from_slice(&chunk[..read]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    closed = true;
                    break;
                }
            }
        }
        let lines = take_lines(&mut client.buffer, LINE_LIMIT);
        if !lines.is_empty() {
            client.heard = Instant::now();
        }
        for line in lines {
            let Some(request) = decode::<Request>(&line) else {
                continue;
            };
            match request {
                Request::Hello { version } if version != VERSION => {
                    if replaced() {
                        if let Some(client) = &mut self.client {
                            client.send(&Event::Restarting {
                                version: VERSION.into(),
                            });
                        }
                        self.let_go("The keyboard helper is restarting after an update.");
                        std::process::exit(0);
                    }
                    if let Some(mut client) = self.client.take() {
                        client.send(&Event::Released {
                            reason: format!("The keyboard helper is from Nimble {VERSION}. Restart your computer or turn the helper off and on again."),
                        });
                    }
                    return;
                }
                Request::Hello { .. } => {
                    if let Some(client) = &mut self.client {
                        client.send(&Event::Ready {
                            version: VERSION.into(),
                        });
                    }
                }
                Request::Configure { config } => self.router.configure(config),
                Request::MenuOpen => {
                    let outputs = self.router.menu_open();
                    self.deliver(outputs, self.last_device);
                }
                Request::Ping => {}
            }
        }
        if closed {
            self.client = None;
            self.let_go("Nimble isn't connected.");
        }
    }

    fn drain_inotify(&mut self) {
        let mut buffer = [0_u8; 4096];
        let mut changed = false;
        loop {
            // SAFETY: `buffer` is writable for its whole length.
            let read =
                unsafe { libc::read(self.inotify, buffer.as_mut_ptr().cast(), buffer.len()) };
            if read <= 0 {
                break;
            }
            changed = true;
        }
        if changed {
            self.rescan();
        }
    }

    fn rescan(&mut self) {
        for path in uapi::event_devices() {
            if self
                .devices
                .iter()
                .any(|device| device.keyboard.path == path)
            {
                continue;
            }
            if let Some(keyboard) = Keyboard::open(&path) {
                let mut device = Device {
                    keyboard,
                    copy: None,
                };
                if self.grabbed {
                    take(&mut device);
                }
                self.devices.push(device);
            }
        }
        self.devices
            .retain(|device| Path::new(&device.keyboard.path).exists());
    }

    fn read_devices(&mut self) {
        let mut gone = Vec::new();
        for index in 0..self.devices.len() {
            let events = match self.devices[index].keyboard.read() {
                Ok(events) => events,
                Err(_) => {
                    gone.push(index);
                    continue;
                }
            };
            // Lock lights the desktop sets on the copy go to the real keyboard.
            let device = &mut self.devices[index];
            let lights = device
                .copy
                .as_mut()
                .map(|copy| copy.read().unwrap_or_default())
                .unwrap_or_default();
            for event in lights {
                if event.kind == EV_LED || event.kind == EV_SYN {
                    let _ = device.keyboard.write(event);
                }
            }
            if !self.grabbed {
                continue;
            }
            for event in events {
                if event.kind == EV_KEY {
                    self.last_device = index;
                    let outputs = self.router.key(event.code, event.value, Instant::now());
                    self.deliver(outputs, index);
                } else if event.kind != EV_SYN
                    && let Some(copy) = &mut self.devices[index].copy
                {
                    // Pointer movement, scroll and scan codes pass straight on.
                    let _ = copy.send(event);
                    let _ = copy.send(uapi::Event {
                        kind: EV_SYN,
                        code: 0,
                        value: 0,
                    });
                }
            }
        }
        for index in gone.into_iter().rev() {
            self.devices.remove(index);
        }
    }

    fn deliver(&mut self, outputs: Vec<Output>, index: usize) {
        for output in outputs {
            match output {
                Output::Emit { code, value } => {
                    if let Some(copy) = self
                        .devices
                        .get_mut(index)
                        .and_then(|device| device.copy.as_mut())
                    {
                        let _ = copy.key(code, value);
                    }
                }
                Output::Leader(id) => {
                    if let Some(client) = &mut self.client {
                        client.send(&Event::Leader { id });
                    }
                }
                Output::Emergency => {
                    self.let_go(
                        "You held both Shift keys and Escape, so the keyboard helper turned off.",
                    );
                    std::process::exit(EMERGENCY_EXIT);
                }
            }
        }
    }

    /// Takes or lets go of the keyboards to match what is wanted now.
    fn settle(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.seat_read) >= SEAT_EVERY {
            self.active_uid = access::seat_active_uid();
            self.seat_read = now;
        }
        let reason = release_reason(
            self.client
                .as_ref()
                .map(|client| (client.uid, now.duration_since(client.heard))),
            self.active_uid,
            self.router.config().captures(),
        );
        match reason {
            Some(reason) => self.let_go(reason),
            None if !self.grabbed => self.take_all(),
            None => {}
        }
    }

    fn take_all(&mut self) {
        // Taking a keyboard while a key is down would leave that key stuck.
        let held: Vec<u16> = self
            .devices
            .iter()
            .flat_map(|device| device.keyboard.held())
            .collect();
        if !held.is_empty() {
            return;
        }
        for device in &mut self.devices {
            take(device);
        }
        self.router.reset(held);
        self.grabbed = true;
        self.reason.clear();
        if let Some(client) = &mut self.client {
            client.send(&Event::Captured);
        }
    }

    fn let_go(&mut self, reason: &str) {
        if self.grabbed {
            let outputs = self.router.release_all();
            for index in 0..self.devices.len() {
                self.deliver(
                    outputs
                        .iter()
                        .filter(|output| matches!(output, Output::Emit { .. }))
                        .copied()
                        .collect(),
                    index,
                );
            }
            for device in &mut self.devices {
                let _ = device.keyboard.grab(false);
                device.copy = None;
            }
            self.grabbed = false;
        }
        if self.reason != reason {
            self.reason = reason.into();
            if let Some(client) = &mut self.client {
                client.send(&Event::Released {
                    reason: reason.into(),
                });
            }
        }
    }
}

/// Why the keyboards must be let go now, or `None` when the helper may hold
/// them: Nimble is connected, spoke within the last second, belongs to the
/// active session and has keys to match.
fn release_reason(
    client: Option<(u32, Duration)>,
    active_uid: Option<u32>,
    captures: bool,
) -> Option<&'static str> {
    match client {
        None => Some("Nimble isn't connected."),
        Some((_, quiet)) if quiet > Duration::from_millis(QUIET_LIMIT_MS) => {
            Some("Nimble stopped responding.")
        }
        Some((uid, _)) if active_uid != Some(uid) => Some("Another session is active."),
        Some(_) if !captures => Some("No keys to capture."),
        Some(_) => None,
    }
}

fn take(device: &mut Device) {
    if let Ok(copy) = device.keyboard.copy()
        && device.keyboard.grab(true).is_ok()
    {
        device.copy = Some(copy);
    }
}

fn pollfd(fd: RawFd) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_is_given_back_whenever_nimble_cannot_use_it() {
        let fresh = Duration::from_millis(200);
        assert_eq!(release_reason(Some((1000, fresh)), Some(1000), true), None);
        assert_eq!(
            release_reason(None, Some(1000), true),
            Some("Nimble isn't connected.")
        );
        assert_eq!(
            release_reason(Some((1000, Duration::from_millis(1_001))), Some(1000), true),
            Some("Nimble stopped responding.")
        );
        assert_eq!(
            release_reason(Some((1000, fresh)), Some(1001), true),
            Some("Another session is active.")
        );
        assert_eq!(
            release_reason(Some((1000, fresh)), None, true),
            Some("Another session is active.")
        );
        assert_eq!(
            release_reason(Some((1000, fresh)), Some(1000), false),
            Some("No keys to capture.")
        );
    }
}
