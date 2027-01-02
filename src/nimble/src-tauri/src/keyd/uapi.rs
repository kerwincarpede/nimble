//! The Linux input calls the helper needs: reading and grabbing a keyboard
//! through evdev, and a uinput copy of it that carries its name and IDs, so
//! per-keyboard layouts still apply.

use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::router::{KEY_CAPSLOCK, KEY_UNKNOWN};

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;
pub const EV_ABS: u16 = 3;
pub const EV_MSC: u16 = 4;
pub const EV_LED: u16 = 0x11;
const EV_MAX: usize = 0x1f;
const KEY_MAX: usize = 0x2ff;
const REL_MAX: usize = 0x0f;
const ABS_MAX: usize = 0x3f;
const MSC_MAX: usize = 0x07;
const LED_MAX: usize = 0x0f;
const BUS_VIRTUAL: u16 = 0x06;
/// Marks the helper's own virtual keyboards so it never grabs them.
pub const PHYS: &str = "nimble-keyd";

const fn ioc(dir: u64, kind: u8, nr: u64, size: usize) -> u64 {
    (dir << 30) | ((size as u64) << 16) | ((kind as u64) << 8) | nr
}
const WRITE: u64 = 1;
const READ: u64 = 2;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct UinputAbsSetup {
    code: u16,
    absinfo: AbsInfo,
}

#[derive(Debug, Clone, Copy)]
pub struct Event {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

fn ioctl(fd: RawFd, request: u64, arg: *mut libc::c_void) -> std::io::Result<i32> {
    // SAFETY: each caller passes a request number and a buffer that match the
    // kernel's definition of that request.
    let result = unsafe { libc::ioctl(fd, request as _, arg) };
    if result < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(result)
    }
}

fn bits(fd: RawFd, kind: usize, max: usize) -> Vec<u16> {
    let mut buffer = vec![0_u8; max / 8 + 1];
    let request = ioc(READ, b'E', 0x20 + kind as u64, buffer.len());
    if ioctl(fd, request, buffer.as_mut_ptr().cast()).is_err() {
        return Vec::new();
    }
    set_bits(&buffer)
}

fn set_bits(buffer: &[u8]) -> Vec<u16> {
    (0..buffer.len() * 8)
        .filter(|&bit| buffer[bit / 8] & (1 << (bit % 8)) != 0)
        .map(|bit| bit as u16)
        .collect()
}

fn text(fd: RawFd, nr: u64) -> String {
    let mut buffer = [0_u8; 256];
    let request = ioc(READ, b'E', nr, buffer.len());
    if ioctl(fd, request, buffer.as_mut_ptr().cast()).is_err() {
        return String::new();
    }
    let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
    String::from_utf8_lossy(&buffer[..end]).into_owned()
}

const MOUSE_BUTTONS: std::ops::RangeInclusive<u16> = 0x110..=0x117;
const TOUCH: u16 = 0x14a;
const TWO_FINGERS: u16 = 0x14d;
const WHEELS: [u16; 4] = [0x06, 0x08, 0x0b, 0x0c];
const TOUCHPAD_TAP: Duration = Duration::from_millis(200);

pub fn scrolls(event: Event) -> bool {
    event.kind == EV_REL && WHEELS.contains(&event.code)
}

#[derive(Default)]
struct Touch {
    began: Option<Instant>,
}

impl Touch {
    fn clicks_or_scrolls(&mut self, event: Event, now: Instant) -> bool {
        if event.kind != EV_KEY {
            return scrolls(event);
        }
        match (event.code, event.value) {
            (TOUCH, 1) => {
                self.began = Some(now);
                false
            }
            (TOUCH, 0) => self
                .began
                .take()
                .is_some_and(|began| now.saturating_duration_since(began) <= TOUCHPAD_TAP),
            (code, 1) => MOUSE_BUTTONS.contains(&code) || code == TWO_FINGERS,
            _ => false,
        }
    }
}

