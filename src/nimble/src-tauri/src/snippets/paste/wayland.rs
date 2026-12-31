use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::sync::Arc;
use std::time::{Duration, Instant};

use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop, event_created_child,
};
use wayland_protocols::ext::data_control::v1::client as ext;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::data_control::v1::client as wlr;

use super::linux::{Content, HINT, Keys, TEXT_TYPES, UNANSWERED, readable, wayland_front};
use super::{Front, System};

const KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes { include "evdev+aliases(qwerty)" };
xkb_types { include "complete" };
xkb_compat { include "complete" };
xkb_symbols { include "pc+us+inet(evdev)" };
};
"#;
const XKB_V1: u32 = 1;
const SHIFT_KEY: u32 = 42;
const LEFT_KEY: u32 = 105;
const INSERT_KEY: u32 = 110;
const SHIFT_MASK: u32 = 1;
const READ_LIMIT: Duration = Duration::from_millis(500);
const SAVE_LIMIT: Duration = Duration::from_secs(2);
const NOTICED: Duration = Duration::from_millis(300);
const KEY_PAUSE: Duration = Duration::from_millis(8);
const LEFT_AT_ONCE: usize = 16;

type Format = (String, Arc<Vec<u8>>);

#[derive(Clone)]
enum Offer {
    Ext(ext::ext_data_control_offer_v1::ExtDataControlOfferV1),
    Wlr(wlr::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1),
}

impl Offer {
    fn id(&self) -> ObjectId {
        match self {
            Self::Ext(offer) => offer.id(),
            Self::Wlr(offer) => offer.id(),
        }
    }

    fn receive(&self, mime: &str, into: &OwnedFd) {
        match self {
            Self::Ext(offer) => offer.receive(mime.to_owned(), into.as_fd()),
            Self::Wlr(offer) => offer.receive(mime.to_owned(), into.as_fd()),
        }
    }

    fn destroy(&self) {
        match self {
            Self::Ext(offer) => offer.destroy(),
            Self::Wlr(offer) => offer.destroy(),
        }
    }
}

enum Manager {
    Ext(ext::ext_data_control_manager_v1::ExtDataControlManagerV1),
    Wlr(wlr::zwlr_data_control_manager_v1::ZwlrDataControlManagerV1),
}

enum Device {
    Ext(ext::ext_data_control_device_v1::ExtDataControlDeviceV1),
    Wlr(wlr::zwlr_data_control_device_v1::ZwlrDataControlDeviceV1),
}

struct Source {
    id: ObjectId,
    formats: Vec<Format>,
    snippet: bool,
}

#[derive(Default)]
struct State {
    mimes: HashMap<ObjectId, Vec<String>>,
    offers: [Option<Offer>; 2],
    sources: [Option<Source>; 2],
    reads: usize,
    finished: bool,
}

impl State {
    fn offered(&mut self, which: usize, offer: Option<Offer>) {
        let old = std::mem::replace(&mut self.offers[which], offer);
        if let Some(old) = old {
            self.mimes.remove(&old.id());
            old.destroy();
        }
    }

    fn mime(&mut self, offer: ObjectId, mime: String) {
        self.mimes.entry(offer).or_default().push(mime);
    }

    fn send(&mut self, source: &ObjectId, mime: &str, into: OwnedFd) {
        let Some(source) = self
            .sources
            .iter()
            .flatten()
            .find(|known| known.id == *source)
        else {
            return;
        };
        let Some((_, bytes)) = source.formats.iter().find(|(name, _)| name == mime) else {
            return;
        };
        if source.snippet && mime != HINT {
            self.reads += 1;
        }
        let bytes = bytes.clone();
        std::thread::spawn(move || {
            let _ = std::fs::File::from(into).write_all(&bytes);
        });
    }

