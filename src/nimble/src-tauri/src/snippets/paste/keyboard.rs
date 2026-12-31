use std::io::Write;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_keyboard, wl_registry::WlRegistry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

use crate::wayland::Locks;

const PLAIN_KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes { include "evdev+aliases(qwerty)" };
xkb_types { include "complete" };
xkb_compat { include "complete" };
xkb_symbols { include "pc+us+inet(evdev)" };
};
"#;
const XKB_V1: u32 = 1;
const XKB_OFFSET: u32 = 8;
const SHIFT_KEY: u32 = 42;
const LEFT_KEY: u32 = 105;
const INSERT_KEY: u32 = 110;
const SHIFT_MASK: u32 = 1;
const NOTICED: Duration = Duration::from_millis(300);

static KEPT: Mutex<Option<Keyboard>> = Mutex::new(None);

#[derive(Default)]
struct Seat {
    has_keyboard: bool,
    keymap: Option<String>,
}

impl Dispatch<WlRegistry, GlobalListContents> for Seat {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Seat {
    fn event(
        seat: &mut Self,
        _: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        {
            seat.has_keyboard = has.contains(wl_seat::Capability::Keyboard);
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Seat {
    fn event(
        seat: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Keymap {
            format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
            fd,
            size,
        } = event
        {
            seat.keymap = read_keymap(fd, size);
        }
    }
}

delegate_noop!(Seat: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(Seat: ignore ZwpVirtualKeyboardV1);

fn read_keymap(from: OwnedFd, size: u32) -> Option<String> {
    let mut bytes = vec![0; usize::try_from(size).ok()?];
    std::fs::File::from(from)
        .read_exact_at(&mut bytes, 0)
        .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(text.trim_end_matches('\0').to_owned())
}

fn types(keymap: &str, key: u32, symbol: &str) -> bool {
    let code = format!("= {};", key + XKB_OFFSET);
    let Some(name) = keymap.lines().find_map(|line| {
        line.trim()
            .strip_suffix(&code)
            .map(str::trim)
            .filter(|name| name.starts_with('<'))
    }) else {
        return false;
    };
    keymap
        .split_once(&format!("key {name}"))
        .and_then(|(_, after)| after.split_once("};"))
        .is_some_and(|(symbols, _)| {
            symbols
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|found| found == symbol)
        })
}

fn can_paste(keymap: &str) -> bool {
    types(keymap, INSERT_KEY, "Insert") && types(keymap, LEFT_KEY, "Left")
}

fn memory(bytes: &[u8]) -> std::io::Result<OwnedFd> {
    let fd = unsafe { libc::memfd_create(c"nimble-keymap".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    file.write_all(bytes)?;
    Ok(file.into())
}

fn lost(error: impl std::fmt::Display) -> String {
    format!("Nimble couldn't reach the desktop. {error}")
}

pub(super) struct Keyboard {
    conn: Connection,
    queue: EventQueue<Seat>,
    seat: Seat,
    keyboard: ZwpVirtualKeyboardV1,
    locks: Locks,
    made: Instant,
}

impl Keyboard {
    fn make() -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(lost)?;
        let (globals, mut queue) = registry_queue_init::<Seat>(&conn).map_err(lost)?;
        let handle = queue.handle();
        let manager: ZwpVirtualKeyboardManagerV1 = globals
            .bind(&handle, 1..=1, ())
            .map_err(|_| "This desktop doesn't let Nimble press keys.")?;
        let wl_seat: wl_seat::WlSeat = globals
            .bind(&handle, 1..=wl_keyboard::REQ_RELEASE_SINCE, ())
            .map_err(lost)?;
        let mut seat = Seat::default();
        queue.roundtrip(&mut seat).map_err(lost)?;
        if seat.has_keyboard && wl_seat.version() >= wl_keyboard::REQ_RELEASE_SINCE {
            let real = wl_seat.get_keyboard(&handle, ());
            queue.roundtrip(&mut seat).map_err(lost)?;
            real.release();
        }
        let keymap = seat
            .keymap
            .take()
            .filter(|keymap| can_paste(keymap))
            .unwrap_or_else(|| PLAIN_KEYMAP.into());
        let bytes = [keymap.as_bytes(), &[0]].concat();
        let size = u32::try_from(bytes.len()).map_err(lost)?;
        let file = memory(&bytes).map_err(lost)?;
        let keyboard = manager.create_virtual_keyboard(&wl_seat, &handle, ());
        keyboard.keymap(XKB_V1, file.as_fd(), size);
        let mut kept = Self {
            conn,
            queue,
            seat,
            keyboard,
            locks: Locks::default(),
            made: Instant::now(),
        };
        kept.round()?;
        Ok(kept)
    }

    fn round(&mut self) -> Result<(), String> {
        self.queue
            .roundtrip(&mut self.seat)
            .map(|_| ())
            .map_err(lost)
    }

    fn key(&self, key: u32, down: bool) -> Result<(), String> {
        let time = u32::try_from(self.made.elapsed().as_millis()).unwrap_or(u32::MAX);
        self.keyboard.key(time, key, u32::from(down));
        self.conn.flush().map_err(lost)
    }

    pub(super) fn shift(&self, down: bool) -> Result<(), String> {
        self.key(SHIFT_KEY, down)?;
        if !down {
            return self.give_back_locks();
        }
        self.keyboard.modifiers(SHIFT_MASK, 0, 0, self.locks.layout);
        self.conn.flush().map_err(lost)
    }

    pub(super) fn give_back_locks(&self) -> Result<(), String> {
        self.keyboard
            .modifiers(0, 0, self.locks.locked, self.locks.layout);
        self.conn.flush().map_err(lost)
    }

    pub(super) fn insert(&self, down: bool) -> Result<(), String> {
        self.key(INSERT_KEY, down)
    }

    pub(super) fn left(&self) -> Result<(), String> {
        self.key(LEFT_KEY, true)?;
        self.key(LEFT_KEY, false)
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        self.keyboard.destroy();
        let _ = self.conn.flush();
    }
}

fn kept() -> MutexGuard<'static, Option<Keyboard>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn get_ready() -> Result<Duration, String> {
    let locks = crate::wayland::compositor().and_then(|compositor| compositor.keyboard_locks());
    let mut kept = kept();
    if kept
        .as_mut()
        .is_some_and(|keyboard| keyboard.round().is_err())
    {
        *kept = None;
    }
    if kept.is_none() {
        *kept = Some(Keyboard::make()?);
    }
    let keyboard = kept.as_mut().ok_or("The keyboard was lost.")?;
    keyboard.locks = locks.unwrap_or(keyboard.locks);
    Ok(NOTICED.saturating_sub(keyboard.made.elapsed()))
}

pub(super) fn press(keys: impl FnOnce(&Keyboard) -> Result<(), String>) -> Result<(), String> {
    let mut kept = kept();
    let keyboard = kept.as_mut().ok_or("The keyboard was lost.")?;
    let pressed = keys(keyboard).and_then(|()| keyboard.round());
    if pressed.is_err() {
        *kept = None;
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = "xkb_keymap {\nxkb_keycodes \"(unnamed)\" {\n\t<ESC>                = 9;\n\t<INS>                = 118;\n\t<LEFT>               = 113;\n\talias <LatA>         = <AC01>;\n};\nxkb_symbols \"(unnamed)\" {\n\tkey <LEFT>               {\t[            Left ] };\n\tkey <INS>                {\t[          Insert ] };\n};\n};";

    #[test]
    fn the_user_s_own_keymap_is_used_only_when_its_keys_can_paste() {
        assert!(can_paste(REAL));
        assert!(!can_paste(&REAL.replace("Insert ]", "Home ]")));
        assert!(!can_paste(&REAL.replace("Insert ]", "KP_Insert ]")));
        assert!(!can_paste(&REAL.replace("= 113", "= 114")));
        assert!(!can_paste(""));
    }

    #[test]
    fn a_keymap_is_read_whole_and_without_its_end_marker() {
        let file = memory(b"xkb_keymap { };\0").unwrap();
        assert_eq!(read_keymap(file, 16).as_deref(), Some("xkb_keymap { };"));
        let short = memory(b"xkb").unwrap();
        assert_eq!(read_keymap(short, 16), None);
    }
}