fn is_pointer(keys: &[u16]) -> bool {
    !is_keyboard(keys)
        && keys
            .iter()
            .any(|key| *key == TOUCH || MOUSE_BUTTONS.contains(key))
}

pub struct Pointer {
    pub path: PathBuf,
    file: File,
    name: String,
    touch: Touch,
}

impl Pointer {
    pub fn open(path: &Path) -> Option<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
            .ok()?;
        let fd = file.as_raw_fd();
        if text(fd, 0x07) == PHYS || !is_pointer(&bits(fd, EV_KEY as usize, KEY_MAX)) {
            return None;
        }
        Some(Self {
            path: path.to_path_buf(),
            name: text(fd, 0x06),
            touch: Touch::default(),
            file,
        })
    }

    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn used(&mut self, now: Instant) -> bool {
        let mut used = false;
        for event in read_events(&mut self.file).unwrap_or_default() {
            used |= self.touch.clicks_or_scrolls(event, now);
        }
        used
    }

    pub fn forget(&mut self) {
        let _ = read_events(&mut self.file);
        self.touch = Touch::default();
    }
}

/// A keyboard has keys from the main block, Escape to F12. Mice, power
/// buttons, media remotes and lid switches do not. Nothing else is required:
/// a keyboard without kernel repeat, scan codes or lights still counts.
pub fn is_keyboard(keys: &[u16]) -> bool {
    const KEY_ESC: u16 = 1;
    const KEY_F12: u16 = 88;
    keys.iter().any(|key| (KEY_ESC..=KEY_F12).contains(key))
}

pub struct Keyboard {
    pub path: PathBuf,
    file: File,
    name: String,
    id: InputId,
    events: Vec<u16>,
    keys: Vec<u16>,
}

