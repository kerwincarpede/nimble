use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::{Duration, Instant};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri_plugin_global_shortcut::Code;
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xkb::{
    BoolCtrl, ConnectionExt as _, EventType, Group, ID, KeySymMap, KeyType, MapPart, NameDetail,
    PerClientFlag, SelectEventsAux, SelectEventsAuxStateNotify, StatePart,
};
use x11rb::protocol::xproto::{
    Allow, Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt, GrabMode, GrabStatus,
    KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask, KeyPressEvent, MapState, ModMask, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use super::super::hyper::HyperKey;
use super::super::model::RIGHT_MODIFIERS;
use super::desktop::{Capture, Menu, MenuInput};
use super::{
    Decision, Driver, HyperGate, HyperResponse, HyperTap, InputGate, KeyEvent, KeyKind,
    NativeInput, X11Keys, X11Status, lock,
};
use crate::x11_keys::{PLACES, accent, accent_key};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const ACTIVE_WAIT: Duration = Duration::from_millis(5);
const IDLE_WAIT: Duration = Duration::from_secs(1);

pub(super) struct Waker(Option<OwnedFd>);

impl Default for Waker {
    fn default() -> Self {
        let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        Self((fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) }))
    }
}

impl Waker {
    pub(super) fn fd(&self) -> RawFd {
        self.0.as_ref().map_or(-1, AsRawFd::as_raw_fd)
    }

    pub(super) fn wake(&self) {
        unsafe { libc::eventfd_write(self.fd(), 1) };
    }

    pub(super) fn clear(&self) {
        let mut count = 0;
        unsafe { libc::eventfd_read(self.fd(), &raw mut count) };
    }

    fn idle_wait(&self) -> Duration {
        if self.0.is_some() {
            IDLE_WAIT
        } else {
            ACTIVE_WAIT
        }
    }
}

pub(super) fn start(driver: Driver) {
    observe_session_lock(driver.clone());
    std::thread::spawn(move || {
        if let Err(error) = run(&driver) {
            driver.capability(
                false,
                Some(format!("X11 key capture is unavailable. {error}")),
            );
            if let Some(menu) = driver.input.desktop_menu.current() {
                driver.input.desktop_menu.reject(menu.id);
                driver.close_menu(menu.id);
            }
        }
    });
}

thread_local! {
    static LOCK_SUBSCRIPTIONS: std::cell::RefCell<Vec<gio::SignalSubscription>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Closes the menu when the screen locks and tells the Wayland keyboard
/// helper to let go of the keyboard until it unlocks.
pub(super) fn observe_session_lock(driver: Driver) {
    gio::bus_get(
        gio::BusType::Session,
        gio::Cancellable::NONE,
        move |connection| {
            let Ok(connection) = connection else {
                return;
            };
            for service in ["org.freedesktop.ScreenSaver", "org.gnome.ScreenSaver"] {
                let driver = driver.clone();
                let subscription = connection.subscribe_to_signal(
                    Some(service),
                    Some(service),
                    Some("ActiveChanged"),
                    None,
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |signal| {
                        let locked = signal.parameters.get::<(bool,)>() == Some((true,));
                        driver
                            .input
                            .screen_locked
                            .store(locked, std::sync::atomic::Ordering::Relaxed);
                        if locked && let Some(menu) = driver.input.desktop_menu.current() {
                            driver.close_menu(menu.id);
                        }
                    },
                );
                LOCK_SUBSCRIPTIONS
                    .with_borrow_mut(|subscriptions| subscriptions.push(subscription));
            }
        },
    );
}

pub(super) fn menu_window<R: tauri::Runtime>(overlay: &tauri::WebviewWindow<R>) -> Option<usize> {
    // The menu has no X11 window until GTK realizes it, which otherwise happens
    // on the first show. Capture starts before that.
    gtk::prelude::WidgetExt::realize(&overlay.gtk_window().ok()?);
    match overlay.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as usize),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get() as usize),
        _ => None,
    }
}

pub(super) fn capture_menu<R: tauri::Runtime>(
    input: &NativeInput,
    app: tauri::AppHandle<R>,
    window: usize,
    open: impl FnOnce(Option<u64>) + Send + 'static,
) {
    let native = input.clone();
    let id = input.request_desktop_menu(
        window,
        Box::new(move |capture| {
            let _ = app.run_on_main_thread(move || {
                // A menu dismissed or replaced on the way here must not take focus.
                if capture.is_some() || (native.menu_is_open() && !native.has_desktop_menu()) {
                    open(capture);
                }
            });
        }),
    );
    // The capture thread may have stopped before it could see this menu.
    if !input.capability().available {
        input.desktop_menu.reject(id);
    }
}

