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
use super::press::Presses;
use super::protocol::{
    Config, EMERGENCY_EXIT, Event, Hyper, Keys, QUIET_LIMIT_MS, QuickPress, Request, SOCKET,
    VERSION, decode, encode, take_lines,
};
use super::router::{KEY_CAPSLOCK, Output, Router};
use super::uapi::{self, EV_KEY, EV_LED, EV_SYN, Keyboard, Pointer, Virtual};

const LINE_LIMIT: usize = 64 * 1024;
const SEAT_EVERY: Duration = Duration::from_millis(250);
const WATCHDOG_EVERY: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Watchdog {
    pinged: Option<Instant>,
}

impl Watchdog {
    fn due(&mut self, now: Instant) -> bool {
        if self
            .pinged
            .is_some_and(|at| now.saturating_duration_since(at) < WATCHDOG_EVERY)
        {
            return false;
        }
        self.pinged = Some(now);
        true
    }
}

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
    pointers: Vec<Pointer>,
    router: Router,
    presses: Presses,
    grabbed: bool,
    caps_lock_was_on: bool,
    active_uid: Option<u32>,
    seat_read: Instant,
    last_device: usize,
    clients: Vec<PathBuf>,
    reason: String,
    /// The active user of the seat, from logind in the service.
    seat: fn() -> Option<u32>,
    /// Which keyboards, by name, the helper may take.
    wanted: fn(&str) -> bool,
    /// Set when the helper must stop, with its exit code.
    exit: Option<i32>,
}