impl Keyboard {
    /// Opens an input device, or `None` when it isn't a keyboard or is the
    /// helper's own.
    pub fn open(path: &Path) -> Option<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
            .ok()?;
        let fd = file.as_raw_fd();
        if text(fd, 0x07) == PHYS {
            return None;
        }
        let keys = bits(fd, EV_KEY as usize, KEY_MAX);
        if !is_keyboard(&keys) {
            return None;
        }
        let mut id = InputId::default();
        ioctl(fd, ioc(READ, b'E', 0x02, 8), (&raw mut id).cast()).ok()?;
        Some(Self {
            path: path.to_path_buf(),
            name: text(fd, 0x06),
            id,
            events: bits(fd, 0, EV_MAX),
            keys,
            file,
        })
    }

    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn grab(&self, on: bool) -> std::io::Result<()> {
        let request = ioc(WRITE, b'E', 0x90, std::mem::size_of::<libc::c_int>());
        ioctl(self.fd(), request, usize::from(on) as *mut libc::c_void).map(|_| ())
    }

    /// Keys down right now.
    pub fn held(&self) -> Vec<u16> {
        let mut buffer = vec![0_u8; KEY_MAX / 8 + 1];
        let request = ioc(READ, b'E', 0x18, buffer.len());
        if ioctl(self.fd(), request, buffer.as_mut_ptr().cast()).is_err() {
            return Vec::new();
        }
        set_bits(&buffer)
    }

    pub fn read(&mut self) -> std::io::Result<Vec<Event>> {
        read_events(&mut self.file)
    }

    /// Sets a lock light the desktop changed on the virtual keyboard.
    pub fn write(&mut self, event: Event) -> std::io::Result<()> {
        write_event(&mut self.file, event)
    }

    pub fn caps_lock_is_on(&self) -> bool {
        const LED_CAPSLOCK: u8 = 1 << 1;
        let mut lights = [0_u8; LED_MAX / 8 + 1];
        let request = ioc(READ, b'E', 0x19, lights.len());
        ioctl(self.fd(), request, lights.as_mut_ptr().cast()).is_ok()
            && lights[0] & LED_CAPSLOCK != 0
    }

    pub fn tap_caps_lock(&mut self) -> std::io::Result<()> {
        for value in [1, 0] {
            for (kind, code, value) in [(EV_KEY, KEY_CAPSLOCK, value), (EV_SYN, 0, 0)] {
                self.write(Event { kind, code, value })?;
            }
        }
        self.read().map(|_| ())
    }

    /// A virtual copy with the same name, IDs and capabilities, and the key
    /// the router taps that types nothing.
    pub fn copy(&self) -> std::io::Result<Virtual> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        let set = |nr: u64, value: u16| {
            let request = ioc(WRITE, b'U', nr, std::mem::size_of::<libc::c_int>());
            ioctl(fd, request, usize::from(value) as *mut libc::c_void)
        };
        let source = self.fd();
        for &kind in &self.events {
            // Kernel repeat on the copy would repeat each key twice. The
            // keyboard's own repeats pass through instead.
            if kind == 0x14 {
                continue;
            }
            set(100, kind)?;
            let (nr, codes) = match kind {
                EV_KEY => (101, [self.keys.as_slice(), &[KEY_UNKNOWN]].concat()),
                EV_REL => (102, bits(source, EV_REL as usize, REL_MAX)),
                EV_ABS => (103, bits(source, EV_ABS as usize, ABS_MAX)),
                EV_MSC => (104, bits(source, EV_MSC as usize, MSC_MAX)),
                EV_LED => (105, bits(source, EV_LED as usize, LED_MAX)),
                _ => continue,
            };
            for code in codes {
                set(nr, code)?;
                if kind == EV_ABS {
                    let mut absinfo = AbsInfo::default();
                    let request = ioc(READ, b'E', 0x40 + u64::from(code), 24);
                    ioctl(source, request, (&raw mut absinfo).cast())?;
                    let mut setup = UinputAbsSetup { code, absinfo };
                    let request = ioc(WRITE, b'U', 4, std::mem::size_of::<UinputAbsSetup>());
                    ioctl(fd, request, (&raw mut setup).cast())?;
                }
            }
        }
        let phys = CString::new(PHYS).unwrap_or_default();
        let request = ioc(WRITE, b'U', 108, std::mem::size_of::<*const libc::c_char>());
        ioctl(fd, request, phys.as_ptr() as *mut libc::c_void)?;
        let mut setup = UinputSetup {
            id: self.id,
            name: [0; 80],
            ff_effects_max: 0,
        };
        let name = self.name.as_bytes();
        let length = name.len().min(79);
        setup.name[..length].copy_from_slice(&name[..length]);
        let request = ioc(WRITE, b'U', 3, std::mem::size_of::<UinputSetup>());
        ioctl(fd, request, (&raw mut setup).cast())?;
        ioctl(fd, ioc(0, b'U', 1, 0), std::ptr::null_mut())?;
        Ok(Virtual { file })
    }
}

pub struct Virtual {
    file: File,
}

impl Virtual {
    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    pub fn send(&mut self, event: Event) -> std::io::Result<()> {
        write_event(&mut self.file, event)
    }

    pub fn key(&mut self, code: u16, value: i32) -> std::io::Result<()> {
        self.send(Event {
            kind: EV_KEY,
            code,
            value,
        })?;
        self.send(Event {
            kind: EV_SYN,
            code: 0,
            value: 0,
        })
    }

    /// Lock lights and other events the desktop sends back to the keyboard.
    pub fn read(&mut self) -> std::io::Result<Vec<Event>> {
        read_events(&mut self.file)
    }
}

impl Drop for Virtual {
    fn drop(&mut self) {
        let _ = ioctl(self.fd(), ioc(0, b'U', 2, 0), std::ptr::null_mut());
    }
}

const EVENT_SIZE: usize = std::mem::size_of::<libc::input_event>();