const KEYS: &[(u32, Code)] = &[
    (0xff09, Code::Tab),
    (0x20, Code::Space),
    (0xffec, Code::MetaRight),
    (0xffea, Code::AltRight),
    (0xfe03, Code::AltRight),
    (0xffe4, Code::ControlRight),
    (0xff67, Code::ContextMenu),
    (0xffe5, Code::CapsLock),
    (0xff63, Code::Insert),
    (0xff13, Code::Pause),
    (0xff14, Code::ScrollLock),
    (0xffbe, Code::F1),
    (0xffbf, Code::F2),
    (0xffc0, Code::F3),
    (0xffc1, Code::F4),
    (0xffc2, Code::F5),
    (0xffc3, Code::F6),
    (0xffc4, Code::F7),
    (0xffc5, Code::F8),
    (0xffc6, Code::F9),
    (0xffc7, Code::F10),
    (0xffc8, Code::F11),
    (0xffc9, Code::F12),
    (0xffca, Code::F13),
    (0xffcb, Code::F14),
    (0xffcc, Code::F15),
    (0xffcd, Code::F16),
    (0xffce, Code::F17),
    (0xffcf, Code::F18),
    (0xffd0, Code::F19),
    (0xffd1, Code::F20),
    (0xffd2, Code::F21),
    (0xffd3, Code::F22),
    (0xffd4, Code::F23),
    (0xffd5, Code::F24),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edge {
    key: u8,
    down: bool,
}

impl Edge {
    fn physical(event: &Event) -> Option<Self> {
        let (key, down) = match event {
            Event::KeyPress(key) => (key, true),
            Event::KeyRelease(key) => (key, false),
            _ => return None,
        };
        (key.response_type & 0x80 == 0).then_some(Self {
            key: key.detail,
            down,
        })
    }
}

#[derive(Default)]
struct EventQueue {
    pending: VecDeque<(Event, u64)>,
    resets: Vec<(u64, Edge)>,
}

impl EventQueue {
    fn next(&mut self, connection: &RustConnection) -> Result<Option<(Event, u64)>> {
        if let Some(event) = self.pending.pop_front() {
            return Ok(Some(event));
        }
        Ok(connection.poll_for_event_with_sequence()?)
    }

    fn reset_event(&mut self, sequence: u64, edge: Edge) -> bool {
        self.resets.retain(|(earlier, _)| *earlier >= sequence);
        if let Some(index) = self
            .resets
            .iter()
            .position(|reset| *reset == (sequence, edge))
        {
            self.resets.swap_remove(index);
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
struct BufferedKeys {
    edges: Vec<Edge>,
    states: BTreeMap<u8, (bool, bool)>,
}

impl BufferedKeys {
    fn record(&mut self, edge: Edge) {
        self.states
            .entry(edge.key)
            .or_insert((!edge.down, edge.down))
            .1 = edge.down;
        self.edges.push(edge);
    }

    fn rewinds(&mut self) -> impl Iterator<Item = Edge> + '_ {
        self.states
            .iter_mut()
            .filter_map(|(&key, (before, actual))| {
                if before == actual {
                    return None;
                }
                *actual = *before;
                Some(Edge { key, down: *before })
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct XkbLockState {
    mods: u8,
    group: u8,
}

impl XkbLockState {
    fn from_event_state(state: KeyButMask, lock_mask: u8, group: u8) -> Self {
        Self {
            mods: (u16::from(state) as u8) & lock_mask,
            group,
        }
    }
}

fn is_down(keys: &[u8; 32], key: u8) -> bool {
    keys[usize::from(key / 8)] & (1 << (key % 8)) != 0
}

fn holds_a_modifier(modifier_masks: &BTreeMap<u8, u16>, lock_mask: u8, key: u8) -> bool {
    modifier_masks
        .get(&key)
        .is_some_and(|mask| mask & !u16::from(lock_mask) != 0)
}

fn has_other_key_down(keys: &[u8; 32], key: u8, counts: impl Fn(u8) -> bool) -> bool {
    (0..=u8::MAX).any(|other| {
        other != key && keys[usize::from(other / 8)] & (1 << (other % 8)) != 0 && counts(other)
    })
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_keyval_to_unicode(keyval: u32) -> u32;
}

fn keysym(map: &KeySymMap, types: &[KeyType], state: u16) -> Option<u32> {
    let groups = usize::from(map.group_info & 0x0f);
    if groups == 0 {
        return None;
    }
    let mut group = usize::from((state >> 13) & 0x03);
    if group >= groups {
        group = match map.group_info & 0xc0 {
            0x40 => groups - 1,
            0x80 => usize::from((map.group_info >> 4) & 0x03),
            _ => group % groups,
        };
    }
    let key_type = types.get(usize::from(*map.kt_index.get(group)?))?;
    let mods = state & !u16::from(ModMask::LOCK) & u16::from(key_type.mods_mask);
    let level = key_type
        .map
        .iter()
        .find(|entry| entry.active && u16::from(entry.mods_mask) == mods)
        .map_or(0, |entry| usize::from(entry.level));
    map.syms
        .get(group * usize::from(map.width) + level)
        .copied()
}

fn latin_letter(symbols: &[u32], keycode: u8) -> Option<char> {
    let typed = symbols
        .iter()
        .filter_map(|&symbol| char::from_u32(symbol))
        .find(char::is_ascii_alphabetic);
    typed
        .or_else(|| {
            let (_, place) = PLACES.iter().find(|(place, _)| *place == keycode)?;
            place.strip_prefix("Key")?.chars().next()
        })
        .map(|letter| letter.to_ascii_uppercase())
}

fn keysym_char(symbol: u32) -> Option<char> {
    char::from_u32(unsafe { gdk_keyval_to_unicode(symbol) }).filter(|c| !c.is_control())
}

fn numpad_key(symbol: u32) -> Option<String> {
    Some(
        match symbol {
            0xffb0..=0xffb9 => return Some(format!("Numpad{}", symbol - 0xffb0)),
            0xff9e => "Numpad0",
            0xff9c => "Numpad1",
            0xff99 => "Numpad2",
            0xff9b => "Numpad3",
            0xff96 => "Numpad4",
            0xff9d => "Numpad5",
            0xff98 => "Numpad6",
            0xff95 => "Numpad7",
            0xff97 => "Numpad8",
            0xff9a => "Numpad9",
            0xff9f | 0xffac | 0xffae => "NumpadDecimal",
            0xffab => "NumpadAdd",
            0xffad => "NumpadSubtract",
            0xffaa => "NumpadMultiply",
            0xffaf => "NumpadDivide",
            0xff8d => "NumpadEnter",
            0xffbd => "NumpadEqual",
            _ => return None,
        }
        .into(),
    )
}

fn named_menu_key(symbol: u32) -> Option<String> {
    Some(
        match symbol {
            0xffbe..=0xffd5 => return Some(format!("F{}", symbol - 0xffbd)),
            0xff08 => "Backspace",
            0xff09 => "Tab",
            0xfe20 => "Shift+Tab",
            0xff0d => "Enter",
            0xff1b => "Escape",
            0x20 => "Space",
            0xff50 => "Home",
            0xff51 => "ArrowLeft",
            0xff52 => "ArrowUp",
            0xff53 => "ArrowRight",
            0xff54 => "ArrowDown",
            0xff55 => "PageUp",
            0xff56 => "PageDown",
            0xff57 => "End",
            0xff63 => "Insert",
            0xffff => "Delete",
            _ => return None,
        }
        .into(),
    )
}

struct Keyboard {
    connection: RustConnection,
    root: Window,
    keys: BTreeMap<u8, Code>,
    names: BTreeMap<[u8; 4], u8>,
    symbols: BTreeMap<u8, KeySymMap>,
    types: Vec<KeyType>,
    modifier_masks: BTreeMap<u8, u16>,
    locks: Vec<ModMask>,
    lock_mask: u8,
    /// The locked layout as of the last event read. Events caught by a grab
    /// don't say which layout is on.
    group: u8,
    /// Keys pressed through XTEST and not released there yet.
    replayed: RefCell<BTreeSet<u8>>,
}

impl Keyboard {
    fn new() -> Result<Self> {
        let (connection, screen) = x11rb::connect(None)?;
        connection.xtest_get_version(2, 2)?.reply()?;
        if !enable_detectable_repeat(&connection)? {
            return Err("The X server lacks detectable keyboard repeat.".into());
        }
        watch_keymap(
            &connection,
            EventType::MAP_NOTIFY | EventType::NEW_KEYBOARD_NOTIFY,
        )?;
        watch_layout(&connection)?;
        let root = connection.setup().roots[screen].root;
        let mut keyboard = Self {
            connection,
            root,
            keys: BTreeMap::new(),
            names: BTreeMap::new(),
            symbols: BTreeMap::new(),
            types: Vec::new(),
            modifier_masks: BTreeMap::new(),
            locks: Vec::new(),
            lock_mask: 0,
            group: 0,
            replayed: RefCell::default(),
        };
        keyboard.read_mapping()?;
        Ok(keyboard)
    }

    fn read_mapping(&mut self) -> Result<()> {
        let conn = &self.connection;
        let keyboard = conn
            .xkb_get_map(
                u16::from(ID::USE_CORE_KBD),
                MapPart::KEY_TYPES | MapPart::KEY_SYMS,
                MapPart::default(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                Default::default(),
                0,
                0,
                0,
                0,
                0,
                0,
            )?
            .reply()?;
        let modifiers = conn.get_modifier_mapping()?.reply()?;
        let names = conn
            .xkb_get_names(u16::from(ID::USE_CORE_KBD), NameDetail::KEY_NAMES)?
            .reply()?;
        let state = conn.xkb_get_state(u16::from(ID::USE_CORE_KBD))?.reply()?;
        self.group = u8::from(state.locked_group);
        self.names = (names.first_key..=names.max_key_code)
            .zip(names.value_list.key_names.unwrap_or_default())
            .map(|(key, name)| (name.name, key))
            .collect();
        self.types = keyboard.map.types_rtrn.unwrap_or_default();
        self.symbols = (keyboard.first_key_sym..=keyboard.max_key_code)
            .zip(keyboard.map.syms_rtrn.unwrap_or_default())
            .collect();
        let mut lock_keys = Vec::new();
        self.keys.clear();
        let sided = [
            (b"RWIN", Code::MetaRight),
            (b"RALT", Code::AltRight),
            (b"RCTL", Code::ControlRight),
        ];
        for (&keycode, map) in &self.symbols {
            let symbols = &map.syms;
            if let Some((_, code)) = KEYS.iter().find(|(sym, code)| {
                symbols.contains(sym)
                    && !sided.iter().any(|(name, sided_code)| {
                        code == sided_code && self.names.contains_key(*name)
                    })
            }) {
                self.keys.insert(keycode, *code);
            }
            if symbols
                .iter()
                .any(|sym| matches!(*sym, 0xffe5 | 0xffe6 | 0xff7f | 0xff14))
            {
                lock_keys.push(keycode);
            }
        }
        for (name, code) in sided {
            if let Some(&keycode) = self.names.get(name) {
                self.keys.insert(keycode, code);
            }
        }
        let mut locks = vec![0_u16];
        let mut lock_mask = 0_u8;
        let stride = modifiers.keycodes.len() / 8;
        self.modifier_masks.clear();
        if stride > 0 {
            for (index, keycodes) in modifiers.keycodes.chunks_exact(stride).enumerate() {
                let bit = 1_u16 << index;
                for &keycode in keycodes.iter().filter(|keycode| **keycode != 0) {
                    *self.modifier_masks.entry(keycode).or_default() |= bit;
                }
                if keycodes.iter().any(|keycode| lock_keys.contains(keycode)) {
                    lock_mask |= bit as u8;
                    locks.extend(locks.clone().into_iter().map(|mask| mask | bit));
                }
            }
        }
        self.locks = locks.into_iter().map(ModMask::from).collect();
        self.lock_mask = lock_mask;
        Ok(())
    }

    fn locks_at(&self, event: KeyPressEvent) -> XkbLockState {
        XkbLockState::from_event_state(event.state, self.lock_mask, self.group)
    }

    fn state_with_layout(&self, event: KeyPressEvent) -> u16 {
        const LAYOUT: u16 = 0x6000;
        let state = u16::from(event.state);
        if state & LAYOUT == 0 {
            state | u16::from(self.group & 3) << 13
        } else {
            state
        }
    }

    fn state_without(&self, trigger: u8, state: KeyButMask) -> KeyButMask {
        let trigger_mods = self.modifier_masks.get(&trigger).copied().unwrap_or(0);
        KeyButMask::from(u16::from(state) & !(trigger_mods & !u16::from(self.lock_mask)))
    }

    fn typed(&self, event: KeyPressEvent, trigger: u8) -> Option<char> {
        let state = self.state_with_layout(event);
        let state = u16::from(self.state_without(trigger, KeyButMask::from(state)));
        let symbol = keysym(self.symbols.get(&event.detail)?, &self.types, state)?;
        self.character(symbol, state)
    }

    fn character(&self, symbol: u32, state: u16) -> Option<char> {
        let group = usize::from((state >> 13) & 0x03);
        keysym_char(symbol).or_else(|| {
            accent_key(symbol, |quote| {
                self.symbols.values().any(|map| {
                    let groups = usize::from(map.group_info & 0x0f).max(1);
                    map.syms
                        .chunks(usize::from(map.width).max(1))
                        .nth(group % groups)
                        .is_some_and(|levels| levels.iter().take(2).any(|typed| *typed == quote))
                })
            })
        })
    }

    fn kind(&self, key: u8) -> KeyKind {
        match self.modifier_masks.get(&key) {
            Some(mask) if mask & u16::from(ModMask::SHIFT) != 0 => KeyKind::Shift,
            Some(_) => KeyKind::Modifier,
            None => KeyKind::Key,
        }
    }

    fn has_symbol(&self, key: u8, symbols: [u32; 2]) -> bool {
        self.symbols
            .get(&key)
            .is_some_and(|map| map.syms.iter().any(|symbol| symbols.contains(symbol)))
    }

    fn shortcut_edges(&self, shortcut: Edge, edges: Vec<Edge>) -> Vec<Edge> {
        let any_key = self.has_symbol(shortcut.key, SUPER);
        let holder = if any_key { SUPER } else { ALT };
        shortcut_edges(
            edges,
            |key| self.has_symbol(key, holder),
            |key| any_key || key == shortcut.key,
            |key| self.modifier_masks.contains_key(&key),
        )
    }

    fn is_desktop_shortcut(&self, event: KeyPressEvent) -> bool {
        if self.has_symbol(event.detail, SUPER) {
            return true;
        }
        self.has_symbol(event.detail, [0xff09, 0xfe20])
            && ALT.into_iter().any(|symbol| {
                self.key_for_symbol(symbol)
                    .and_then(|key| self.modifier_masks.get(&key))
                    .is_some_and(|mask| u16::from(event.state) & mask != 0)
            })
    }

    fn menu_key(&self, event: KeyPressEvent) -> Option<(String, bool)> {
        let map = self.symbols.get(&event.detail)?;
        if let Some(key) = map.syms.iter().find_map(|&symbol| numpad_key(symbol)) {
            return Some((key, false));
        }
        let state = self.state_with_layout(event) & !u16::from(ModMask::LOCK);
        let symbol = keysym(map, &self.types, state)?;
        if let Some(key) = named_menu_key(symbol) {
            return Some((key, false));
        }
        let key = self.character(symbol, state)?;
        Some((key.to_string(), accent(symbol).is_some()))
    }

    fn restore_xkb_state(&self, state: XkbLockState) -> Result<()> {
        let group = match state.group {
            1 => Group::M2,
            2 => Group::M3,
            3 => Group::M4,
            _ => Group::M1,
        };
        self.connection
            .xkb_latch_lock_state(
                u16::from(ID::USE_CORE_KBD),
                ModMask::from(0xff_u16),
                ModMask::from(u16::from(state.mods)),
                true,
                group,
                ModMask::default(),
                false,
                0,
            )?
            .check()?;
        Ok(())
    }

    fn codes(&self, keys: &[u8]) -> Vec<Code> {
        let mut codes = Vec::new();
        for code in keys.iter().map(|key| self.keys[key]) {
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
        codes
    }

    fn grab(&self, key: u8) -> Result<()> {
        for &modifiers in &self.locks {
            let result = self
                .connection
                .grab_key(
                    false,
                    self.root,
                    modifiers,
                    key,
                    GrabMode::ASYNC,
                    GrabMode::SYNC,
                )?
                .check();
            if let Err(error) = result {
                self.ungrab(key)?;
                return Err(error.into());
            }
        }
        Ok(())
    }

    fn ungrab(&self, key: u8) -> Result<()> {
        for &modifiers in &self.locks {
            self.connection
                .ungrab_key(key, self.root, modifiers)?
                .check()?;
        }
        Ok(())
    }

    fn fake(&self, key: u8, down: bool) -> Result<u64> {
        let kind = if down {
            KEY_PRESS_EVENT
        } else {
            KEY_RELEASE_EVENT
        };
        let cookie =
            self.connection
                .xtest_fake_input(kind, key, CURRENT_TIME, self.root, 0, 0, 0)?;
        let sequence = cookie.sequence_number();
        cookie.check()?;
        let mut replayed = self.replayed.borrow_mut();
        if down {
            replayed.insert(key);
        } else {
            replayed.remove(&key);
        }
        Ok(sequence)
    }

    /// XTEST presses keys on a keyboard of its own. When the user lets go of a
    /// replayed key on theirs, it stays down on that one until released there too.
    fn release_replayed(&self) -> Result<()> {
        if self.replayed.borrow().is_empty() || self.replayed_up()?.is_empty() {
            return Ok(());
        }
        with_server_held(self, || {
            for key in self.replayed_up()? {
                self.fake(key, false)?;
            }
            Ok(())
        })
    }

    fn replayed_up(&self) -> Result<Vec<u8>> {
        let keys = self.connection.query_keymap()?.reply()?.keys;
        let replayed = self.replayed.borrow();
        Ok(replayed
            .iter()
            .copied()
            .filter(|&key| !is_down(&keys, key))
            .collect())
    }

    fn other_keys_down(&self, key: u8) -> Result<bool> {
        let keys = self.connection.query_keymap()?.reply()?.keys;
        let right_modifier = self
            .keys
            .get(&key)
            .is_some_and(|code| RIGHT_MODIFIERS.contains(code));
        Ok(has_other_key_down(&keys, key, |other| {
            !right_modifier || holds_a_modifier(&self.modifier_masks, self.lock_mask, other)
        }))
    }

    fn take_keyboard(&self, time: u32) -> Result<()> {
        self.take_keyboard_on(self.root, time)
    }

    fn grab_keyboard_on(&self, window: Window, time: u32) -> Result<GrabStatus> {
        Ok(self
            .connection
            .grab_keyboard(false, window, time, GrabMode::ASYNC, GrabMode::ASYNC)?
            .reply()?
            .status)
    }

    fn take_keyboard_on(&self, window: Window, time: u32) -> Result<()> {
        let status = self.grab_keyboard_on(window, time)?;
        if status != GrabStatus::SUCCESS {
            return Err("Could not transfer the X11 keyboard grab.".into());
        }
        Ok(())
    }

    fn take_keyboard_sync(&self, time: u32) -> Result<()> {
        let status = self
            .connection
            .grab_keyboard(false, self.root, time, GrabMode::ASYNC, GrabMode::SYNC)?
            .reply()?
            .status;
        if status != GrabStatus::SUCCESS {
            return Err("Could not hold the X11 synchronous keyboard grab.".into());
        }
        Ok(())
    }

    fn drain_and_replay(
        &self,
        muted: &[u8],
        initial_state: XkbLockState,
        mut buffered: BufferedKeys,
        queue: &mut EventQueue,
    ) -> Result<()> {
        let edges = self.drain_grabbed(muted, None, &mut buffered, queue)?;
        self.restore_xkb_state(initial_state)?;
        for edge in edges {
            self.fake(edge.key, edge.down)?;
        }
        Ok(())
    }

    fn drain_grabbed(
        &self,
        muted: &[u8],
        skip_rewind: Option<u8>,
        buffered: &mut BufferedKeys,
        queue: &mut EventQueue,
    ) -> Result<Vec<Edge>> {
        let conn = &self.connection;
        loop {
            self.collect_grabbed(muted, queue, buffered)?;
            let mut rewound = false;
            for edge in buffered
                .rewinds()
                .filter(|edge| skip_rewind != Some(edge.key))
            {
                queue.resets.push((self.fake(edge.key, edge.down)?, edge));
                rewound = true;
            }
            if rewound {
                continue;
            }
            conn.ungrab_keyboard(CURRENT_TIME)?.check()?;
            if !self.collect_grabbed(muted, queue, buffered)? {
                break;
            }
            self.take_keyboard(CURRENT_TIME)?;
        }
        Ok(std::mem::take(&mut buffered.edges))
    }

    fn finish_shortcut(
        &self,
        grabbed: &[u8],
        muted: &[u8],
        initial_state: XkbLockState,
        shortcut: Edge,
        queue: &mut EventQueue,
    ) -> Result<()> {
        self.with_leader_keys_released(grabbed, || {
            for &key in muted {
                self.fake(key, false)?;
            }
            let mut buffered = BufferedKeys::default();
            buffered.record(shortcut);
            let edges = self.drain_grabbed(muted, None, &mut buffered, queue)?;
            self.restore_xkb_state(initial_state)?;
            for edge in self.shortcut_edges(shortcut, edges) {
                self.fake(edge.key, edge.down)?;
            }
            Ok(())
        })
    }

    fn finish_hold(
        &self,
        grabbed: &[u8],
        muted: &[u8],
        initial_state: XkbLockState,
        unrelated: Vec<Edge>,
        queue: &mut EventQueue,
    ) -> Result<()> {
        self.with_leader_keys_released(grabbed, || {
            for &key in muted {
                self.fake(key, false)?;
            }
            let mut buffered = BufferedKeys::default();
            for edge in unrelated {
                buffered.record(edge);
            }
            self.drain_and_replay(muted, initial_state, buffered, queue)
        })
    }

    fn collect_grabbed(
        &self,
        muted: &[u8],
        queue: &mut EventQueue,
        buffered: &mut BufferedKeys,
    ) -> Result<bool> {
        let mut added = false;
        while let Some((event, sequence)) = self.connection.poll_for_event_with_sequence()? {
            if let Some(edge) = Edge::physical(&event) {
                if !muted.contains(&edge.key) && !queue.reset_event(sequence, edge) {
                    buffered.record(edge);
                    added = true;
                }
            } else {
                queue.pending.push_back((event, sequence));
            }
        }
        Ok(added)
    }

    fn replay(
        &self,
        grabbed: &[u8],
        original: u8,
        initial_state: XkbLockState,
        after: Vec<Edge>,
        queue: &mut EventQueue,
    ) -> Result<()> {
        self.with_leader_keys_released(grabbed, || {
            let mut buffered = BufferedKeys::default();
            buffered.record(Edge {
                key: original,
                down: true,
            });
            for edge in after {
                buffered.record(edge);
            }
            self.drain_and_replay(&[], initial_state, buffered, queue)
        })
    }

    /// Holds the X server and lets go of the Leader keys while `work` replays
    /// keys, then takes them back.
    fn with_leader_keys_released<T>(
        &self,
        grabbed: &[u8],
        work: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        with_server_held(self, || with_keys_released(self, grabbed, None, work))
    }
}

/// The X calls around a step that lets go of the grabbed keys, so the order can
/// be checked without an X server.
trait KeyRelease {
    fn hold_server(&self) -> Result<()>;
    fn free_server(&self) -> Result<()>;
    fn release_key(&self, key: u8) -> Result<()>;
    fn retake_key(&self, key: u8) -> Result<()>;
    fn release_hyper(&self, key: u8) -> Result<()>;
    fn retake_hyper(&self, key: u8) -> Result<()>;
    fn take_keyboard_now(&self) -> Result<()>;
    fn lift_key(&self, key: u8) -> Result<()>;
    fn restore_locks(&self, state: XkbLockState) -> Result<()>;
    fn drop_keyboard(&self) -> Result<()>;
}

impl KeyRelease for Keyboard {
    fn hold_server(&self) -> Result<()> {
        self.connection.grab_server()?.check()?;
        Ok(())
    }

    fn free_server(&self) -> Result<()> {
        self.connection.ungrab_server()?.check()?;
        Ok(())
    }

    fn release_key(&self, key: u8) -> Result<()> {
        self.ungrab(key)
    }

    fn retake_key(&self, key: u8) -> Result<()> {
        self.grab(key)
    }

    fn release_hyper(&self, key: u8) -> Result<()> {
        self.ungrab_hyper(key)
    }

    fn retake_hyper(&self, key: u8) -> Result<()> {
        self.grab_hyper(key)
    }

    fn take_keyboard_now(&self) -> Result<()> {
        self.take_keyboard(CURRENT_TIME)
    }

    fn lift_key(&self, key: u8) -> Result<()> {
        self.fake(key, false).map(|_| ())
    }

    fn restore_locks(&self, state: XkbLockState) -> Result<()> {
        self.restore_xkb_state(state)
    }

    fn drop_keyboard(&self) -> Result<()> {
        self.connection.ungrab_keyboard(CURRENT_TIME)?.check()?;
        Ok(())
    }
}

/// Runs `work` with the X server held, and lets the server go even when it
/// fails.
fn with_server_held<T>(x: &impl KeyRelease, work: impl FnOnce() -> Result<T>) -> Result<T> {
    x.hold_server()?;
    let result = work();
    x.free_server()?;
    result
}

/// Lets go of the grabbed keys, then of the Hyper key when one is given, takes
/// the keyboard and runs `work`. It then grabs the Hyper key, when given, and
/// the grabbed keys back. A failure stops here, leaving the keys released for
/// the caller to clean up.
fn with_keys_released<T>(
    x: &impl KeyRelease,
    grabbed: &[u8],
    hyper: Option<u8>,
    work: impl FnOnce() -> Result<T>,
) -> Result<T> {
    for &key in grabbed {
        x.release_key(key)?;
    }
    if let Some(key) = hyper {
        x.release_hyper(key)?;
    }
    x.take_keyboard_now()?;
    let value = work()?;
    if let Some(key) = hyper {
        x.retake_hyper(key)?;
    }
    for &key in grabbed {
        x.retake_key(key)?;
    }
    Ok(value)
}

/// The Hyper replay's frame: holds the X server, lets go of the grabbed keys
/// and the Hyper key while `work` replays, and hands its result to `done`
/// once the keys are back. When any of it fails, `recover_hyper` lifts the
/// Hyper key with the locks `locks` reads after `work`, before the server is
/// freed.
fn with_hyper_released<S, T>(
    x: &impl KeyRelease,
    grabbed: &[u8],
    source: u8,
    capture: &mut S,
    locks: impl FnOnce(&S) -> XkbLockState,
    work: impl FnOnce(&mut S) -> Result<T>,
    done: impl FnOnce(T),
) -> Result<()> {
    with_server_held(x, || {
        let result = with_keys_released(x, grabbed, Some(source), || work(capture)).map(done);
        if result.is_err() {
            recover_hyper(x, source, locks(capture));
        }
        result
    })
}

/// After a failed Hyper replay, lets go of the Hyper key and lifts it, so
/// neither it nor the modifiers it stands for stay down.
fn recover_hyper(x: &impl KeyRelease, source: u8, locks: XkbLockState) {
    let _ = x.release_hyper(source);
    if x.take_keyboard_now().is_ok() {
        let _ = x.lift_key(source);
        let _ = x.restore_locks(locks);
    }
    let _ = x.drop_keyboard();
}

const SUPER: [u32; 2] = [0xffeb, 0xffec];
const ALT: [u32; 2] = [0xffe9, 0xffea];

/// Keeps the desktop shortcut out of keys queued while the menu had the
/// keyboard. A key pressed after its holder (Alt or Super) is up is text meant
/// for the menu. A release with no press here belongs to a key held earlier.
fn shortcut_edges(
    edges: Vec<Edge>,
    is_holder: impl Fn(u8) -> bool,
    completes: impl Fn(u8) -> bool,
    is_modifier: impl Fn(u8) -> bool,
) -> Vec<Edge> {
    let mut held = true;
    let mut dropped = BTreeSet::new();
    let kept = edges
        .into_iter()
        .filter(|edge| {
            if is_holder(edge.key) {
                held = edge.down;
                return true;
            }
            if !edge.down {
                return !dropped.remove(&edge.key);
            }
            let keep = is_modifier(edge.key) || (held && completes(edge.key));
            if !keep {
                dropped.insert(edge.key);
            }
            keep
        })
        .collect();
    release_holder_while_shortcut_is_down(kept, is_holder, |key| {
        completes(key) && !is_modifier(key)
    })
}

fn release_holder_while_shortcut_is_down(
    edges: Vec<Edge>,
    is_holder: impl Fn(u8) -> bool,
    completes: impl Fn(u8) -> bool,
) -> Vec<Edge> {
    let mut ordered = Vec::with_capacity(edges.len());
    let mut completed = None;
    for edge in edges {
        let holder = is_holder(edge.key);
        if !holder && completes(edge.key) {
            ordered.extend(completed.take());
            if !edge.down {
                completed = Some(edge);
                continue;
            }
        }
        ordered.push(edge);
        if holder && !edge.down {
            ordered.extend(completed.take());
        }
    }
    ordered.extend(completed);
    ordered
}

const X11_HYPER_MODIFIERS: [[u32; 2]; 4] = [
    [0xffe3, 0xffe4],
    [0xffe9, 0xffea],
    [0xffeb, 0xffec],
    [0xffe1, 0xffe2],
];

impl Keyboard {
    fn key_for_symbol(&self, symbol: u32) -> Option<u8> {
        self.symbols
            .iter()
            .find_map(|(&key, map)| map.syms.contains(&symbol).then_some(key))
    }

    fn hyper_key(&self, key: HyperKey) -> Option<u8> {
        let (name, symbol) = match key {
            HyperKey::CapsLock => (b"CAPS", 0xffe5),
            HyperKey::RightCommand => (b"RWIN", 0xffec),
            HyperKey::RightOption => (b"RALT", 0xffea),
            HyperKey::RightControl => (b"RCTL", 0xffe4),
            HyperKey::RightShift => (b"RTSH", 0xffe2),
            HyperKey::LeftCommand => (b"LWIN", 0xffeb),
            HyperKey::LeftOption => (b"LALT", 0xffe9),
            HyperKey::LeftControl => (b"LCTL", 0xffe3),
            HyperKey::LeftShift => (b"LFSH", 0xffe1),
        };
        self.names
            .get(name)
            .copied()
            .or_else(|| self.key_for_symbol(symbol))
    }

    fn grab_hyper(&self, key: u8) -> Result<()> {
        self.connection
            .grab_key(
                false,
                self.root,
                ModMask::ANY,
                key,
                GrabMode::ASYNC,
                GrabMode::SYNC,
            )?
            .check()?;
        Ok(())
    }

    fn ungrab_hyper(&self, key: u8) -> Result<()> {
        self.connection
            .ungrab_key(key, self.root, ModMask::ANY)?
            .check()?;
        Ok(())
    }

    fn hyper_modifiers(&self, include_shift: bool) -> Result<Vec<u8>> {
        let keys = self.connection.query_keymap()?.reply()?.keys;
        let down = |key: u8| is_down(&keys, key);
        let mut modifiers = Vec::new();
        for alternatives in &X11_HYPER_MODIFIERS[..if include_shift { 4 } else { 3 }] {
            let mapped: Vec<_> = alternatives
                .iter()
                .filter_map(|&symbol| self.key_for_symbol(symbol))
                .filter(|key| self.modifier_masks.contains_key(key))
                .collect();
            if !mapped.iter().copied().any(down) {
                modifiers.push(
                    *mapped
                        .first()
                        .ok_or("A Hyper modifier is missing from the X11 keymap.")?,
                );
            }
        }
        Ok(modifiers)
    }

    fn tap(&self, key: u8, modifiers: &[u8]) -> Result<()> {
        let mut pressed = Vec::with_capacity(modifiers.len());
        let result = (|| {
            for &modifier in modifiers {
                self.fake(modifier, true)?;
                pressed.push(modifier);
            }
            self.fake(key, true)?;
            if let Err(error) = self.fake(key, false) {
                let _ = self.fake(key, false);
                return Err(error);
            }
            Ok(())
        })();
        let mut release = Ok(());
        for modifier in pressed.into_iter().rev() {
            if let Err(error) = self.fake(modifier, false) {
                release = Err(error);
            }
        }
        result.and(release)
    }

    fn arm_hyper(&self, time: u32) -> Result<()> {
        self.take_keyboard_sync(time)?;
        self.connection
            .allow_events(Allow::SYNC_KEYBOARD, time)?
            .check()?;
        Ok(())
    }

    fn replay_hyper(
        &self,
        driver: &Driver,
        capture: &mut HyperCapture,
        first: Option<Edge>,
        grabbed: &[u8],
        queue: &mut EventQueue,
    ) -> Result<()> {
        let conn = &self.connection;
        let source = capture.source;
        with_hyper_released(
            self,
            grabbed,
            source,
            capture,
            |capture| capture.locks,
            |capture| {
                let mut buffered = BufferedKeys::default();
                if let Some(edge) = first {
                    buffered.record(edge);
                }
                let modifier_source = self.modifier_masks.contains_key(&capture.source);
                if modifier_source || first.is_none() {
                    let reset = Edge {
                        key: capture.source,
                        down: false,
                    };
                    queue
                        .resets
                        .push((self.fake(reset.key, reset.down)?, reset));
                }
                let edges = self.drain_grabbed(&[], Some(capture.source), &mut buffered, queue)?;
                self.restore_xkb_state(capture.locks)?;
                let mut taps = Vec::new();
                for edge in edges {
                    if let Some(path) =
                        self.dispatch_hyper(driver, capture, edge, first.is_none())?
                    {
                        taps.push(path);
                    }
                }
                if first.is_some() && capture.gate.held {
                    let state = conn.xkb_get_state(u16::from(ID::USE_CORE_KBD))?.reply()?;
                    capture.locks = XkbLockState {
                        mods: u16::from(state.locked_mods) as u8,
                        group: u8::from(state.locked_group),
                    };
                    if modifier_source {
                        self.take_keyboard(CURRENT_TIME)?;
                        let reset = Edge {
                            key: capture.source,
                            down: true,
                        };
                        queue
                            .resets
                            .push((self.fake(reset.key, reset.down)?, reset));
                        self.restore_xkb_state(capture.locks)?;
                    }
                    self.arm_hyper(CURRENT_TIME)?;
                } else {
                    capture.gate.reconcile_held(false);
                }
                Ok(taps)
            },
            |taps| {
                for (path, generation) in taps {
                    driver.open(Some(path), generation);
                }
            },
        )
    }

    fn dispatch_hyper(
        &self,
        driver: &Driver,
        capture: &mut HyperCapture,
        edge: Edge,
        cancelled: bool,
    ) -> Result<Option<(Vec<String>, u64)>> {
        let source = edge.key == capture.source;
        if !edge.down && capture.muted.remove(&edge.key) {
            return Ok(None);
        }
        if !cancelled {
            let (response, generation) = driver.hyper_event(
                &mut capture.gate,
                source,
                edge.down,
                false,
                Some(capture.generation),
            );
            match response {
                HyperResponse::Consume { tap } => {
                    match tap {
                        HyperTap::None => {}
                        HyperTap::OpenLeader(path) => return Ok(Some((path, generation))),
                        HyperTap::SendEscape => {
                            if let Some(key) = self.key_for_symbol(0xff1b) {
                                self.tap(key, &[])?;
                            }
                        }
                        HyperTap::ToggleCapsLock => {
                            if let Some(key) = self.key_for_symbol(0xffe5) {
                                self.tap(key, &[])?;
                            }
                        }
                    }
                    return Ok(None);
                }
                HyperResponse::Chord { include_shift, .. }
                    if edge.down && !self.modifier_masks.contains_key(&edge.key) =>
                {
                    self.tap(edge.key, &self.hyper_modifiers(include_shift)?)?;
                    capture.muted.insert(edge.key);
                    return Ok(None);
                }
                HyperResponse::Chord { .. } | HyperResponse::Pass => {}
            }
        }
        if !source {
            self.fake(edge.key, edge.down)?;
        }
        Ok(None)
    }
}

struct HyperCapture {
    source: u8,
    locks: XkbLockState,
    gate: HyperGate,
    muted: BTreeSet<u8>,
    generation: u64,
    _taken: TakenKeys,
}

fn install_hyper(
    keyboard: &Keyboard,
    runtime: Option<super::HyperRuntime>,
) -> (Option<u8>, Option<String>) {
    let Some(runtime) = runtime else {
        return (None, None);
    };
    if let Err(error) = keyboard.hyper_modifiers(runtime.include_shift) {
        return (None, Some(error.to_string()));
    }
    let Some(key) = keyboard.hyper_key(runtime.key) else {
        return (
            None,
            Some("The Hyper key is missing from the X11 keymap.".into()),
        );
    };
    match keyboard.grab_hyper(key) {
        Ok(()) => (Some(key), None),
        Err(_) => (None, Some("Could not capture the Hyper key. Check for a desktop binding or choose another key.".into())),
    }
}

fn holds_back(gate: &InputGate, kind: KeyKind, down: bool) -> bool {
    let shift = kind == KeyKind::Shift;
    match &gate.pending {
        Some(pending) => (!down && pending.opens_on_tap) || (shift && pending.shifted),
        None => shift && gate.holding.is_some(),
    }
}

fn take_consumed(gate: &mut InputGate, trigger: u8) -> Vec<u8> {
    gate.down.clear();
    gate.holding = None;
    let mut muted = vec![trigger];
    muted.extend(gate.swallowed.drain().filter_map(|key| {
        let key = key as u8;
        (key != trigger).then_some(key)
    }));
    muted
}

fn active_window_property(keyboard: &Keyboard) -> Result<Atom> {
    let conn = &keyboard.connection;
    let property = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
        .reply()?
        .atom;
    conn.change_window_attributes(
        keyboard.root,
        &ChangeWindowAttributesAux::new()
            .event_mask(x11rb::protocol::xproto::EventMask::PROPERTY_CHANGE),
    )?
    .check()?;
    Ok(property)
}

fn remember_active_window(keyboard: &Keyboard, property: Atom) -> Result<()> {
    let value = keyboard
        .connection
        .get_property(false, keyboard.root, property, AtomEnum::WINDOW, 0, 1)?
        .reply()?;
    if let Some(window) = value.value32().and_then(|mut values| values.next()) {
        crate::workspace::remember_leader_window(u64::from(window));
    }
    Ok(())
}

const BUTTONS: u16 = 0x1f00;
const MENU_IDLE: Duration = Duration::from_secs(30);

fn pointer_capture_supported(keyboard: &Keyboard) -> Result<bool> {
    let version = keyboard.connection.xinput_xi_query_version(2, 1)?.reply()?;
    Ok((version.major_version, version.minor_version) >= (2, 1))
}

fn watch_pointer(keyboard: &Keyboard, enabled: bool) -> Result<()> {
    select_pointer_events(
        keyboard,
        if enabled {
            XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_MOTION
        } else {
            XIEventMask::default()
        },
    )
}

fn select_pointer_events(keyboard: &Keyboard, events: XIEventMask) -> Result<()> {
    keyboard
        .connection
        .xinput_xi_select_events(
            keyboard.root,
            &[EventMask {
                deviceid: u16::from(Device::ALL_MASTER),
                mask: vec![events],
            }],
        )?
        .check()?;
    Ok(())
}

fn holds_leader(gate: &InputGate, trigger: u8) -> bool {
    gate.holding
        .as_ref()
        .is_some_and(|holding| holding.key == u32::from(trigger))
}

fn let_go_in_menu(gate: &mut InputGate, key: u8) -> bool {
    let key = u32::from(key);
    gate.swallowed.remove(&key) || gate.holding.take_if(|holding| holding.key == key).is_some()
}

/// Long enough for an app that briefly holds the keyboard, such as a window
/// switcher, to let go. The menu takes focus after this.
const CAPTURE_WAIT: Duration = Duration::from_millis(500);

/// A menu waiting for the keyboard.
struct MenuWait {
    id: u64,
    held: Vec<u8>,
    since: Instant,
}

impl MenuWait {
    fn new(keyboard: &Keyboard, id: u64) -> Result<Self> {
        let keys = keyboard.connection.query_keymap()?.reply()?.keys;
        Ok(Self {
            id,
            held: (0..=255_u8)
                .filter(|key| is_down(&keys, *key) && !keyboard.modifier_masks.contains_key(key))
                .collect(),
            since: Instant::now(),
        })
    }

    /// The X server holds the keyboard for a global shortcut until its key is up,
    /// so the wait starts once the keys that were down have been let go.
    fn expired(&mut self, keys: &[u8; 32], now: Instant) -> bool {
        if self.held.iter().any(|&key| is_down(keys, key)) {
            self.since = now;
        }
        now.saturating_duration_since(self.since) >= CAPTURE_WAIT
    }
}

struct MenuGrab {
    menu: Menu,
    pressed: BTreeSet<u8>,
    preheld: BTreeSet<u8>,
    consumed: Vec<u8>,
    locks: XkbLockState,
    activity: Instant,
    _taken: TakenKeys,
}

enum MenuKeyResult {
    Continue,
    Dismiss,
    DesktopShortcut(Edge),
}

fn held_elsewhere(status: GrabStatus) -> bool {
    [GrabStatus::ALREADY_GRABBED, GrabStatus::FROZEN].contains(&status)
}

struct TakenKeys(std::sync::Arc<X11Keys>);

impl TakenKeys {
    fn new(keys: &std::sync::Arc<X11Keys>) -> Self {
        keys.set(true);
        Self(keys.clone())
    }
}

impl Drop for TakenKeys {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

impl MenuGrab {
    fn start(keyboard: &Keyboard, driver: &Driver, mut menu: Menu) -> Result<Option<Self>> {
        let conn = &keyboard.connection;
        let foreground = conn.get_input_focus()?.reply()?.focus as usize;
        // A grab on any other window sends the app a FocusOut, so it would stop
        // drawing its caret and close its menus.
        let on_app = (foreground > 1)
            .then(|| keyboard.grab_keyboard_on(foreground as Window, CURRENT_TIME))
            .and_then(Result::ok);
        if on_app.is_some_and(held_elsewhere) {
            return Ok(None);
        }
        if on_app != Some(GrabStatus::SUCCESS) && keyboard.take_keyboard(CURRENT_TIME).is_err() {
            // The menu stays pending and the next pass tries again.
            return Ok(None);
        }
        if watch_pointer(keyboard, true).is_err() {
            conn.ungrab_keyboard(CURRENT_TIME)?.check()?;
            driver.input.desktop_menu.reject(menu.id);
            return Ok(None);
        }
        let keys = conn.query_keymap()?.reply()?.keys;
        let preheld = (0..=255_u8).filter(|&key| is_down(&keys, key)).collect();
        let state = conn.xkb_get_state(u16::from(ID::USE_CORE_KBD))?.reply()?;
        let taken = TakenKeys::new(&driver.input.x11_menu_keys);
        if !driver.input.desktop_menu.activate(menu.id, foreground) {
            conn.ungrab_keyboard(CURRENT_TIME)?.check()?;
            watch_pointer(keyboard, false)?;
            return Ok(None);
        }
        menu.capture = Capture::Active { foreground };
        Ok(Some(Self {
            menu,
            pressed: BTreeSet::new(),
            preheld,
            consumed: Vec::new(),
            locks: XkbLockState {
                mods: u16::from(state.locked_mods) as u8,
                group: u8::from(state.locked_group),
            },
            activity: Instant::now(),
            _taken: taken,
        }))
    }

    fn key(
        &mut self,
        keyboard: &Keyboard,
        driver: &Driver,
        event: KeyPressEvent,
        down: bool,
    ) -> MenuKeyResult {
        if event.response_type & 0x80 != 0 {
            return MenuKeyResult::Continue;
        }
        self.activity = Instant::now();
        if !down {
            self.pressed.remove(&event.detail);
            if self.preheld.remove(&event.detail)
                && let Capture::Active { foreground } = self.menu.capture
                && foreground > 1
            {
                let _ = keyboard.connection.send_event(
                    true,
                    foreground as Window,
                    x11rb::protocol::xproto::EventMask::KEY_RELEASE,
                    KeyPressEvent {
                        event: foreground as Window,
                        child: 0,
                        ..event
                    },
                );
            }
            return MenuKeyResult::Continue;
        }
        if self.preheld.contains(&event.detail) || !self.pressed.insert(event.detail) {
            return MenuKeyResult::Continue;
        }
        if keyboard.is_desktop_shortcut(event) {
            return MenuKeyResult::DesktopShortcut(Edge {
                key: event.detail,
                down,
            });
        }
        match keyboard.menu_key(event) {
            Some((key, _)) if key == "Escape" => MenuKeyResult::Dismiss,
            Some((key, accent)) => {
                let latin = keyboard
                    .symbols
                    .get(&event.detail)
                    .and_then(|map| latin_letter(&map.syms, event.detail));
                (driver.menu_input)(self.menu.id, MenuInput::Key { key, latin, accent });
                MenuKeyResult::Continue
            }
            None => MenuKeyResult::Continue,
        }
    }

    fn pointer_is_inside(&self, keyboard: &Keyboard) -> Result<bool> {
        let conn = &keyboard.connection;
        let overlay = self.menu.window as Window;
        let pointer = conn.query_pointer(keyboard.root)?.reply()?;
        if !pointer.same_screen {
            return Ok(false);
        }
        let geometry = conn.get_geometry(overlay)?.reply()?;
        let relative = conn
            .translate_coordinates(keyboard.root, overlay, pointer.root_x, pointer.root_y)?
            .reply()?;
        Ok(
            conn.get_window_attributes(overlay)?.reply()?.map_state == MapState::VIEWABLE
                && relative.dst_x >= 0
                && relative.dst_y >= 0
                && (relative.dst_x as u16) < geometry.width
                && (relative.dst_y as u16) < geometry.height,
        )
    }

    fn expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.activity) >= MENU_IDLE
    }

    fn focus_changed(&self, keyboard: &Keyboard) -> Result<bool> {
        let Capture::Active { foreground } = self.menu.capture else {
            return Ok(true);
        };
        Ok(keyboard.connection.get_input_focus()?.reply()?.focus as usize != foreground)
    }

    fn end_hold(mut self, gate: &mut InputGate, original: &mut Option<(u8, XkbLockState)>) -> Self {
        self.consumed = match original.take() {
            Some((leader, _)) => take_consumed(gate, leader),
            None => gate.swallowed.drain().map(|key| key as u8).collect(),
        };
        self
    }

    fn keep_hold(
        self,
        keyboard: &Keyboard,
        gate: &mut InputGate,
        original: &mut Option<(u8, XkbLockState)>,
    ) -> Result<Option<Self>> {
        let conn = &keyboard.connection;
        let keys = conn.query_keymap()?.reply()?.keys;
        let Some((_, locks)) = original
            .as_mut()
            .filter(|(leader, _)| holds_leader(gate, *leader) && is_down(&keys, *leader))
        else {
            return Ok(Some(self.end_hold(gate, original)));
        };
        watch_pointer(keyboard, false)?;
        keyboard.restore_xkb_state(self.locks)?;
        keyboard.take_keyboard_sync(CURRENT_TIME)?;
        conn.allow_events(Allow::SYNC_KEYBOARD, CURRENT_TIME)?
            .check()?;
        *locks = self.locks;
        gate.swallowed
            .extend(self.pressed.iter().copied().map(u32::from));
        Ok(None)
    }

    fn release(
        mut self,
        keyboard: &Keyboard,
        grabbed: &[u8],
        hyper: Option<u8>,
        shell: Option<Edge>,
        queue: &mut EventQueue,
    ) -> Result<()> {
        watch_pointer(keyboard, false)?;
        if let Some(edge) = shell {
            self.pressed
                .retain(|key| *key != edge.key && !keyboard.modifier_masks.contains_key(key));
            self.pressed.extend(self.consumed);
            let muted: Vec<_> = self.pressed.into_iter().collect();
            if let Some(key) = hyper {
                keyboard.ungrab_hyper(key)?;
            }
            let result = keyboard.finish_shortcut(grabbed, &muted, self.locks, edge, queue);
            if let Some(key) = hyper {
                keyboard.grab_hyper(key)?;
            }
            return result;
        }
        self.pressed.extend(self.consumed);
        let conn = &keyboard.connection;
        with_server_held(keyboard, || {
            let mut buffered = BufferedKeys::default();
            keyboard.collect_grabbed(&[], queue, &mut buffered)?;
            for edge in buffered.edges {
                if edge.down {
                    if !self.preheld.contains(&edge.key) {
                        self.pressed.insert(edge.key);
                    }
                } else {
                    self.pressed.remove(&edge.key);
                }
            }
            for key in self.pressed {
                let edge = Edge { key, down: false };
                queue.resets.push((keyboard.fake(key, false)?, edge));
            }
            keyboard.restore_xkb_state(self.locks)?;
            conn.ungrab_keyboard(CURRENT_TIME)?.check()?;
            Ok(())
        })
    }
}

fn run(driver: &Driver) -> Result<()> {
    let mut keyboard = Keyboard::new()?;
    let active = active_window_property(&keyboard).ok();
    if let Some(property) = active {
        let _ = remember_active_window(&keyboard, property);
    }
    let pointer_available = pointer_capture_supported(&keyboard).unwrap_or(false);
    let mut grabbed = Vec::new();
    let mut refused: Vec<u8> = Vec::new();
    let mut retry_at = Instant::now();
    let mut gate = InputGate::default();
    let mut original: Option<(u8, XkbLockState)> = None;
    let mut lifted: Vec<Edge> = Vec::new();
    let mut watching_clicks = false;
    let mut installed_hyper = None;
    let mut installed_runtime = None;
    let mut capture: Option<HyperCapture> = None;
    let mut version = None;
    let mut queue = EventQueue::default();
    let mut menu_grab: Option<MenuGrab> = None;
    let mut menu_wait: Option<MenuWait> = None;
    loop {
        // Input is frozen while a leader or the Hyper key is undecided.
        if original.is_none() && capture.is_none() {
            keyboard.release_replayed()?;
        }
        if watching_clicks && original.is_none() {
            watching_clicks = false;
            if menu_grab.is_none() {
                watch_pointer(&keyboard, false)?;
            }
        }
        let requested = driver.input.desktop_menu.current();
        if menu_grab.as_ref().is_some_and(|grab| {
            !requested.is_some_and(|menu| {
                menu.id == grab.menu.id && matches!(menu.capture, Capture::Active { .. })
            })
        }) && let Some(grab) = menu_grab.take()
            && let Some(grab) = grab.keep_hold(&keyboard, &mut gate, &mut original)?
        {
            grab.release(&keyboard, &grabbed, installed_hyper, None, &mut queue)?;
        }
        if let Some(menu) = requested.filter(|menu| menu.capture == Capture::Pending) {
            if let Some((first, initial_state)) = original.take_if(|(key, _)| {
                !(pointer_available && lifted.is_empty() && holds_leader(&gate, *key))
            }) {
                let muted = take_consumed(&mut gate, first);
                let lifted = std::mem::take(&mut lifted);
                keyboard.finish_hold(&grabbed, &muted, initial_state, lifted, &mut queue)?;
            }
            if let Some(mut capture) = capture.take() {
                keyboard.replay_hyper(driver, &mut capture, None, &grabbed, &mut queue)?;
            }
            if pointer_available {
                menu_grab = MenuGrab::start(&keyboard, driver, menu)?;
                if menu_grab.is_some() {
                    watching_clicks = false;
                } else {
                    if let Some((first, initial_state)) = original.take() {
                        let muted = take_consumed(&mut gate, first);
                        keyboard.finish_hold(
                            &grabbed,
                            &muted,
                            initial_state,
                            Vec::new(),
                            &mut queue,
                        )?;
                    }
                    let mut wait = match menu_wait.take().filter(|wait| wait.id == menu.id) {
                        Some(wait) => wait,
                        None => MenuWait::new(&keyboard, menu.id)?,
                    };
                    let keys = keyboard.connection.query_keymap()?.reply()?.keys;
                    if wait.expired(&keys, Instant::now()) {
                        driver.input.desktop_menu.reject(menu.id);
                    } else {
                        menu_wait = Some(wait);
                    }
                }
            } else {
                driver.input.desktop_menu.reject(menu.id);
            }
        }
        let generation = lock(&driver.input.rules).cancelled;
        if capture
            .as_ref()
            .is_some_and(|capture| capture.generation != generation)
            && let Some(mut capture) = capture.take()
        {
            keyboard.replay_hyper(driver, &mut capture, None, &grabbed, &mut queue)?;
        }
        while let Some((event, sequence)) = queue.next(&keyboard.connection)? {
            let (event, down) = match event {
                Event::XinputRawMotion(_) if menu_grab.is_some() => {
                    if let Some(grab) = &mut menu_grab {
                        grab.activity = Instant::now();
                    }
                    continue;
                }
                Event::XinputRawButtonPress(event) if menu_grab.is_some() => {
                    if let Some(grab) = &mut menu_grab {
                        grab.activity = Instant::now();
                        if !matches!(event.detail, 4..=7)
                            && !grab.pointer_is_inside(&keyboard).unwrap_or(false)
                        {
                            driver.close_menu(grab.menu.id);
                            if let Some(grab) = menu_grab.take()
                                && let Some(grab) =
                                    grab.keep_hold(&keyboard, &mut gate, &mut original)?
                            {
                                grab.release(
                                    &keyboard,
                                    &grabbed,
                                    installed_hyper,
                                    None,
                                    &mut queue,
                                )?;
                            }
                        }
                    }
                    continue;
                }
                Event::XinputRawButtonPress(_) if original.is_some() => {
                    if gate.pointer_used_with_keyboard_held()
                        && let Some((first, initial_state)) = original.take()
                    {
                        let after = std::mem::take(&mut lifted);
                        keyboard.replay(&grabbed, first, initial_state, after, &mut queue)?;
                        gate.down.clear();
                    }
                    continue;
                }
                Event::KeyPress(event) => (event, true),
                Event::KeyRelease(event) => (event, false),
                Event::PropertyNotify(event) if Some(event.atom) == active => {
                    let _ = remember_active_window(&keyboard, event.atom);
                    continue;
                }
                Event::XkbStateNotify(event) => {
                    keyboard.group = u8::from(event.locked_group);
                    continue;
                }
                Event::MappingNotify(_)
                | Event::XkbMapNotify(_)
                | Event::XkbNewKeyboardNotify(_) => {
                    if let Some(mut capture) = capture.take() {
                        keyboard.replay_hyper(driver, &mut capture, None, &grabbed, &mut queue)?;
                    }
                    if let Some(key) = installed_hyper.take() {
                        keyboard.ungrab_hyper(key)?;
                    }
                    for key in grabbed.drain(..) {
                        keyboard.ungrab(key)?;
                    }
                    keyboard.read_mapping()?;
                    version = None;
                    continue;
                }
                _ => continue,
            };
            if queue.reset_event(
                sequence,
                Edge {
                    key: event.detail,
                    down,
                },
            ) {
                continue;
            }
            if let Some(grab) = &mut menu_grab {
                if !down
                    && event.response_type & 0x80 == 0
                    && let_go_in_menu(&mut gate, event.detail)
                {
                    grab.activity = Instant::now();
                    grab.preheld.remove(&event.detail);
                    original.take_if(|(key, _)| *key == event.detail);
                    continue;
                }
                let event = KeyPressEvent {
                    state: original.map_or(event.state, |(leader, _)| {
                        keyboard.state_without(leader, event.state)
                    }),
                    ..event
                };
                let shell = match grab.key(&keyboard, driver, event, down) {
                    MenuKeyResult::Continue => continue,
                    MenuKeyResult::Dismiss => None,
                    MenuKeyResult::DesktopShortcut(edge) => Some(edge),
                };
                driver.close_menu(grab.menu.id);
                if let Some(grab) = menu_grab.take()
                    && let Some(grab) = match shell {
                        Some(_) => Some(grab.end_hold(&mut gate, &mut original)),
                        None => grab.keep_hold(&keyboard, &mut gate, &mut original)?,
                    }
                {
                    grab.release(&keyboard, &grabbed, installed_hyper, shell, &mut queue)?;
                }
                continue;
            }
            if event.response_type & 0x80 == 0 && original.is_none() {
                if let Some(mut held) = capture.take() {
                    let edge = Edge {
                        key: event.detail,
                        down,
                    };
                    keyboard.replay_hyper(driver, &mut held, Some(edge), &grabbed, &mut queue)?;
                    if held.gate.held {
                        capture = Some(held);
                    }
                    continue;
                }
                if down && installed_hyper == Some(event.detail) {
                    let rules = lock(&driver.input.rules);
                    let current = (rules.hyper == installed_runtime).then_some(rules.cancelled);
                    drop(rules);
                    let mut held = HyperCapture {
                        source: event.detail,
                        locks: keyboard.locks_at(event),
                        gate: HyperGate::default(),
                        muted: BTreeSet::new(),
                        generation: 0,
                        _taken: TakenKeys::new(&driver.input.x11_hyper_keys),
                    };
                    let (response, generation) = current
                        .map(|generation| {
                            driver.hyper_event(&mut held.gate, true, true, false, Some(generation))
                        })
                        .unwrap_or((HyperResponse::Pass, 0));
                    if matches!(response, HyperResponse::Consume { .. }) {
                        held.generation = generation;
                        keyboard.take_keyboard_sync(event.time)?;
                        keyboard.restore_xkb_state(held.locks)?;
                        keyboard
                            .connection
                            .allow_events(Allow::SYNC_KEYBOARD, event.time)?
                            .check()?;
                        capture = Some(held);
                    } else {
                        keyboard
                            .connection
                            .allow_events(Allow::REPLAY_KEYBOARD, event.time)?
                            .check()?;
                    }
                    continue;
                }
            }
            let code = keyboard.keys.get(&event.detail).copied();
            let modified = original.is_none()
                && down
                && code.is_some()
                && (u16::from(event.state) & BUTTONS != 0
                    || keyboard.other_keys_down(event.detail)?);
            let text = if down && (gate.pending.is_some() || gate.holding.is_some()) {
                original.and_then(|(trigger, _)| keyboard.typed(event, trigger))
            } else {
                None
            };
            let kind = keyboard.kind(event.detail);
            let (response, generation) = driver.event(
                &mut gate,
                KeyEvent {
                    key: u32::from(event.detail),
                    kind,
                    code: code.filter(|code| *code != Code::CapsLock),
                    down,
                    repeat: false,
                    injected: event.response_type & 0x80 != 0,
                    modified,
                    text,
                    modified_text: None,
                },
            );
            match response.decision {
                Decision::Defer => {
                    original = Some((event.detail, keyboard.locks_at(event)));
                    keyboard.take_keyboard_sync(event.time)?;
                    keyboard
                        .connection
                        .allow_events(Allow::SYNC_KEYBOARD, event.time)?;
                    if pointer_available {
                        select_pointer_events(&keyboard, XIEventMask::RAW_BUTTON_PRESS)?;
                        watching_clicks = true;
                    }
                }
                Decision::Consume => {
                    if let Some((first, initial_state)) =
                        original.filter(|(key, _)| *key == event.detail && !down)
                    {
                        original = None;
                        let muted = take_consumed(&mut gate, first);
                        let lifted = std::mem::take(&mut lifted);
                        keyboard.finish_hold(
                            &grabbed,
                            &muted,
                            initial_state,
                            lifted,
                            &mut queue,
                        )?;
                    } else {
                        keyboard
                            .connection
                            .allow_events(Allow::SYNC_KEYBOARD, event.time)?;
                    }
                }
                Decision::Pass if event.response_type & 0x80 != 0 => {}
                Decision::Pass if original.is_some() && holds_back(&gate, kind, down) => {
                    lifted.push(Edge {
                        key: event.detail,
                        down,
                    });
                    keyboard
                        .connection
                        .allow_events(Allow::SYNC_KEYBOARD, event.time)?;
                }
                Decision::Pass if gate.holding.is_some() || !gate.swallowed.is_empty() => {
                    if let Some((first, initial_state)) = original.take() {
                        let mut unrelated = std::mem::take(&mut lifted);
                        unrelated.push(Edge {
                            key: event.detail,
                            down,
                        });
                        let muted = take_consumed(&mut gate, first);
                        keyboard.finish_hold(
                            &grabbed,
                            &muted,
                            initial_state,
                            unrelated,
                            &mut queue,
                        )?;
                    }
                }
                Decision::Pass => {
                    if let Some((first, initial_state)) = original.take() {
                        gate.pending = None;
                        let mut after = std::mem::take(&mut lifted);
                        after.push(Edge {
                            key: event.detail,
                            down,
                        });
                        keyboard.replay(&grabbed, first, initial_state, after, &mut queue)?;
                        gate.down.clear();
                    } else {
                        gate.down.clear();
                        keyboard
                            .connection
                            .allow_events(Allow::REPLAY_KEYBOARD, event.time)?;
                    }
                }
                Decision::Replay => {
                    if let Some((first, initial_state)) = original.take() {
                        let mut after = std::mem::take(&mut lifted);
                        after.push(Edge {
                            key: event.detail,
                            down,
                        });
                        keyboard.replay(&grabbed, first, initial_state, after, &mut queue)?;
                    }
                    gate.down.clear();
                }
            }
            keyboard.connection.flush()?;
            driver.open(response.open, generation);
        }
        if let Some(grab) = &menu_grab
            && (grab.expired(Instant::now()) || grab.focus_changed(&keyboard)?)
        {
            driver.close_menu(grab.menu.id);
            if let Some(grab) = menu_grab.take()
                && let Some(grab) = grab.keep_hold(&keyboard, &mut gate, &mut original)?
            {
                grab.release(&keyboard, &grabbed, installed_hyper, None, &mut queue)?;
            }
        }
        let (path, generation) = driver.expire(&mut gate);
        if let Some((key, initial_state)) = original
            .filter(|(key, _)| menu_grab.is_none() && gate.swallowed.contains(&u32::from(*key)))
        {
            let muted = take_consumed(&mut gate, key);
            let lifted = std::mem::take(&mut lifted);
            keyboard.finish_hold(&grabbed, &muted, initial_state, lifted, &mut queue)?;
            original = None;
        }
        driver.open(path, generation);
        let rules = lock(&driver.input.rules);
        if version != Some(rules.version) {
            let next_version = rules.version;
            let runtime = rules.hyper;
            let wanted: Vec<_> = keyboard
                .keys
                .iter()
                .filter_map(|(&key, code)| {
                    (!rules.paused && *code != Code::CapsLock && rules.bindings.contains_key(code))
                        .then_some(key)
                })
                .collect();
            drop(rules);
            if let Some(mut capture) = capture.take() {
                keyboard.replay_hyper(driver, &mut capture, None, &grabbed, &mut queue)?;
            }
            if let Some(key) = installed_hyper.take() {
                keyboard.ungrab_hyper(key)?;
            }
            for key in grabbed.drain(..) {
                keyboard.ungrab(key)?;
            }
            let hyper_source = runtime.and_then(|config| keyboard.hyper_key(config.key));
            let (key, hyper_error) = install_hyper(&keyboard, runtime);
            installed_hyper = key;
            installed_runtime = key.and(runtime);
            refused.clear();
            retry_at = Instant::now() + super::super::RETRY_REFUSED;
            for key in wanted.into_iter().filter(|key| Some(*key) != hyper_source) {
                match keyboard.grab(key) {
                    Ok(()) => grabbed.push(key),
                    Err(_) => refused.push(key),
                }
            }
            let refused = keyboard.codes(&refused);
            let changed = {
                let applied = &driver.input.x11_applied;
                let mut status = lock(&applied.status);
                let changed = status.hyper_error != hyper_error || status.refused != refused;
                *status = X11Status {
                    version: next_version,
                    refused,
                    hyper_error,
                };
                applied.changed.notify_all();
                changed
            };
            version = Some(next_version);
            driver.capability(true, None);
            if changed {
                (driver.notify)();
            }
        } else {
            drop(rules);
        }
        if let Some(event) = keyboard.connection.poll_for_event_with_sequence()? {
            queue.pending.push_back(event);
        } else {
            let waker = &driver.input.x11_waker;
            let idle = original.is_none()
                && capture.is_none()
                && menu_grab.is_none()
                && queue.pending.is_empty()
                && keyboard.replayed.borrow().is_empty()
                && !requested.is_some_and(|menu| menu.capture == Capture::Pending);
            if idle && !refused.is_empty() && Instant::now() >= retry_at {
                retry_at = Instant::now() + super::super::RETRY_REFUSED;
                let taken: Vec<_> = refused
                    .extract_if(.., |key| keyboard.grab(*key).is_ok())
                    .collect();
                if !taken.is_empty() {
                    grabbed.extend(taken);
                    lock(&driver.input.x11_applied.status).refused = keyboard.codes(&refused);
                    (driver.notify)();
                }
            }
            let limit = if idle { waker.idle_wait() } else { ACTIVE_WAIT };
            super::wait_readable(
                [keyboard.connection.stream().as_raw_fd(), waker.fd()],
                limit,
            );
            waker.clear();
        }
    }
}

pub(crate) fn watch_keymap(connection: &RustConnection, events: EventType) -> Result<()> {
    let map_parts = MapPart::KEY_TYPES | MapPart::KEY_SYMS | MapPart::MODIFIER_MAP;
    connection
        .xkb_select_events(
            u16::from(ID::USE_CORE_KBD),
            EventType::default(),
            events,
            map_parts,
            map_parts,
            &SelectEventsAux::default(),
        )?
        .check()?;
    Ok(())
}

fn watch_layout(connection: &RustConnection) -> Result<()> {
    let layout = StatePart::GROUP_LOCK;
    connection
        .xkb_select_events(
            u16::from(ID::USE_CORE_KBD),
            EventType::default(),
            EventType::default(),
            MapPart::default(),
            MapPart::default(),
            &SelectEventsAux::new().state_notify(SelectEventsAuxStateNotify {
                affect_state: layout,
                state_details: layout,
            }),
        )?
        .check()?;
    Ok(())
}

pub(crate) fn enable_detectable_repeat(conn: &RustConnection) -> Result<bool> {
    if !conn.xkb_use_extension(1, 0)?.reply()?.supported {
        return Ok(false);
    }
    let repeat = PerClientFlag::DETECTABLE_AUTO_REPEAT;
    let reply = conn
        .xkb_per_client_flags(
            u16::from(ID::USE_CORE_KBD),
            repeat,
            repeat,
            BoolCtrl::default(),
            BoolCtrl::default(),
            BoolCtrl::default(),
        )?
        .reply()?;
    Ok(reply.value.contains(repeat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_says_when_shift_is_held() {
        assert_eq!(named_menu_key(0xff09).as_deref(), Some("Tab"));
        assert_eq!(named_menu_key(0xfe20).as_deref(), Some("Shift+Tab"));
    }

    #[test]
    fn a_leader_let_go_in_its_menu_is_no_longer_held_and_a_menu_key_is() {
        const LEADER: u8 = 76;
        const CUT: u8 = 38;
        let mut gate = InputGate {
            holding: Some(super::super::Holding {
                key: u32::from(LEADER),
                app_has_key: false,
                root: vec!["main".into()],
                path: vec!["main".into()],
                in_menu: true,
                yielded: false,
            }),
            ..InputGate::default()
        };
        assert!(!let_go_in_menu(&mut gate, CUT));
        assert!(holds_leader(&gate, LEADER));
        gate.swallowed.insert(u32::from(CUT));
        assert!(let_go_in_menu(&mut gate, CUT));
        assert!(holds_leader(&gate, LEADER));
        assert!(let_go_in_menu(&mut gate, LEADER));
        assert!(!holds_leader(&gate, LEADER));
        assert!(!let_go_in_menu(&mut gate, LEADER));
    }

    #[test]
    fn a_menu_waits_for_a_held_shortcut_but_not_for_a_window_that_cannot_be_grabbed() {
        assert!(held_elsewhere(GrabStatus::ALREADY_GRABBED));
        assert!(held_elsewhere(GrabStatus::FROZEN));
        assert!(!held_elsewhere(GrabStatus::NOT_VIEWABLE));
        assert!(!held_elsewhere(GrabStatus::SUCCESS));
    }

    #[test]
    fn a_desktop_shortcut_drops_text_queued_behind_it() {
        const HOLDER: u8 = 64;
        const SHIFT: u8 = 50;
        const TAB: u8 = 23;
        const TEXT: u8 = 38;
        const HELD_BEFORE: u8 = 75;
        let up = |key| Edge { key, down: false };
        let down = |key| Edge { key, down: true };
        let kept = |edges: &[Edge], completes: fn(u8) -> bool| {
            shortcut_edges(
                edges.to_vec(),
                |key| key == HOLDER,
                completes,
                |key| matches!(key, HOLDER | SHIFT),
            )
        };
        let alt_tab = [
            down(TAB),
            down(TEXT),
            up(TAB),
            up(HELD_BEFORE),
            down(SHIFT),
            up(TEXT),
            up(HOLDER),
            down(TAB),
            up(TAB),
            down(TEXT),
        ];
        assert_eq!(
            kept(&alt_tab, |key| key == TAB),
            [down(TAB), up(HELD_BEFORE), down(SHIFT), up(HOLDER), up(TAB)]
        );
        let super_text = [
            down(HOLDER),
            down(TEXT),
            up(TEXT),
            up(HOLDER),
            down(TEXT),
            up(TEXT),
        ];
        assert_eq!(
            kept(&super_text, |_| true),
            [down(HOLDER), down(TEXT), up(HOLDER), up(TEXT)]
        );
    }

    #[test]
    fn a_queued_alt_tab_lets_go_of_alt_while_tab_is_down() {
        const ALT_KEY: u8 = 64;
        const TAB: u8 = 23;
        let up = |key| Edge { key, down: false };
        let down = |key| Edge { key, down: true };
        let replayed = |edges: &[Edge]| {
            shortcut_edges(
                edges.to_vec(),
                |key| key == ALT_KEY,
                |key| key == TAB,
                |key| key == ALT_KEY,
            )
        };
        let released_first = [down(TAB), up(ALT_KEY), up(TAB)];
        assert_eq!(replayed(&[down(TAB), up(TAB), up(ALT_KEY)]), released_first);
        assert_eq!(replayed(&released_first), released_first);
        assert_eq!(
            replayed(&[down(TAB), up(TAB), down(TAB), up(TAB), up(ALT_KEY)]),
            [down(TAB), up(TAB), down(TAB), up(ALT_KEY), up(TAB)]
        );
        assert_eq!(replayed(&[down(TAB), up(TAB)]), [down(TAB), up(TAB)]);
    }

    #[test]
    fn buffered_edges_preserve_order_and_restore_pre_grab_key_state() {
        let mut buffer = BufferedKeys::default();
        let first_down = Edge {
            key: 20,
            down: true,
        };
        let first_up = Edge {
            key: 20,
            down: false,
        };
        let held_down = Edge {
            key: 21,
            down: true,
        };
        let existing_up = Edge {
            key: 22,
            down: false,
        };
        for edge in [first_down, held_down, first_up, existing_up] {
            buffer.record(edge);
        }
        assert_eq!(buffer.edges, [first_down, held_down, first_up, existing_up]);
        let rewinds: Vec<_> = buffer.rewinds().collect();
        assert_eq!(
            rewinds,
            [
                Edge {
                    key: 21,
                    down: false
                },
                Edge {
                    key: 22,
                    down: true
                }
            ]
        );
        assert!(buffer.rewinds().next().is_none());
    }

    #[test]
    fn xkb_lock_state_takes_locks_from_the_event_and_the_layout_it_is_given() {
        let mask = u16::from(ModMask::LOCK | ModMask::M2) as u8;
        let state = KeyButMask::from(u16::from(ModMask::LOCK | ModMask::SHIFT));
        assert_eq!(
            XkbLockState::from_event_state(state, mask, 2),
            XkbLockState {
                mods: u16::from(ModMask::LOCK) as u8,
                group: 2,
            }
        );
    }

    #[test]
    fn a_menu_waits_for_its_shortcut_key_before_it_takes_focus() {
        let start = Instant::now();
        let mut wait = MenuWait {
            id: 1,
            held: vec![45],
            since: start,
        };
        let mut held = [0_u8; 32];
        held[5] = 1 << 5;
        let up = [0_u8; 32];
        let released = start + Duration::from_secs(60);
        assert!(!wait.expired(&held, released));
        assert!(!wait.expired(&up, released + CAPTURE_WAIT / 2));
        assert!(wait.expired(&up, released + CAPTURE_WAIT));
    }

    static X11_TEST_LOCK: std::sync::Mutex<Option<RustConnection>> = std::sync::Mutex::new(None);

    fn lock_x11_test() -> std::sync::MutexGuard<'static, Option<RustConnection>> {
        let mut guard = X11_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            *guard = x11rb::connect(None).ok().map(|(conn, _)| conn);
        }
        guard
    }

    #[test]
    fn lock_toggle_followed_by_printable_key_preserves_xkb_state_in_x11() {
        if std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _guard = lock_x11_test();
        use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, WindowClass};
        use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

        let (receiver, screen) = x11rb::connect(None).unwrap();
        let (sender, _) = x11rb::connect(None).unwrap();
        let root = receiver.setup().roots[screen].root;
        let window = receiver.generate_id().unwrap();
        receiver
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                root,
                0,
                0,
                400,
                300,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE),
            )
            .unwrap()
            .check()
            .unwrap();
        receiver.map_window(window).unwrap().check().unwrap();
        receiver
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
            .unwrap()
            .check()
            .unwrap();

        let keyboard = Keyboard::new().unwrap();
        let min = sender.setup().min_keycode;
        let max = sender.setup().max_keycode;
        let map = sender
            .get_keyboard_mapping(min, max - min + 1)
            .unwrap()
            .reply()
            .unwrap();
        let keycode = |sym: u32| {
            min + map
                .keysyms
                .chunks_exact(usize::from(map.keysyms_per_keycode))
                .position(|values| values.contains(&sym))
                .unwrap() as u8
        };
        let tab = keycode(0xff09);
        let caps = keycode(0xffe5);
        let letter_a = keycode(0x61);
        let send = |key: u8, down: bool| {
            let kind = if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            };
            sender
                .xtest_fake_input(kind, key, CURRENT_TIME, root, 0, 0, 0)
                .unwrap()
                .check()
                .unwrap();
        };

        keyboard
            .restore_xkb_state(XkbLockState { mods: 0, group: 0 })
            .unwrap();
        keyboard.grab(tab).unwrap();

        for expected_lock in [true, false] {
            let mut queue = EventQueue::default();
            send(tab, true);
            let lead = loop {
                if let Event::KeyPress(lead) = keyboard.connection.wait_for_event().unwrap() {
                    break lead;
                }
            };
            assert_eq!(lead.detail, tab);
            let initial_state = keyboard.locks_at(lead);
            keyboard
                .connection
                .allow_events(Allow::SYNC_KEYBOARD, lead.time)
                .unwrap()
                .check()
                .unwrap();
            assert!(keyboard.connection.poll_for_event().unwrap().is_none());

            send(caps, true);
            send(caps, false);
            send(letter_a, true);
            send(letter_a, false);

            keyboard
                .finish_hold(&[tab], &[tab], initial_state, Vec::new(), &mut queue)
                .unwrap();
            send(tab, false);

            let indicator = keyboard
                .connection
                .xkb_get_indicator_state(u16::from(ID::USE_CORE_KBD))
                .unwrap()
                .reply()
                .unwrap()
                .state;
            assert_eq!(indicator & 1 != 0, expected_lock);

            receiver.get_input_focus().unwrap().reply().unwrap();
            let mut received = Vec::new();
            while let Some(event) = receiver.poll_for_event().unwrap() {
                match event {
                    Event::KeyPress(e) if e.response_type & 0x80 == 0 => {
                        if e.detail == letter_a {
                            assert_eq!(keyboard.typed(e, tab), Some('a'));
                        }
                        received.push((e.detail, true, e.state.contains(KeyButMask::LOCK)));
                    }
                    Event::KeyRelease(e) if e.response_type & 0x80 == 0 => {
                        received.push((e.detail, false, e.state.contains(KeyButMask::LOCK)));
                    }
                    _ => {}
                }
            }
            assert_eq!(
                received,
                vec![
                    (caps, true, !expected_lock),
                    (caps, false, true),
                    (letter_a, true, expected_lock),
                    (letter_a, false, expected_lock),
                ]
            );
        }
        keyboard.ungrab(tab).unwrap();
    }

    #[test]
    fn replay_drains_rollover_release_and_preserves_fast_tap_order_in_x11() {
        if std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _guard = lock_x11_test();
        use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, WindowClass};
        use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

        let (receiver, screen) = x11rb::connect(None).unwrap();
        let (sender, _) = x11rb::connect(None).unwrap();
        let root = receiver.setup().roots[screen].root;
        let window = receiver.generate_id().unwrap();
        receiver
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                root,
                0,
                0,
                400,
                300,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE),
            )
            .unwrap()
            .check()
            .unwrap();
        receiver.map_window(window).unwrap().check().unwrap();
        receiver
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
            .unwrap()
            .check()
            .unwrap();

        let keyboard = Keyboard::new().unwrap();
        let min = sender.setup().min_keycode;
        let max = sender.setup().max_keycode;
        let map = sender
            .get_keyboard_mapping(min, max - min + 1)
            .unwrap()
            .reply()
            .unwrap();
        let keycode = |sym: u32| {
            min + map
                .keysyms
                .chunks_exact(usize::from(map.keysyms_per_keycode))
                .position(|values| values.contains(&sym))
                .unwrap() as u8
        };
        let space = keycode(0x20);
        let tab = keycode(0xff09);
        let letter_w = keycode(0x77);
        let letter_a = keycode(0x61);
        let send = |key: u8, down: bool| {
            let kind = if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            };
            sender
                .xtest_fake_input(kind, key, CURRENT_TIME, root, 0, 0, 0)
                .unwrap()
                .check()
                .unwrap();
        };
        let is_down_in_keymap = |key: u8| {
            let reply = sender.query_keymap().unwrap().reply().unwrap();
            (reply.keys[usize::from(key / 8)] & (1 << (key % 8))) != 0
        };
        let collect_receiver = || {
            receiver.get_input_focus().unwrap().reply().unwrap();
            let mut edges = Vec::new();
            while let Some(event) = receiver.poll_for_event().unwrap() {
                if let Some(edge) = Edge::physical(&event) {
                    edges.push(edge);
                }
            }
            edges
        };

        keyboard.grab(space).unwrap();
        let mut queue = EventQueue::default();
        send(space, true);
        let lead = loop {
            if let Event::KeyPress(lead) = keyboard.connection.wait_for_event().unwrap() {
                break lead;
            }
        };
        let initial_state = keyboard.locks_at(lead);
        keyboard.take_keyboard_sync(lead.time).unwrap();
        keyboard
            .connection
            .allow_events(Allow::SYNC_KEYBOARD, lead.time)
            .unwrap()
            .check()
            .unwrap();
        send(letter_w, true);
        let second = loop {
            if let Event::KeyPress(second) = keyboard.connection.wait_for_event().unwrap() {
                break second;
            }
        };
        send(space, false);
        keyboard
            .replay(
                &[space],
                space,
                initial_state,
                vec![Edge {
                    key: second.detail,
                    down: true,
                }],
                &mut queue,
            )
            .unwrap();
        assert!(
            !is_down_in_keymap(space),
            "Space must not remain stuck down"
        );
        assert!(
            is_down_in_keymap(letter_w),
            "w should still be physically down"
        );
        send(letter_w, false);
        assert!(!is_down_in_keymap(letter_w));
        assert_eq!(
            collect_receiver(),
            vec![
                Edge {
                    key: space,
                    down: true
                },
                Edge {
                    key: letter_w,
                    down: true
                },
                Edge {
                    key: space,
                    down: false
                },
                Edge {
                    key: letter_w,
                    down: false
                },
            ]
        );
        keyboard.ungrab(space).unwrap();

        keyboard.grab(tab).unwrap();
        let mut queue = EventQueue::default();
        send(tab, true);
        let lead = loop {
            if let Event::KeyPress(lead) = keyboard.connection.wait_for_event().unwrap() {
                break lead;
            }
        };
        let initial_state = keyboard.locks_at(lead);
        keyboard.take_keyboard_sync(lead.time).unwrap();
        keyboard
            .connection
            .allow_events(Allow::SYNC_KEYBOARD, lead.time)
            .unwrap()
            .check()
            .unwrap();
        send(tab, false);
        let release = loop {
            if let Event::KeyRelease(release) = keyboard.connection.wait_for_event().unwrap() {
                break release;
            }
        };
        send(letter_a, true);
        send(letter_a, false);
        keyboard
            .replay(
                &[tab],
                tab,
                initial_state,
                vec![Edge {
                    key: release.detail,
                    down: false,
                }],
                &mut queue,
            )
            .unwrap();
        assert!(!is_down_in_keymap(tab));
        assert!(!is_down_in_keymap(letter_a));
        assert_eq!(
            collect_receiver(),
            vec![
                Edge {
                    key: tab,
                    down: true
                },
                Edge {
                    key: tab,
                    down: false
                },
                Edge {
                    key: letter_a,
                    down: true
                },
                Edge {
                    key: letter_a,
                    down: false
                },
            ]
        );
        keyboard.ungrab(tab).unwrap();
    }

    #[test]
    fn other_keys_down_bitmask_ignores_only_the_trigger_key() {
        let mut keys = [0_u8; 32];
        let any = |_| true;
        assert!(!has_other_key_down(&keys, 65, any));
        keys[65 / 8] |= 1 << (65 % 8);
        assert!(!has_other_key_down(&keys, 65, any));
        keys[26 / 8] |= 1 << (26 % 8);
        assert!(has_other_key_down(&keys, 65, any));
        keys[255 / 8] |= 1 << (255 % 8);
        assert!(has_other_key_down(&keys, 65, |key| key == 255));
    }

    #[test]
    fn a_right_modifier_counts_only_held_modifiers_not_typed_keys() {
        let mut keys = [0_u8; 32];
        let (letter, shift, caps) = (40_u8, 50_u8, 66_u8);
        let modifiers: BTreeMap<u8, u16> = [(shift, 1), (caps, 2)].into();
        let modifier = |key| holds_a_modifier(&modifiers, 2, key);
        for key in [letter, caps] {
            keys[usize::from(key / 8)] |= 1 << (key % 8);
        }
        assert!(!has_other_key_down(&keys, 134, modifier));
        keys[usize::from(shift / 8)] |= 1 << (shift % 8);
        assert!(has_other_key_down(&keys, 134, modifier));
    }

    #[test]
    fn prior_key_rollover_passes_and_does_not_orphan_pending_in_x11() {
        if std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _guard = lock_x11_test();
        use std::time::Instant;
        use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, WindowClass};
        use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

        let (receiver, screen) = x11rb::connect(None).unwrap();
        let (sender, _) = x11rb::connect(None).unwrap();
        let root = receiver.setup().roots[screen].root;
        let window = receiver.generate_id().unwrap();
        receiver
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                root,
                0,
                0,
                400,
                300,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE),
            )
            .unwrap()
            .check()
            .unwrap();
        receiver.map_window(window).unwrap().check().unwrap();
        receiver
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
            .unwrap()
            .check()
            .unwrap();

        let keyboard = Keyboard::new().unwrap();
        let min = sender.setup().min_keycode;
        let max = sender.setup().max_keycode;
        let map = sender
            .get_keyboard_mapping(min, max - min + 1)
            .unwrap()
            .reply()
            .unwrap();
        let keycode = |sym: u32| {
            min + map
                .keysyms
                .chunks_exact(usize::from(map.keysyms_per_keycode))
                .position(|values| values.contains(&sym))
                .unwrap() as u8
        };
        let space = keycode(0x20);
        let letter_e = keycode(0x65);
        let send = |key: u8, down: bool| {
            let kind = if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            };
            sender
                .xtest_fake_input(kind, key, CURRENT_TIME, root, 0, 0, 0)
                .unwrap()
                .check()
                .unwrap();
        };
        let is_down_in_keymap = |key: u8| {
            let reply = sender.query_keymap().unwrap().reply().unwrap();
            (reply.keys[usize::from(key / 8)] & (1 << (key % 8))) != 0
        };
        let collect_receiver = || {
            receiver.get_input_focus().unwrap().reply().unwrap();
            let mut edges = Vec::new();
            while let Some(event) = receiver.poll_for_event().unwrap() {
                if let Some(edge) = Edge::physical(&event) {
                    edges.push(edge);
                }
            }
            edges
        };

        let tap_space = crate::leader::model::LeaderTrigger {
            key: "Space".into(),
            mode: crate::leader::model::TriggerMode::Tap,
            path: Vec::new(),
            hold_ms: 300,
        };
        keyboard.grab(space).unwrap();

        let mut gate = InputGate::default();
        send(letter_e, true);
        send(space, true);
        let lead = loop {
            if let Event::KeyPress(lead) = keyboard.connection.wait_for_event().unwrap() {
                break lead;
            }
        };
        let modified = keyboard.other_keys_down(lead.detail).unwrap();
        assert!(modified);
        let decision = gate.decide(
            KeyEvent {
                key: u32::from(lead.detail),
                kind: KeyKind::Key,
                code: Some(Code::Space),
                down: true,
                repeat: false,
                injected: false,
                modified,
                text: None,
                modified_text: None,
            },
            Some(&tap_space),
            Instant::now(),
        );
        assert_eq!(decision.decision, Decision::Pass);
        assert!(gate.pending.is_none());
        gate.down.clear();
        keyboard
            .connection
            .allow_events(Allow::REPLAY_KEYBOARD, lead.time)
            .unwrap()
            .check()
            .unwrap();
        send(space, false);
        send(letter_e, false);
        assert_eq!(
            collect_receiver(),
            vec![
                Edge {
                    key: letter_e,
                    down: true
                },
                Edge {
                    key: space,
                    down: true
                },
                Edge {
                    key: space,
                    down: false
                },
                Edge {
                    key: letter_e,
                    down: false
                },
            ]
        );

        let mut gate = InputGate::default();
        let mut queue = EventQueue::default();
        let now = Instant::now();
        let hold_space = crate::leader::model::LeaderTrigger {
            key: "Space".into(),
            mode: crate::leader::model::TriggerMode::Hold,
            path: Vec::new(),
            hold_ms: 300,
        };
        send(letter_e, true);
        send(space, true);
        let lead = loop {
            if let Event::KeyPress(lead) = keyboard.connection.wait_for_event().unwrap() {
                break lead;
            }
        };
        let initial_state = keyboard.locks_at(lead);
        let defer = gate.decide(
            KeyEvent {
                key: u32::from(lead.detail),
                kind: KeyKind::Key,
                code: Some(Code::Space),
                down: true,
                repeat: false,
                injected: false,
                modified: false,
                text: None,
                modified_text: None,
            },
            Some(&hold_space),
            now,
        );
        assert_eq!(defer.decision, Decision::Defer);
        keyboard.take_keyboard_sync(lead.time).unwrap();
        keyboard
            .connection
            .allow_events(Allow::SYNC_KEYBOARD, lead.time)
            .unwrap()
            .check()
            .unwrap();
        send(letter_e, false);
        let rel = loop {
            if let Event::KeyRelease(rel) = keyboard.connection.wait_for_event().unwrap() {
                break rel;
            }
        };
        let pass = gate.decide(
            KeyEvent {
                key: u32::from(rel.detail),
                kind: KeyKind::Key,
                code: None,
                down: false,
                repeat: false,
                injected: false,
                modified: false,
                text: None,
                modified_text: None,
            },
            None,
            now + Duration::from_millis(50),
        );
        assert_eq!(pass.decision, Decision::Pass);
        gate.pending = None;
        keyboard
            .replay(
                &[space],
                space,
                initial_state,
                vec![Edge {
                    key: rel.detail,
                    down: false,
                }],
                &mut queue,
            )
            .unwrap();
        gate.down.clear();
        assert!(gate.expire(now + Duration::from_secs(1)).is_none());
        send(space, false);
        assert!(!is_down_in_keymap(letter_e));
        assert!(!is_down_in_keymap(space));
        assert_eq!(
            collect_receiver(),
            vec![
                Edge {
                    key: letter_e,
                    down: true
                },
                Edge {
                    key: space,
                    down: true
                },
                Edge {
                    key: letter_e,
                    down: false
                },
                Edge {
                    key: space,
                    down: false
                },
            ]
        );
        keyboard.ungrab(space).unwrap();
    }

    #[test]
    fn a_right_super_leader_outlasts_a_typed_key_lifting_in_x11() {
        if std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _guard = lock_x11_test();
        use std::time::Instant;
        use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, WindowClass};
        use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

        let (receiver, screen) = x11rb::connect(None).unwrap();
        let (sender, _) = x11rb::connect(None).unwrap();
        let root = receiver.setup().roots[screen].root;
        let window = receiver.generate_id().unwrap();
        receiver
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                root,
                0,
                0,
                400,
                300,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE),
            )
            .unwrap()
            .check()
            .unwrap();
        receiver.map_window(window).unwrap().check().unwrap();
        receiver
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
            .unwrap()
            .check()
            .unwrap();

        let keyboard = Keyboard::new().unwrap();
        let min = sender.setup().min_keycode;
        let max = sender.setup().max_keycode;
        let map = sender
            .get_keyboard_mapping(min, max - min + 1)
            .unwrap()
            .reply()
            .unwrap();
        let keycode = |sym: u32| {
            min + map
                .keysyms
                .chunks_exact(usize::from(map.keysyms_per_keycode))
                .position(|values| values.contains(&sym))
                .unwrap() as u8
        };
        let super_r = keycode(0xffec);
        let letter_e = keycode(0x65);
        let send = |key: u8, down: bool| {
            let kind = if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            };
            sender
                .xtest_fake_input(kind, key, CURRENT_TIME, root, 0, 0, 0)
                .unwrap()
                .check()
                .unwrap();
        };
        let is_down_in_keymap = |key: u8| {
            let reply = sender.query_keymap().unwrap().reply().unwrap();
            (reply.keys[usize::from(key / 8)] & (1 << (key % 8))) != 0
        };
        let collect_receiver = || {
            receiver.get_input_focus().unwrap().reply().unwrap();
            let mut edges = Vec::new();
            while let Some(event) = receiver.poll_for_event().unwrap() {
                if let Some(edge) = Edge::physical(&event) {
                    edges.push(edge);
                }
            }
            edges
        };
        let event = |key: u8, down: bool| KeyEvent {
            key: u32::from(key),
            kind: KeyKind::Key,
            code: keyboard.keys.get(&key).copied(),
            down,
            repeat: false,
            injected: false,
            modified: false,
            text: None,
            modified_text: None,
        };

        let hold_super = crate::leader::model::LeaderTrigger {
            key: "MetaRight".into(),
            mode: crate::leader::model::TriggerMode::Hold,
            path: vec!["main".into()],
            hold_ms: 300,
        };
        keyboard.grab(super_r).unwrap();
        let mut gate = InputGate::default();
        let mut queue = EventQueue::default();
        let now = Instant::now();
        send(letter_e, true);
        send(super_r, true);
        let lead = loop {
            if let Event::KeyPress(lead) = keyboard.connection.wait_for_event().unwrap() {
                break lead;
            }
        };
        assert!(!keyboard.other_keys_down(lead.detail).unwrap());
        let initial_state = keyboard.locks_at(lead);
        let defer = gate.decide(event(lead.detail, true), Some(&hold_super), now);
        assert_eq!(defer.decision, Decision::Defer);
        keyboard.take_keyboard_sync(lead.time).unwrap();
        keyboard
            .connection
            .allow_events(Allow::SYNC_KEYBOARD, lead.time)
            .unwrap()
            .check()
            .unwrap();

        send(letter_e, false);
        let lifted = loop {
            if let Event::KeyRelease(lifted) = keyboard.connection.wait_for_event().unwrap() {
                break lifted;
            }
        };
        let pass = gate.decide(event(lifted.detail, false), None, now);
        assert_eq!(pass.decision, Decision::Pass);
        assert!(holds_back(&gate, KeyKind::Key, false));
        keyboard
            .connection
            .allow_events(Allow::SYNC_KEYBOARD, lifted.time)
            .unwrap()
            .check()
            .unwrap();

        send(super_r, false);
        let release = loop {
            if let Event::KeyRelease(release) = keyboard.connection.wait_for_event().unwrap() {
                break release;
            }
        };
        let open = gate.decide(
            event(release.detail, false),
            None,
            now + Duration::from_millis(50),
        );
        assert_eq!(open.decision, Decision::Consume);
        assert_eq!(open.open, Some(vec!["main".to_string()]));
        let muted = take_consumed(&mut gate, super_r);
        keyboard
            .finish_hold(
                &[super_r],
                &muted,
                initial_state,
                vec![Edge {
                    key: letter_e,
                    down: false,
                }],
                &mut queue,
            )
            .unwrap();
        assert!(!is_down_in_keymap(letter_e));
        assert!(!is_down_in_keymap(super_r));
        assert_eq!(
            collect_receiver(),
            vec![
                Edge {
                    key: letter_e,
                    down: true
                },
                Edge {
                    key: letter_e,
                    down: false
                },
            ]
        );
        keyboard.ungrab(super_r).unwrap();
    }

    #[test]
    fn shift_waits_with_a_held_leader_so_a_capital_cut_can_follow() {
        let leader = crate::leader::model::LeaderTrigger {
            key: "MetaRight".into(),
            mode: crate::leader::model::TriggerMode::Tap,
            path: vec!["main".into()],
            hold_ms: 300,
        };
        let menus = [(leader.path.clone(), ["A".into()].into())].into();
        let event = |key, kind, down, text| KeyEvent {
            key,
            kind,
            code: None,
            down,
            repeat: false,
            injected: false,
            modified: false,
            text,
            modified_text: None,
        };
        let mut gate = InputGate::default();
        let mut decide = |event, binding| {
            let response = gate.decide_with(event, binding, &menus, Instant::now());
            (
                response.decision,
                holds_back(&gate, event.kind, event.down),
                gate.chosen.take().map(|(_, key)| key),
            )
        };
        let shift = |down| event(50, KeyKind::Shift, down, None);
        decide(event(134, KeyKind::Modifier, true, None), Some(&leader));
        assert_eq!(decide(shift(true), None), (Decision::Pass, true, None));
        let letter = decide(event(38, KeyKind::Key, true, Some('A')), None);
        assert_eq!(letter, (Decision::Consume, false, Some("A".into())));
        decide(event(38, KeyKind::Key, false, None), None);
        assert_eq!(decide(shift(false), None), (Decision::Pass, true, None));
        let other = decide(event(39, KeyKind::Key, true, Some('s')), None);
        assert_eq!(other, (Decision::Pass, false, None));
    }

    #[test]
    fn key_table_covers_all_non_macos_native_keys() {
        let codes: BTreeSet<_> = KEYS.iter().map(|(_, code)| *code as u32).collect();
        let expected = super::super::super::model::NATIVE_CODES
            .iter()
            .map(|code| *code as u32)
            .collect();
        assert_eq!(codes, expected);
    }

    #[test]
    fn a_letter_key_names_the_letter_of_its_latin_layout_or_its_place() {
        assert_eq!(latin_letter(&[0x71, 0x51, 0x06c6, 0x06e6], 38), Some('Q'));
        assert_eq!(latin_letter(&[0x06d9, 0x06f9], 39), Some('S'));
        assert_eq!(latin_letter(&[0x31, 0x21], 10), None);
    }

    #[test]
    fn menu_text_uses_the_event_group_and_shift_level() {
        use x11rb::protocol::xkb::KTMapEntry;

        let symbols = KeySymMap {
            kt_index: [0; 4],
            group_info: 2,
            width: 2,
            syms: vec![0x66, 0x46, 0x06c6, 0x06e6],
        };
        let types = [KeyType {
            mods_mask: ModMask::SHIFT | ModMask::LOCK,
            map: [ModMask::SHIFT, ModMask::LOCK]
                .into_iter()
                .map(|mods_mask| KTMapEntry {
                    active: true,
                    mods_mask,
                    level: 1,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }];
        let typed = |state| keysym(&symbols, &types, state).and_then(keysym_char);
        for lock in [0, u16::from(ModMask::LOCK)] {
            let shift = u16::from(ModMask::SHIFT);
            assert_eq!(typed(lock), Some('f'));
            assert_eq!(typed(lock | shift), Some('F'));
            assert_eq!(typed((1 << 13) | lock), Some('ф'));
            assert_eq!(typed((1 << 13) | lock | shift), Some('Ф'));
        }
        assert_eq!(typed(2 << 13), Some('f'));
        assert_eq!(keysym_char(0xffbe), None);
        assert_eq!(keysym_char(0x0101_f600), Some('😀'));
        assert_eq!(keysym_char(0), None);
    }

    fn test_hyper(
        quick_press: super::super::super::hyper::QuickPress,
    ) -> super::super::HyperRuntime {
        super::super::HyperRuntime {
            key: HyperKey::CapsLock,
            quick_press,
            include_shift: true,
            secure_input: false,
        }
    }

    #[test]
    fn rejected_hyper_grab_remains_inactive_on_x11() {
        if std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _guard = lock_x11_test();
        let other = Keyboard::new().unwrap();
        let keyboard = Keyboard::new().unwrap();
        let runtime = test_hyper(super::super::super::hyper::QuickPress::None);
        let caps = other.hyper_key(runtime.key).unwrap();
        other.grab_hyper(caps).unwrap();

        let (installed, error) = install_hyper(&keyboard, Some(runtime));
        assert_eq!(installed, None);
        assert!(error.unwrap().contains("Could not capture the Hyper key"));

        other.ungrab_hyper(caps).unwrap();
        assert_eq!(install_hyper(&keyboard, Some(runtime)), (Some(caps), None));
        keyboard.ungrab_hyper(caps).unwrap();
    }

    #[test]
    fn hyper_chord_and_quick_press_replay_in_order_on_x11() {
        if std::env::var_os("DISPLAY").is_none() {
            return;
        }
        let _guard = lock_x11_test();
        use std::sync::Arc;
        use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, WindowClass};

        let (receiver, screen) = x11rb::connect(None).unwrap();
        let root = receiver.setup().roots[screen].root;
        let window = receiver.generate_id().unwrap();
        receiver
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                window,
                root,
                0,
                0,
                200,
                100,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE),
            )
            .unwrap()
            .check()
            .unwrap();
        receiver.map_window(window).unwrap().check().unwrap();
        receiver
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
            .unwrap()
            .check()
            .unwrap();

        let keyboard = Keyboard::new().unwrap();
        let simulator = Keyboard::new().unwrap();
        let runtime = test_hyper(super::super::super::hyper::QuickPress::Escape);
        let driver = Driver {
            input: super::super::NativeInput::default(),
            activate: Arc::new(|_, _, _| {}),
            choose: Arc::new(|_, _, _| {}),
            notify: Arc::new(|| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
        };
        driver.input.set_hyper(Some(runtime));
        let caps = keyboard.hyper_key(runtime.key).unwrap();
        let letter = keyboard.key_for_symbol(0x6b).unwrap();
        let escape = keyboard.key_for_symbol(0xff1b).unwrap();
        let mods = keyboard.hyper_modifiers(true).unwrap();
        let lock_bit = u16::from(ModMask::LOCK);
        let xkb_locks = || {
            let state = keyboard
                .connection
                .xkb_get_state(u16::from(ID::USE_CORE_KBD))
                .unwrap()
                .reply()
                .unwrap();
            u16::from(state.locked_mods)
        };
        keyboard.grab_hyper(caps).unwrap();
        let collect = |expected_lock| {
            receiver.get_input_focus().unwrap().reply().unwrap();
            let mut edges = Vec::new();
            while let Some(event) = receiver.poll_for_event().unwrap() {
                if let Event::KeyPress(key) | Event::KeyRelease(key) = &event {
                    assert_eq!(u16::from(key.state) & lock_bit, expected_lock, "{key:?}");
                }
                edges.extend(Edge::physical(&event));
            }
            edges
        };
        let next = |queue: &mut EventQueue, expected: u8, down: bool| {
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            loop {
                let Some((event, sequence)) = queue.next(&keyboard.connection).unwrap() else {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Missing edge for {expected} (down: {down})"
                    );
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                };
                if let Some(edge) = Edge::physical(&event)
                    && !queue.reset_event(sequence, edge)
                {
                    assert_eq!(
                        edge,
                        Edge {
                            key: expected,
                            down
                        }
                    );
                    return match event {
                        Event::KeyPress(event) | Event::KeyRelease(event) => event,
                        _ => unreachable!(),
                    };
                }
            }
        };
        let mut queue = EventQueue::default();
        let press = |queue: &mut EventQueue| {
            simulator.fake(caps, true).unwrap();
            let event = next(queue, caps, true);
            let mut gate = HyperGate::default();
            let (response, generation) = driver.hyper_event(&mut gate, true, true, false, None);
            assert_eq!(
                response,
                HyperResponse::Consume {
                    tap: HyperTap::None
                }
            );
            let locks = keyboard.locks_at(event);
            keyboard.take_keyboard_sync(event.time).unwrap();
            keyboard.restore_xkb_state(locks).unwrap();
            keyboard
                .connection
                .allow_events(Allow::SYNC_KEYBOARD, event.time)
                .unwrap()
                .check()
                .unwrap();
            HyperCapture {
                source: caps,
                locks,
                gate,
                muted: BTreeSet::new(),
                generation,
                _taken: TakenKeys::new(&driver.input.x11_hyper_keys),
            }
        };
        let mut expected: Vec<_> = mods
            .iter()
            .copied()
            .map(|key| Edge { key, down: true })
            .collect();
        expected.extend([
            Edge {
                key: letter,
                down: true,
            },
            Edge {
                key: letter,
                down: false,
            },
        ]);
        expected.extend(mods.into_iter().rev().map(|key| Edge { key, down: false }));

        for initial_lock in [0, lock_bit] {
            keyboard
                .restore_xkb_state(XkbLockState {
                    mods: initial_lock as u8,
                    group: 0,
                })
                .unwrap();
            let mut capture = press(&mut queue);
            for _ in 0..2 {
                simulator.fake(letter, true).unwrap();
                next(&mut queue, letter, true);
                keyboard
                    .replay_hyper(
                        &driver,
                        &mut capture,
                        Some(Edge {
                            key: letter,
                            down: true,
                        }),
                        &[],
                        &mut queue,
                    )
                    .unwrap();
                assert!(capture.gate.held);
                assert_eq!(collect(initial_lock), expected);
                assert_eq!(xkb_locks(), initial_lock);
            }

            simulator.fake(caps, false).unwrap();
            next(&mut queue, caps, false);
            keyboard
                .replay_hyper(
                    &driver,
                    &mut capture,
                    Some(Edge {
                        key: caps,
                        down: false,
                    }),
                    &[],
                    &mut queue,
                )
                .unwrap();
            assert!(!capture.gate.held);
            assert!(collect(initial_lock).is_empty());
            assert_eq!(xkb_locks(), initial_lock);
        }

        let mut capture = press(&mut queue);
        assert!(!driver.input.hyper_let_go(Duration::ZERO));
        simulator.fake(caps, false).unwrap();
        next(&mut queue, caps, false);
        keyboard
            .replay_hyper(
                &driver,
                &mut capture,
                Some(Edge {
                    key: caps,
                    down: false,
                }),
                &[],
                &mut queue,
            )
            .unwrap();
        assert_eq!(
            collect(lock_bit),
            [
                Edge {
                    key: escape,
                    down: true
                },
                Edge {
                    key: escape,
                    down: false
                }
            ]
        );
        drop(capture);
        assert!(driver.input.hyper_let_go(Duration::ZERO));
        keyboard.ungrab_hyper(caps).unwrap();
        keyboard
            .restore_xkb_state(XkbLockState { mods: 0, group: 0 })
            .unwrap();
    }

    /// Records each X call, and fails the named one.
    #[derive(Default)]
    struct FakeRelease {
        calls: RefCell<Vec<String>>,
        fail: Option<&'static str>,
    }

    impl FakeRelease {
        fn failing(call: &'static str) -> Self {
            Self {
                fail: Some(call),
                ..Self::default()
            }
        }

        fn call(&self, call: String) -> Result<()> {
            let failed = self.fail == Some(call.as_str());
            self.calls.borrow_mut().push(call);
            if failed {
                return Err("failed".into());
            }
            Ok(())
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl KeyRelease for FakeRelease {
        fn hold_server(&self) -> Result<()> {
            self.call("hold server".into())
        }
        fn free_server(&self) -> Result<()> {
            self.call("free server".into())
        }
        fn release_key(&self, key: u8) -> Result<()> {
            self.call(format!("release {key}"))
        }
        fn retake_key(&self, key: u8) -> Result<()> {
            self.call(format!("retake {key}"))
        }
        fn release_hyper(&self, key: u8) -> Result<()> {
            self.call(format!("release hyper {key}"))
        }
        fn retake_hyper(&self, key: u8) -> Result<()> {
            self.call(format!("retake hyper {key}"))
        }
        fn take_keyboard_now(&self) -> Result<()> {
            self.call("take keyboard".into())
        }
        fn lift_key(&self, key: u8) -> Result<()> {
            self.call(format!("lift {key}"))
        }
        fn restore_locks(&self, state: XkbLockState) -> Result<()> {
            self.call(format!("restore locks {}", state.mods))
        }
        fn drop_keyboard(&self) -> Result<()> {
            self.call("drop keyboard".into())
        }
    }

    /// Runs the frame `Keyboard::replay_hyper` uses. The replay changes the
    /// locks, as a held Hyper key does, so cleanup must read them afterwards.
    fn hyper_step(x: &FakeRelease, grabbed: &[u8], source: u8) -> Result<()> {
        let mut locks = XkbLockState { mods: 1, group: 0 };
        with_hyper_released(
            x,
            grabbed,
            source,
            &mut locks,
            |locks| *locks,
            |locks| {
                locks.mods = 2;
                x.call("replay".into())
            },
            |()| {
                let _ = x.call("open menu".into());
            },
        )
    }

    #[test]
    fn leader_keys_are_released_and_taken_back_around_a_replay_in_order() {
        let x = FakeRelease::default();
        with_server_held(&x, || {
            with_keys_released(&x, &[10, 11], None, || x.call("replay".into()))
        })
        .unwrap();
        assert_eq!(
            x.calls(),
            [
                "hold server",
                "release 10",
                "release 11",
                "take keyboard",
                "replay",
                "retake 10",
                "retake 11",
                "free server",
            ]
        );
    }

    #[test]
    fn a_failed_replay_frees_the_server_and_leaves_the_keys_released() {
        for failing in ["release 11", "take keyboard", "replay", "retake 10"] {
            let x = FakeRelease::failing(failing);
            let result = with_server_held(&x, || {
                with_keys_released(&x, &[10, 11], None, || x.call("replay".into()))
            });
            assert!(result.is_err(), "{failing}");
            let calls = x.calls();
            assert_eq!(calls.last().unwrap(), "free server", "{failing}");
            let failed = calls.iter().position(|call| call == failing).unwrap();
            assert_eq!(calls.len(), failed + 2, "{failing} stops the step");
        }
    }

    #[test]
    fn a_hyper_replay_releases_hyper_after_the_leader_keys_and_takes_it_back_first() {
        let x = FakeRelease::default();
        hyper_step(&x, &[10], 66).unwrap();
        assert_eq!(
            x.calls(),
            [
                "hold server",
                "release 10",
                "release hyper 66",
                "take keyboard",
                "replay",
                "retake hyper 66",
                "retake 10",
                "open menu",
                "free server",
            ]
        );
    }

    #[test]
    fn a_failed_hyper_replay_lifts_the_hyper_key_before_freeing_the_server() {
        let x = FakeRelease::failing("replay");
        assert!(hyper_step(&x, &[10], 66).is_err());
        assert_eq!(
            x.calls(),
            [
                "hold server",
                "release 10",
                "release hyper 66",
                "take keyboard",
                "replay",
                "release hyper 66",
                "take keyboard",
                "lift 66",
                "restore locks 2",
                "drop keyboard",
                "free server",
            ]
        );

        let x = FakeRelease::failing("retake 10");
        assert!(hyper_step(&x, &[10], 66).is_err());
        assert!(x.calls().ends_with(&[
            "retake 10".to_string(),
            "release hyper 66".into(),
            "take keyboard".into(),
            "lift 66".into(),
            "restore locks 2".into(),
            "drop keyboard".into(),
            "free server".into(),
        ]));
    }

    #[test]
    fn a_failed_hyper_cleanup_still_drops_the_keyboard() {
        let x = FakeRelease::failing("take keyboard");
        recover_hyper(&x, 66, XkbLockState { mods: 0, group: 0 });
        assert_eq!(
            x.calls(),
            ["release hyper 66", "take keyboard", "drop keyboard"]
        );
    }
}