pub fn main() -> i32 {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("serve") => match serve() {
            Ok(code) => code,
            Err(error) => {
                eprintln!("<3>nimble-keyd: {error}");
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

fn serve() -> std::io::Result<i32> {
    let _ = std::fs::remove_file(SOCKET);
    let listener = UnixListener::bind(SOCKET)?;
    std::fs::set_permissions(SOCKET, std::fs::Permissions::from_mode(0o666))?;
    let clients = access::allowed_clients(std::env::var("NIMBLE_KEYD_CLIENTS").ok().as_deref());
    let mut server = Server::new(listener, clients, access::seat_active_uid, |_| true)?;
    notify("READY=1");
    let mut watchdog = Watchdog::default();
    loop {
        if watchdog.due(Instant::now()) {
            notify("WATCHDOG=1");
        }
        if let Some(code) = server.step() {
            return Ok(code);
        }
    }
}

impl Server {
    fn new(
        listener: UnixListener,
        clients: Vec<PathBuf>,
        seat: fn() -> Option<u32>,
        wanted: fn(&str) -> bool,
    ) -> std::io::Result<Self> {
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
            pointers: Vec::new(),
            router: Router::default(),
            presses: Presses::default(),
            grabbed: false,
            caps_lock_was_on: true,
            active_uid: seat(),
            seat_read: Instant::now(),
            last_device: 0,
            clients,
            reason: "Nimble isn't connected.".into(),
            seat,
            wanted,
            exit: None,
        };
        server.rescan();
        Ok(server)
    }

    /// One turn of the loop. Returns the exit code once the helper must stop.
    fn step(&mut self) -> Option<i32> {
        self.poll();
        if self.exit.is_none() {
            self.settle();
        }
        self.exit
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

/// What to tell a Nimble from another release. An older Nimble is the stale
/// side after a package update, so it needs a restart; an older helper needs
/// the matching package.
fn mismatch(client: &str, helper: &str) -> String {
    let parts = |version: &str| -> Vec<u64> {
        version
            .split(['.', '-', '+'])
            .map_while(|part| part.parse().ok())
            .collect()
    };
    if parts(client) < parts(helper) {
        format!("The keyboard helper is from Nimble {helper}. Quit and reopen Nimble to use it.")
    } else {
        format!(
            "The keyboard helper is from Nimble {helper}. Install the Nimble {client} package to update it."
        )
    }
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
        if self.router.waiting() {
            fds.extend(self.pointers.iter().map(|pointer| pollfd(pointer.fd())));
        }
        let now = Instant::now();
        let wait = self
            .router
            .deadline()
            .into_iter()
            .chain(self.presses.deadline())
            .min()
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
        self.read_pointers();
        self.read_devices();
        let outputs = self.router.tick(Instant::now());
        self.deliver(outputs, self.last_device);
        if let Some(id) = self.presses.tick(Instant::now()) {
            self.pressed(id, true);
        }
    }

    fn press(&mut self, id: u64, keys: Keys) {
        let active = self
            .client
            .as_ref()
            .is_some_and(|client| self.active_uid == Some(client.uid));
        let held = || {
            self.devices
                .iter()
                .any(|device| Router::any_modifier(&device.keyboard.held()))
        };
        if !active || self.router.holds_modifier() || held() {
            self.pressed(id, false);
        } else if let Err(error) = self.presses.add(id, keys, Instant::now()) {
            warn(&format!("Could not press keys. {error}"));
            self.pressed(id, false);
        }
    }

    fn pressed(&mut self, id: u64, done: bool) {
        if let Some(client) = &mut self.client {
            client.send(&Event::Pressed { id, done });
        }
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
            self.active_uid = (self.seat)();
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
            self.presses.stop();
            self.let_go("Nimble connected again.");
            self.configure(Default::default());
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
                        self.exit = Some(0);
                        return;
                    }
                    if let Some(mut client) = self.client.take() {
                        client.send(&Event::Released {
                            reason: mismatch(&version, VERSION),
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
                Request::Configure { config } => self.configure(config),
                Request::MenuOpen => {
                    let outputs = self.router.menu_open();
                    self.deliver(outputs, self.last_device);
                }
                Request::Press { id, keys } => self.press(id, keys),
                Request::Ping => {}
            }
        }
        if closed {
            self.client = None;
            self.presses.stop();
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
                .map(|device| &device.keyboard.path)
                .chain(self.pointers.iter().map(|pointer| &pointer.path))
                .any(|known| *known == path)
            {
                continue;
            }
            if let Some(keyboard) = Keyboard::open(&path)
                && (self.wanted)(keyboard.name())
            {
                let mut device = Device {
                    keyboard,
                    copy: None,
                };
                if self.grabbed {
                    take(&mut device);
                }
                self.devices.push(device);
            } else if let Some(pointer) = Pointer::open(&path)
                && (self.wanted)(pointer.name())
            {
                self.pointers.push(pointer);
            }
        }
        self.pointers
            .retain(|pointer| Path::new(&pointer.path).exists());
        let before = self.devices.len();
        self.devices
            .retain(|device| Path::new(&device.keyboard.path).exists());
        if self.devices.len() < before {
            self.lift_held_keys();
        }
    }

    fn lift_held_keys(&mut self) {
        self.last_device = 0;
        if self.grabbed {
            let outputs = self.router.release_all();
            self.deliver_everywhere(&outputs);
            let held: Vec<u16> = self
                .devices
                .iter()
                .flat_map(|device| device.keyboard.held())
                .collect();
            self.router.reset(held);
        }
    }

    fn read_pointers(&mut self) {
        if !self.router.waiting() {
            return;
        }
        let now = Instant::now();
        let mut used = false;
        for pointer in &mut self.pointers {
            used |= pointer.used(now);
        }
        if used {
            let outputs = self.router.pointer_used();
            self.deliver(outputs, self.last_device);
        }
    }

    fn read_devices(&mut self) {
        let was_waiting = self.router.waiting();
        self.read_keyboards();
        if !was_waiting && self.router.waiting() {
            self.pointers.iter_mut().for_each(Pointer::forget);
        }
    }

    fn read_keyboards(&mut self) {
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
                    continue;
                }
                if uapi::scrolls(event) {
                    let outputs = self.router.pointer_used();
                    self.deliver(outputs, self.last_device);
                }
                if event.kind != EV_SYN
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
        let unplugged = !gone.is_empty();
        for index in gone.into_iter().rev() {
            self.devices.remove(index);
        }
        if unplugged {
            self.lift_held_keys();
        }
    }

    fn deliver(&mut self, outputs: Vec<Output>, index: usize) {
        for output in outputs {
            match output {
                Output::Emit { code, value } => {
                    let reached = reached(value, index, self.devices.len());
                    for device in &mut self.devices[reached] {
                        if let Some(copy) = &mut device.copy {
                            let _ = copy.key(code, value);
                        }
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
                    self.exit = Some(EMERGENCY_EXIT);
                    return;
                }
            }
        }
    }

    fn configure(&mut self, config: Config) {
        let outputs = self.router.configure(config);
        self.deliver_everywhere(&outputs);
    }

    fn deliver_everywhere(&mut self, outputs: &[Output]) {
        for index in 0..self.devices.len() {
            self.deliver(outputs.to_vec(), index);
        }
    }

    /// Takes or lets go of the keyboards to match what is wanted now.
    fn settle(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.seat_read) >= SEAT_EVERY {
            self.active_uid = (self.seat)();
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
        self.turn_caps_lock_off();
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

    fn turn_caps_lock_off(&mut self) {
        let hyper = self.router.config().hyper.as_ref();
        if !hyper.is_some_and(|hyper| takes_caps_lock(hyper, self.caps_lock_was_on)) {
            return;
        }
        let lit = |device: &&mut Device| device.keyboard.caps_lock_is_on();
        if let Some(device) = self.devices.iter_mut().find(lit)
            && let Err(error) = device.keyboard.tap_caps_lock()
        {
            warn(&format!("Could not turn Caps Lock off. {error}"));
        }
    }

    fn let_go(&mut self, reason: &str) {
        if self.grabbed {
            self.caps_lock_was_on = self
                .devices
                .iter()
                .any(|device| device.keyboard.caps_lock_is_on());
            let outputs = self.router.release_all();
            self.deliver_everywhere(&outputs);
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

fn takes_caps_lock(hyper: &Hyper, was_on: bool) -> bool {
    let still_toggles = hyper.quick_press == QuickPress::CapsLock;
    hyper.key == KEY_CAPSLOCK && !(still_toggles && was_on)
}

fn reached(value: i32, index: usize, devices: usize) -> std::ops::Range<usize> {
    if value == 0 {
        0..devices
    } else {
        index.min(devices)..(index + 1).min(devices)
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

/// Copies and grabs a keyboard. A keyboard that can't be copied or grabbed is
/// left alone, with a warning naming it; its keys still reach the desktop.
fn take(device: &mut Device) {
    let keyboard = &device.keyboard;
    let copy = match keyboard.copy() {
        Ok(copy) => copy,
        Err(error) => {
            warn(&format!(
                "Could not copy {} ({}), so it is left alone: {error}",
                keyboard.name(),
                keyboard.path.display()
            ));
            return;
        }
    };
    if let Err(error) = keyboard.grab(true) {
        warn(&format!(
            "Could not grab {} ({}), so it is left alone: {error}",
            keyboard.name(),
            keyboard.path.display()
        ));
        return;
    }
    device.copy = Some(copy);
}

/// Writes a warning to the journal. The `<4>` prefix sets its priority, so
/// it passes the unit's `LogLevelMax=warning`. Never pass key events here.
fn warn(message: &str) {
    eprintln!("<4>nimble-keyd: {message}");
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
    fn a_key_let_go_on_one_keyboard_is_lifted_on_every_copy() {
        assert_eq!(reached(1, 1, 3), 1..2);
        assert_eq!(reached(2, 0, 3), 0..1);
        assert_eq!(reached(0, 1, 3), 0..3);
        assert!(reached(1, 3, 3).is_empty());
        assert!(reached(1, 0, 0).is_empty());
    }

    #[test]
    fn caps_lock_goes_off_when_hyper_takes_its_key_unless_the_user_can_still_tap_it_off() {
        let hyper = |key, quick_press| Hyper {
            key,
            quick_press,
            include_shift: true,
            tap_leader: None,
        };
        let caps = hyper(KEY_CAPSLOCK, QuickPress::None);
        assert!(takes_caps_lock(&caps, true));
        assert!(takes_caps_lock(&caps, false));
        let toggles = hyper(KEY_CAPSLOCK, QuickPress::CapsLock);
        assert!(!takes_caps_lock(&toggles, true));
        assert!(
            takes_caps_lock(&toggles, false),
            "recording a key with Hyper turned it on"
        );
        assert!(!takes_caps_lock(&hyper(97, QuickPress::None), false));
    }

    #[test]
    fn a_release_mismatch_names_the_stale_side() {
        assert!(mismatch("0.1.9", "0.1.10").contains("Quit and reopen Nimble"));
        assert!(mismatch("0.2.0", "0.1.10").contains("Install the Nimble 0.2.0 package"));
    }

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

    #[test]
    fn systemd_hears_from_a_busy_loop_a_few_times_a_second() {
        let start = Instant::now();
        let turn =
            |watchdog: &mut Watchdog, ms: u64| watchdog.due(start + Duration::from_millis(ms));

        let mut typing = Watchdog::default();
        let pings = (0..=1000).filter(|&ms| turn(&mut typing, ms)).count();
        assert_eq!(pings, 5);

        let mut idle = Watchdog::default();
        let pinged: Vec<u64> = (0..=10)
            .map(|step| step * 100)
            .filter(|&ms| turn(&mut idle, ms))
            .collect();
        assert_eq!(pinged, [0, 300, 600, 900]);
    }

    use std::io::{BufRead, BufReader};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::super::protocol::{LeaderKey, Mode};
    use super::super::uapi::read_events;

    fn observe(path: &Path) -> std::fs::File {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
            .expect("observer")
    }

    fn keys(file: &mut std::fs::File) -> Vec<(u16, i32)> {
        std::thread::sleep(Duration::from_millis(100));
        read_events(file)
            .unwrap_or_default()
            .into_iter()
            .filter(|event| event.kind == EV_KEY)
            .map(|event| (event.code, event.value))
            .collect()
    }

    fn send(stream: &UnixStream, request: &Request) {
        let mut stream = stream;
        stream.write_all(&encode(request)).expect("send");
    }

    /// Reads events until one matches, or gives up after `limit`.
    fn wait(
        reader: &mut BufReader<UnixStream>,
        limit: Duration,
        want: impl Fn(&Event) -> bool,
    ) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            let mut line = Vec::new();
            if reader
                .read_until(b'\n', &mut line)
                .is_ok_and(|read| read > 0)
                && decode::<Event>(line.trim_ascii_end()).is_some_and(|event| want(&event))
            {
                return true;
            }
        }
        false
    }

    fn released(reason: &'static str) -> impl Fn(&Event) -> bool {
        move |event| matches!(event, Event::Released { reason: r } if r == reason)
    }

    /// Run as root in a throwaway Linux VM, never on a machine someone is
    /// using: `sudo -E cargo test keyd -- --ignored`.
    #[test]
    #[ignore = "needs root and /dev/uinput in a throwaway VM"]
    fn the_server_follows_nimble_the_keyboards_and_the_emergency_keys() {
        use super::super::uapi::Virtual;
        const A: u16 = 30;
        const B: u16 = 48;
        const F1: u16 = 59;

        let socket = std::env::temp_dir().join(format!("nimble-keyd-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("socket");
        let mut first = Virtual::keyboard("Nimble test keyboard 1").expect("uinput");
        let first_path = first.event_path();
        first.key(A, 1).expect("type");

        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut server = Server::new(
                    listener,
                    vec![std::env::current_exe().expect("exe")],
                    // SAFETY: geteuid has no preconditions.
                    || Some(unsafe { libc::geteuid() }),
                    |name| name.starts_with("Nimble test keyboard"),
                )
                .expect("server");
                loop {
                    if let Some(code) = server.step() {
                        return Some(code);
                    }
                    if stop.load(Ordering::Relaxed) {
                        return None;
                    }
                }
            })
        };

        let client = UnixStream::connect(&socket).expect("connect");
        client
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("timeout");
        let mut reader = BufReader::new(client.try_clone().expect("clone"));
        let pinging = Arc::new(AtomicBool::new(true));
        {
            let pinging = pinging.clone();
            let stop = stop.clone();
            let client = client.try_clone().expect("clone");
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    if pinging.load(Ordering::Relaxed) {
                        let mut stream = &client;
                        let _ = stream.write_all(&encode(&Request::Ping));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }
        send(
            &client,
            &Request::Hello {
                version: VERSION.into(),
            },
        );
        assert!(wait(&mut reader, Duration::from_secs(2), |e| matches!(
            e,
            Event::Ready { .. }
        )));
        let config = Config {
            leaders: vec![LeaderKey {
                id: 7,
                key: F1,
                mode: Mode::Tap,
                hold_ms: 0,
            }],
            ..Config::default()
        };
        send(
            &client,
            &Request::Configure {
                config: config.clone(),
            },
        );

        // A key held when the grab would start leaves it waiting.
        let captured = |e: &Event| *e == Event::Captured;
        assert!(!wait(&mut reader, Duration::from_millis(500), captured));
        first.key(A, 0).expect("type");
        assert!(wait(&mut reader, Duration::from_secs(2), captured));

        // Routing: the leader reaches Nimble and no app sees it.
        let mut seen = observe(&first_path);
        first.key(F1, 1).expect("type");
        first.key(F1, 0).expect("type");
        assert!(wait(&mut reader, Duration::from_secs(2), |e| *e
            == Event::Leader { id: 7 }));
        assert!(keys(&mut seen).is_empty(), "the grab hides keys");
        send(&client, &Request::MenuOpen);

        // Hotplug: a new keyboard is taken, and unplugging it does no harm.
        let mut second = Virtual::keyboard("Nimble test keyboard 2").expect("uinput");
        let second_path = second.event_path();
        std::thread::sleep(Duration::from_millis(500));
        let mut seen_second = observe(&second_path);
        second.key(B, 1).expect("type");
        second.key(B, 0).expect("type");
        assert!(
            keys(&mut seen_second).is_empty(),
            "the new keyboard is grabbed"
        );
        drop(second);
        std::thread::sleep(Duration::from_millis(300));
        first.key(F1, 1).expect("type");
        first.key(F1, 0).expect("type");
        assert!(wait(&mut reader, Duration::from_secs(2), |e| *e
            == Event::Leader { id: 7 }));
        send(&client, &Request::MenuOpen);

        // A locked session pauses the config, which gives the keyboard back.
        send(
            &client,
            &Request::Configure {
                config: Config {
                    paused: true,
                    ..config.clone()
                },
            },
        );
        assert!(wait(
            &mut reader,
            Duration::from_secs(2),
            released("No keys to capture.")
        ));
        first.key(B, 1).expect("type");
        first.key(B, 0).expect("type");
        assert_eq!(keys(&mut seen), [(B, 1), (B, 0)]);
        send(
            &client,
            &Request::Configure {
                config: config.clone(),
            },
        );
        assert!(wait(&mut reader, Duration::from_secs(2), captured));

        // A hung Nimble stops pinging and loses the keyboard within a second.
        pinging.store(false, Ordering::Relaxed);
        let hung = Instant::now();
        assert!(wait(
            &mut reader,
            Duration::from_secs(2),
            released("Nimble stopped responding.")
        ));
        assert!(hung.elapsed() < Duration::from_secs(1));
        pinging.store(true, Ordering::Relaxed);
        assert!(wait(&mut reader, Duration::from_secs(2), captured));

        // Both Shift keys and Escape give the keyboard back and stop the helper.
        for (code, value) in [(42, 1), (54, 1), (1, 1), (1, 0), (54, 0), (42, 0)] {
            first.key(code, value).expect("type");
        }
        assert_eq!(server.join().expect("server"), Some(EMERGENCY_EXIT));
        let _ = keys(&mut seen);
        first.key(B, 1).expect("type");
        first.key(B, 0).expect("type");
        assert_eq!(keys(&mut seen), [(B, 1), (B, 0)]);
        stop.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(&socket);
    }
}