pub(super) fn read_events(file: &mut File) -> std::io::Result<Vec<Event>> {
    let mut buffer = [0_u8; EVENT_SIZE * 64];
    let mut events = Vec::new();
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(read) => {
                for chunk in buffer[..read].as_chunks::<EVENT_SIZE>().0 {
                    // SAFETY: the kernel writes whole `input_event` records.
                    let raw: libc::input_event =
                        unsafe { std::ptr::read_unaligned(chunk.as_ptr().cast()) };
                    events.push(Event {
                        kind: raw.type_,
                        code: raw.code,
                        value: raw.value,
                    });
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok(events),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

fn write_event(file: &mut File, event: Event) -> std::io::Result<()> {
    // SAFETY: `input_event` is plain data; zeroed is a valid value.
    let mut raw: libc::input_event = unsafe { std::mem::zeroed() };
    raw.type_ = event.kind;
    raw.code = event.code;
    raw.value = event.value;
    // SAFETY: `raw` is a fully initialised `input_event`.
    let bytes = unsafe { std::slice::from_raw_parts((&raw const raw).cast::<u8>(), EVENT_SIZE) };
    file.write_all(bytes)
}

/// The event devices under `/dev/input`.
pub fn event_devices() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("event"))
        })
        .collect();
    paths.sort();
    paths
}

impl Virtual {
    pub(super) fn pressing(name: &str, keys: &[u16]) -> std::io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        let set = |nr: u64, value: u16| {
            let request = ioc(WRITE, b'U', nr, std::mem::size_of::<libc::c_int>());
            ioctl(fd, request, usize::from(value) as *mut libc::c_void)
        };
        set(100, EV_KEY)?;
        for &key in keys {
            set(101, key)?;
        }
        let phys = CString::new(PHYS).unwrap_or_default();
        let request = ioc(WRITE, b'U', 108, std::mem::size_of::<*const libc::c_char>());
        ioctl(fd, request, phys.as_ptr() as *mut libc::c_void)?;
        let mut setup = UinputSetup {
            id: InputId {
                bustype: BUS_VIRTUAL,
                ..InputId::default()
            },
            name: [0; 80],
            ff_effects_max: 0,
        };
        let length = name.len().min(79);
        setup.name[..length].copy_from_slice(&name.as_bytes()[..length]);
        let request = ioc(WRITE, b'U', 3, std::mem::size_of::<UinputSetup>());
        ioctl(fd, request, (&raw mut setup).cast())?;
        ioctl(fd, ioc(0, b'U', 1, 0), std::ptr::null_mut())?;
        Ok(Self { file })
    }
}