    fn cancelled(&mut self, source: &ObjectId) {
        for owned in &mut self.sources {
            if owned.as_ref().is_some_and(|owned| owned.id == *source) {
                *owned = None;
            }
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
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

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(State: ignore ZwpVirtualKeyboardV1);

macro_rules! data_control {
    ($protocol:ident, $variant:ident, $manager_mod:ident::$manager:ident, $device_mod:ident::$device:ident, $offer_mod:ident::$offer:ident, $source_mod:ident::$source:ident) => {
        delegate_noop!(State: ignore $protocol::$manager_mod::$manager);

        impl Dispatch<$protocol::$device_mod::$device, ()> for State {
            fn event(
                state: &mut Self,
                _: &$protocol::$device_mod::$device,
                event: $protocol::$device_mod::Event,
                (): &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                use $protocol::$device_mod::Event;
                match event {
                    Event::Selection { id } => state.offered(0, id.map(Offer::$variant)),
                    Event::PrimarySelection { id } => state.offered(1, id.map(Offer::$variant)),
                    Event::Finished => state.finished = true,
                    _ => {}
                }
            }

            event_created_child!(State, $protocol::$device_mod::$device, [
                $protocol::$device_mod::EVT_DATA_OFFER_OPCODE => ($protocol::$offer_mod::$offer, ()),
            ]);
        }

        impl Dispatch<$protocol::$offer_mod::$offer, ()> for State {
            fn event(
                state: &mut Self,
                offer: &$protocol::$offer_mod::$offer,
                event: $protocol::$offer_mod::Event,
                (): &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                if let $protocol::$offer_mod::Event::Offer { mime_type } = event {
                    state.mime(offer.id(), mime_type);
                }
            }
        }

        impl Dispatch<$protocol::$source_mod::$source, ()> for State {
            fn event(
                state: &mut Self,
                source: &$protocol::$source_mod::$source,
                event: $protocol::$source_mod::Event,
                (): &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                use $protocol::$source_mod::Event;
                match event {
                    Event::Send { mime_type, fd } => state.send(&source.id(), &mime_type, fd),
                    Event::Cancelled => {
                        state.cancelled(&source.id());
                        source.destroy();
                    }
                    _ => {}
                }
            }
        }
    };
}

data_control!(
    ext,
    Ext,
    ext_data_control_manager_v1::ExtDataControlManagerV1,
    ext_data_control_device_v1::ExtDataControlDeviceV1,
    ext_data_control_offer_v1::ExtDataControlOfferV1,
    ext_data_control_source_v1::ExtDataControlSourceV1
);
data_control!(
    wlr,
    Wlr,
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
    zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
    zwlr_data_control_offer_v1::ZwlrDataControlOfferV1,
    zwlr_data_control_source_v1::ZwlrDataControlSourceV1
);

struct Keyboard {
    keyboard: ZwpVirtualKeyboardV1,
    started: Instant,
}

impl Keyboard {
    fn key(&self, key: u32, down: bool) {
        let time = u32::try_from(self.started.elapsed().as_millis()).unwrap_or(u32::MAX);
        self.keyboard.key(time, key, u32::from(down));
    }

    fn shift(&self, down: bool) {
        self.key(SHIFT_KEY, down);
        self.keyboard
            .modifiers(if down { SHIFT_MASK } else { 0 }, 0, 0, 0);
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        self.keyboard.destroy();
    }
}

pub(super) struct Clipboard {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    manager: Manager,
    device: Device,
    seat: WlSeat,
    primary: bool,
    keyboards: Option<ZwpVirtualKeyboardManagerV1>,
    keyboard: Option<Keyboard>,
    saved: [Vec<Format>; 2],
    keys: Keys,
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

fn text_type(offered: &[String]) -> Option<&'static str> {
    [
        "text/plain;charset=utf-8",
        "UTF8_STRING",
        "text/plain",
        "TEXT",
        "STRING",
    ]
    .into_iter()
    .find(|wanted| offered.iter().any(|mime| mime == wanted))
}

fn read_all(from: OwnedFd) -> Option<Vec<u8>> {
    let mut file = std::fs::File::from(from);
    let mut bytes = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    while readable(&file, READ_LIMIT) {
        match file.read(&mut chunk) {
            Ok(0) => return Some(bytes),
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    None
}

impl Clipboard {
    pub(super) fn connect(keys: Keys) -> Option<Self> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).ok()?;
        let handle = queue.handle();
        let seat: WlSeat = globals.bind(&handle, 1..=1, ()).ok()?;
        let manager = globals
            .bind(&handle, 1..=1, ())
            .map(Manager::Ext)
            .or_else(|_| globals.bind(&handle, 1..=2, ()).map(Manager::Wlr))
            .ok()?;
        let primary = match &manager {
            Manager::Ext(_) => true,
            Manager::Wlr(manager) => manager.version() >= 2,
        };
        let device = match &manager {
            Manager::Ext(manager) => Device::Ext(manager.get_data_device(&seat, &handle, ())),
            Manager::Wlr(manager) => Device::Wlr(manager.get_data_device(&seat, &handle, ())),
        };
        let keyboards = (keys == Keys::Virtual)
            .then(|| globals.bind(&handle, 1..=1, ()).ok())
            .flatten();
        let mut state = State::default();
        queue.roundtrip(&mut state).ok()?;
        queue.roundtrip(&mut state).ok()?;
        Some(Self {
            conn,
            queue,
            state,
            manager,
            device,
            seat,
            primary,
            keyboards,
            keyboard: None,
            saved: [Vec::new(), Vec::new()],
            keys,
        })
    }

    fn receive(&self, offer: &Offer, mime: &str) -> Option<Vec<u8>> {
        let (from, into) = std::io::pipe().ok()?;
        offer.receive(mime, &into.into());
        self.conn.flush().ok()?;
        read_all(from.into())
    }

    fn save(&self, which: usize) -> Option<Vec<Format>> {
        let Some(offer) = &self.state.offers[which] else {
            return Some(Vec::new());
        };
        let until = Instant::now() + SAVE_LIMIT;
        let mut saved = Vec::new();
        let mimes = self.state.mimes.get(&offer.id());
        for mime in mimes.into_iter().flatten() {
            if Instant::now() >= until {
                break;
            }
            if let Some(bytes) = self.receive(offer, mime) {
                saved.push((mime.clone(), Arc::new(bytes)));
            }
        }
        (!saved.is_empty() || mimes.is_none_or(Vec::is_empty)).then_some(saved)
    }

    fn set(&mut self, which: usize, formats: Vec<Format>, snippet: bool) {
        let handle = self.queue.handle();
        let id = match (&self.manager, &self.device) {
            (Manager::Ext(manager), Device::Ext(device)) => {
                let source = (!formats.is_empty()).then(|| {
                    let source = manager.create_data_source(&handle, ());
                    for (mime, _) in &formats {
                        source.offer(mime.clone());
                    }
                    source
                });
                if which == 0 {
                    device.set_selection(source.as_ref());
                } else {
                    device.set_primary_selection(source.as_ref());
                }
                source.map(|source| source.id())
            }
            (Manager::Wlr(manager), Device::Wlr(device)) => {
                let source = (!formats.is_empty()).then(|| {
                    let source = manager.create_data_source(&handle, ());
                    for (mime, _) in &formats {
                        source.offer(mime.clone());
                    }
                    source
                });
                if which == 0 {
                    device.set_selection(source.as_ref());
                } else {
                    device.set_primary_selection(source.as_ref());
                }
                source.map(|source| source.id())
            }
            _ => None,
        };
        self.state.sources[which] = id.map(|id| Source {
            id,
            formats,
            snippet,
        });
    }

    fn round(&mut self) -> Result<(), String> {
        self.queue
            .roundtrip(&mut self.state)
            .map(|_| ())
            .map_err(|error| format!("Nimble couldn't reach the desktop. {error}"))
    }

    fn keyboard(&mut self) -> Result<&Keyboard, String> {
        if self.keyboard.is_none() {
            let manager = self
                .keyboards
                .as_ref()
                .ok_or("This desktop doesn't let Nimble press keys.")?;
            let handle = self.queue.handle();
            let keyboard = Keyboard {
                keyboard: manager.create_virtual_keyboard(&self.seat, &handle, ()),
                started: Instant::now(),
            };
            let keymap = [KEYMAP.as_bytes(), &[0]].concat();
            let file = memory(&keymap).map_err(|error| error.to_string())?;
            keyboard
                .keyboard
                .keymap(XKB_V1, file.as_fd(), keymap.len() as u32);
            self.keyboard = Some(keyboard);
            self.round()?;
        }
        self.keyboard
            .as_ref()
            .ok_or_else(|| "The keyboard was lost.".into())
    }
}

impl Content for Clipboard {
    fn serving(&self) -> bool {
        !self.state.finished
            && self.conn.protocol_error().is_none()
            && self.state.sources.iter().any(Option::is_some)
    }
}

impl System for Clipboard {
    fn front(&mut self) -> Front {
        wayland_front()
    }

    fn clipboard_text(&mut self) -> Result<String, String> {
        let Some(offer) = &self.state.offers[0] else {
            return Ok(String::new());
        };
        let mimes = self.state.mimes.get(&offer.id());
        let Some(mime) = mimes.and_then(|mimes| text_type(mimes)) else {
            return Ok(String::new());
        };
        self.receive(offer, mime)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .ok_or_else(|| UNANSWERED.into())
    }

    fn offer(&mut self, text: &str) -> Result<(), String> {
        if self.keys == Keys::Virtual {
            let _ = self.keyboard();
        }
        self.saved = [
            self.save(0).ok_or(UNANSWERED)?,
            self.save(1).unwrap_or_default(),
        ];
        let bytes = Arc::new(text.as_bytes().to_vec());
        let formats: Vec<Format> = TEXT_TYPES
            .iter()
            .chain(&["UTF8_STRING"])
            .map(|mime| ((*mime).to_owned(), bytes.clone()))
            .chain([(HINT.to_owned(), Arc::new(b"secret".to_vec()))])
            .collect();
        self.set(0, formats.clone(), true);
        if self.primary {
            self.set(1, formats, true);
        }
        self.round()?;
        if self.state.sources[0].is_some() {
            Ok(())
        } else {
            Err("Another app is keeping the clipboard. Try again.".into())
        }
    }

    fn pump(&mut self, time: Duration) {
        let until = Instant::now() + time;
        loop {
            let failed =
                self.queue.dispatch_pending(&mut self.state).is_err() || self.conn.flush().is_err();
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            if failed {
                std::thread::sleep(left);
                return;
            }
            let Some(guard) = self.queue.prepare_read() else {
                continue;
            };
            if readable(&guard.connection_fd(), left) && guard.read().is_err() {
                std::thread::sleep(until.saturating_duration_since(Instant::now()));
                return;
            }
        }
    }

    fn modifiers_down(&mut self) -> bool {
        false
    }

    fn prepare(&mut self) -> Result<(), String> {
        if self.keys != Keys::Virtual {
            return self.keys.get_ready(self);
        }
        let made = self.keyboard()?.started;
        self.pump(NOTICED.saturating_sub(made.elapsed()));
        Ok(())
    }

    fn send_paste(&mut self) -> Result<(), String> {
        if self.keys != Keys::Virtual {
            return self.keys.paste(self);
        }
        self.keyboard()?.shift(true);
        self.pump(KEY_PAUSE);
        self.keyboard()?.key(INSERT_KEY, true);
        self.pump(KEY_PAUSE);
        self.keyboard()?.key(INSERT_KEY, false);
        self.keyboard()?.shift(false);
        self.round()
    }

    fn reads(&self) -> usize {
        self.state.reads
    }

    fn send_left(&mut self, count: usize) -> Result<(), String> {
        if self.keys != Keys::Virtual {
            return self.keys.left(self, count);
        }
        for sent in 1..=count {
            let keyboard = self.keyboard()?;
            keyboard.key(LEFT_KEY, true);
            keyboard.key(LEFT_KEY, false);
            if sent % LEFT_AT_ONCE == 0 {
                self.pump(KEY_PAUSE);
            }
        }
        self.round()
    }

    fn owns(&mut self) -> bool {
        self.state.sources.iter().any(Option::is_some)
    }

    fn restore(&mut self) {
        for which in 0..self.saved.len() {
            if self.state.sources[which].is_some() {
                let formats = std::mem::take(&mut self.saved[which]);
                self.set(which, formats, false);
            }
        }
        self.keyboard = None;
        let _ = self.round();
    }

    fn keep(&mut self) {
        self.keyboard = None;
        let _ = self.conn.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_is_read_in_the_best_type_offered() {
        let best = |offered: &[&str]| {
            text_type(
                &offered
                    .iter()
                    .map(|mime| (*mime).into())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            best(&["STRING", "text/plain", "UTF8_STRING"]),
            Some("UTF8_STRING")
        );
        assert_eq!(best(&["text/html", "text/plain"]), Some("text/plain"));
        assert_eq!(best(&["image/png"]), None);
    }
}