#[cfg(test)]
impl Virtual {
    /// A keyboard made from nothing, standing in for a real one in tests. Like
    /// many virtual keyboards, it has no kernel repeat (EV_REP).
    pub(super) fn keyboard(name: &str) -> std::io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        let set = |nr: u64, value: u16| {
            let request = ioc(WRITE, b'U', nr, std::mem::size_of::<libc::c_int>());
            ioctl(fd, request, usize::from(value) as *mut libc::c_void)
        };
        set(100, EV_KEY)?;
        set(100, EV_LED)?;
        for key in 1..=248 {
            set(101, key)?;
        }
        for led in 0..=2 {
            set(105, led)?;
        }
        let mut setup = UinputSetup {
            id: InputId {
                bustype: 0x06,
                vendor: 0x1234,
                product: 0x5678,
                version: 1,
            },
            name: [0; 80],
            ff_effects_max: 0,
        };
        setup.name[..name.len()].copy_from_slice(name.as_bytes());
        let request = ioc(WRITE, b'U', 3, std::mem::size_of::<UinputSetup>());
        ioctl(fd, request, (&raw mut setup).cast())?;
        ioctl(fd, ioc(0, b'U', 1, 0), std::ptr::null_mut())?;
        Ok(Self { file })
    }

    /// The event device the kernel made for this keyboard.
    pub(super) fn event_path(&self) -> PathBuf {
        let mut buffer = [0_u8; 64];
        let request = ioc(READ, b'U', 44, buffer.len());
        ioctl(self.fd(), request, buffer.as_mut_ptr().cast()).expect("UI_GET_SYSNAME");
        let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
        let input = String::from_utf8_lossy(&buffer[..end]).into_owned();
        for _ in 0..100 {
            let event = std::fs::read_dir(format!("/sys/class/input/{input}"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .find(|name| name.starts_with("event"));
            if let Some(event) = event {
                let path = PathBuf::from(format!("/dev/input/{event}"));
                if path.exists() {
                    return path;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("No event device for {input}.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_numbers_match_the_kernel_headers() {
        assert_eq!(ioc(WRITE, b'E', 0x90, 4), 0x4004_4590, "EVIOCGRAB");
        assert_eq!(ioc(READ, b'E', 0x02, 8), 0x8008_4502, "EVIOCGID");
        assert_eq!(ioc(0, b'U', 1, 0), 0x5501, "UI_DEV_CREATE");
        assert_eq!(ioc(WRITE, b'U', 3, 92), 0x405c_5503, "UI_DEV_SETUP");
        assert_eq!(std::mem::size_of::<UinputSetup>(), 92);
        assert_eq!(std::mem::size_of::<UinputAbsSetup>(), 28);
    }

    #[test]
    fn only_devices_with_letters_count_as_keyboards() {
        let mut bitmap = [0_u8; 8];
        for key in [30_u16, 44, 57] {
            bitmap[usize::from(key) / 8] |= 1 << (key % 8);
        }
        let keys = set_bits(&bitmap);
        assert_eq!(keys, [30, 44, 57]);
        assert!(is_keyboard(&keys));
        assert!(is_keyboard(&[1, 42, 54, 59]), "a small keyboard counts");
        assert!(!is_keyboard(&[116]), "a power button is not a keyboard");
        assert!(!is_keyboard(&[0x110, 0x111]), "a mouse is not a keyboard");
        assert!(
            !is_keyboard(&[113, 114, 115]),
            "volume keys are not a keyboard"
        );
    }

    #[test]
    fn clicks_taps_and_scrolling_use_the_pointer_and_moving_it_does_not() {
        let now = Instant::now();
        let uses = |events: &[(u16, u16, i32, u64)]| {
            let mut touch = Touch::default();
            events
                .iter()
                .map(|&(kind, code, value, ms)| {
                    let event = Event { kind, code, value };
                    touch.clicks_or_scrolls(event, now + Duration::from_millis(ms))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            uses(&[(EV_KEY, 0x110, 1, 0), (EV_KEY, 0x110, 0, 50)]),
            [true, false]
        );
        assert_eq!(uses(&[(EV_REL, 8, 1, 0), (EV_REL, 6, -1, 0)]), [true, true]);
        assert_eq!(
            uses(&[(EV_REL, 0, 5, 0), (EV_REL, 1, 5, 0), (EV_ABS, 0, 9, 0)]),
            [false, false, false]
        );
        assert_eq!(
            uses(&[(EV_KEY, TOUCH, 1, 0), (EV_KEY, TOUCH, 0, 90)]),
            [false, true]
        );
        assert_eq!(
            uses(&[(EV_KEY, TOUCH, 1, 0), (EV_KEY, TOUCH, 0, 900)]),
            [false, false]
        );
        assert_eq!(uses(&[(EV_KEY, TOUCH, 0, 10)]), [false]);
        assert_eq!(uses(&[(EV_KEY, TWO_FINGERS, 1, 0)]), [true]);
        assert!(is_pointer(&[0x110, 0x111]), "a mouse");
        assert!(is_pointer(&[0x145, 0x14a]), "a touchpad");
        assert!(!is_pointer(&[116]), "a power button");
        assert!(
            !is_pointer(&[30, 0x110]),
            "a keyboard with buttons is already read as a keyboard"
        );
    }

    fn observe(path: &Path) -> File {
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
            .expect("observer")
    }

    fn keys(file: &mut File) -> Vec<(u16, i32)> {
        std::thread::sleep(std::time::Duration::from_millis(50));
        read_events(file)
            .unwrap_or_default()
            .into_iter()
            .filter(|event| event.kind == EV_KEY)
            .map(|event| (event.code, event.value))
            .collect()
    }

    /// Run as root in a throwaway Linux VM, never on a machine someone is
    /// using: `sudo -E cargo test keyd -- --ignored`.
    #[test]
    #[ignore = "needs root and /dev/uinput in a throwaway VM"]
    fn a_virtual_keyboard_is_routed_copied_and_freed_when_the_helper_stops() {
        use crate::keyd::protocol::{Config, LeaderKey, Mode};
        use crate::keyd::router::{Output, Router};
        const A: u16 = 30;
        const B: u16 = 48;
        const F1: u16 = 59;

        let mut fake = Virtual::keyboard("Nimble test keyboard").expect("uinput");
        let path = fake.event_path();
        let mut keyboard = Keyboard::open(&path).expect("a keyboard");
        assert_eq!(keyboard.name, "Nimble test keyboard");
        let mut copy = keyboard.copy().expect("a copy");
        let copy_path = copy.event_path();
        assert!(
            Keyboard::open(&copy_path).is_none(),
            "the helper never grabs its own copy"
        );
        let copy_file = observe(&copy_path);
        assert_eq!(text(copy_file.as_raw_fd(), 0x06), "Nimble test keyboard");
        let mut id = InputId::default();
        ioctl(
            copy_file.as_raw_fd(),
            ioc(READ, b'E', 0x02, 8),
            (&raw mut id).cast(),
        )
        .expect("EVIOCGID");
        assert_eq!(
            (id.vendor, id.product),
            (0x1234, 0x5678),
            "per-keyboard layouts follow the name and IDs"
        );
        let mut seen_on_copy = observe(&copy_path);
        let mut seen_on_real = observe(&path);
        keyboard.grab(true).expect("grab");

        let mut router = Router::default();
        let _ = router.configure(Config {
            leaders: vec![LeaderKey {
                id: 7,
                key: F1,
                mode: Mode::Tap,
                hold_ms: 0,
            }],
            hyper: None,
            ..Config::default()
        });
        for (code, value) in [(F1, 1), (F1, 0), (A, 1), (A, 0)] {
            fake.key(code, value).expect("type");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        let mut leaders = Vec::new();
        let now = std::time::Instant::now();
        for event in keyboard.read().expect("read") {
            if event.kind != EV_KEY {
                continue;
            }
            for output in router.key(event.code, event.value, now) {
                match output {
                    Output::Emit { code, value } => copy.key(code, value).expect("replay"),
                    Output::Leader(id) => leaders.push(id),
                    Output::Emergency => panic!("no emergency"),
                }
            }
        }
        for output in router.menu_open() {
            if let Output::Emit { code, value } = output {
                copy.key(code, value).expect("replay");
            }
        }
        assert_eq!(leaders, [7]);
        assert_eq!(keys(&mut seen_on_copy), [(A, 1), (A, 0)]);
        assert!(keys(&mut seen_on_real).is_empty(), "the grab hides keys");

        // A crashed helper closes its files, which ends the grab.
        drop(keyboard);
        fake.key(B, 1).expect("type");
        fake.key(B, 0).expect("type");
        assert_eq!(keys(&mut seen_on_real), [(B, 1), (B, 0)]);

        // Unplugging the keyboard ends its reads.
        drop(fake);
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(read_events(&mut seen_on_real).is_err());
        assert!(!event_devices().contains(&path) || Keyboard::open(&path).is_none());
    }
}
