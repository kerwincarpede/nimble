use std::collections::BTreeMap;

use serde::Serialize;

pub type CutPlaces = BTreeMap<&'static str, &'static str>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyLayout {
    pub labels: BTreeMap<&'static str, String>,
    pub missing: Vec<&'static str>,
    pub places: BTreeMap<&'static str, u16>,
    pub recorded: BTreeMap<&'static str, Option<&'static str>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub cut_places: CutPlaces,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub characters: BTreeMap<&'static str, [String; 2]>,
    #[cfg(target_os = "linux")]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub typed: BTreeMap<&'static str, Vec<crate::wayland_keys::TypedKey>>,
    pub modifier_types: bool,
    pub question: Option<&'static str>,
    pub gnome: bool,
}

pub const PUNCTUATION: [&str; 11] = [
    "BracketLeft",
    "BracketRight",
    "Semicolon",
    "Quote",
    "Backquote",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Minus",
    "Equal",
];

pub const LETTERS_AND_DIGITS: [&str; 36] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
];

fn named_keys() -> impl Iterator<Item = &'static str> {
    PUNCTUATION.into_iter().chain(LETTERS_AND_DIGITS)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const NEEDED_TO_TYPE: &str = "@[]{}\\|";

fn printable(character: char) -> Option<String> {
    let upper = character.to_uppercase();
    (!character.is_control() && !character.is_whitespace()).then(|| {
        if upper.len() == 1 {
            upper.collect()
        } else {
            character.into()
        }
    })
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn needs_modifier(plain: &str, modified: &str) -> bool {
    NEEDED_TO_TYPE
        .chars()
        .any(|wanted| !plain.contains(wanted) && modified.contains(wanted))
}

#[cfg(target_os = "macos")]
fn one_cut_to_a_key(mut places: CutPlaces) -> CutPlaces {
    while let Some(name) = places
        .iter()
        .find(|(_, place)| LETTERS_AND_DIGITS.contains(place) && !places.contains_key(*place))
        .map(|(name, _)| *name)
    {
        places.remove(name);
    }
    let pushed_off: Vec<_> = places
        .values()
        .copied()
        .filter(|place| !places.contains_key(place))
        .collect();
    for name in pushed_off {
        let mut free = name;
        while let Some((from, _)) = places.iter().find(|(_, place)| **place == free) {
            free = from;
        }
        places.insert(name, free);
    }
    places
}

#[cfg(target_os = "macos")]
pub fn current() -> KeyLayout {
    macos::current().unwrap_or_default()
}

#[cfg(target_os = "windows")]
pub fn current() -> KeyLayout {
    windows_keys::current()
}

#[cfg(target_os = "linux")]
pub fn current() -> KeyLayout {
    let layouts = crate::wayland_keys::current().unwrap_or_default();
    let layout = if crate::leader::menu::wayland() {
        KeyLayout {
            typed: crate::wayland_keys::read(&layouts),
            ..KeyLayout::default()
        }
    } else {
        x11::current().unwrap_or_default()
    };
    KeyLayout {
        characters: crate::wayland_keys::accents(&layouts),
        gnome: std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktops| names_gnome(&desktops)),
        ..layout
    }
}

#[cfg(target_os = "linux")]
fn names_gnome(desktops: &str) -> bool {
    desktops
        .split(':')
        .any(|desktop| desktop.eq_ignore_ascii_case("gnome"))
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn current() -> KeyLayout {
    let _ = printable;
    KeyLayout::default()
}

#[cfg(target_os = "macos")]
pub(crate) mod macos {
    use std::ffi::c_void;
    use std::sync::{PoisonError, RwLock};

    use core_foundation::base::{CFRelease, TCFType};
    use core_foundation::data::{CFData, CFDataRef};
    use core_foundation::string::CFStringRef;

    use super::{
        CutPlaces, KeyLayout, LETTERS_AND_DIGITS, PUNCTUATION, named_keys, needs_modifier,
        one_cut_to_a_key, printable,
    };

    type Observed =
        extern "C" fn(*mut c_void, *mut c_void, CFStringRef, *const c_void, *const c_void);

    const DELIVER_IMMEDIATELY: isize = 4;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFNotificationCenterGetDistributedCenter() -> *const c_void;
        fn CFNotificationCenterAddObserver(
            center: *const c_void,
            observer: *const c_void,
            callback: Observed,
            name: CFStringRef,
            object: *const c_void,
            suspended: isize,
        );
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: CFStringRef;
        static kTISNotifySelectedKeyboardInputSourceChanged: CFStringRef;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(source: *const c_void, key: CFStringRef) -> *const c_void;
        fn LMGetKbdType() -> u8;
        fn UCKeyTranslate(
            layout: *const u8,
            key: u16,
            action: u16,
            modifiers: u32,
            keyboard: u32,
            options: u32,
            dead: *mut u32,
            longest: usize,
            length: *mut usize,
            out: *mut u16,
        ) -> i32;
    }

    const ANY_KEYBOARD: u32 = 0;
    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;
    const COMMAND: u32 = 1;
    const SHIFT: u32 = 2;
    const OPTION: u32 = 8;
    const ISO_KEY: &str = "IntlBackslash";
    const TYPING_KEYS: std::ops::Range<u16> = 0..51;

    fn code(name: &str) -> Option<u16> {
        Some(match name {
            "BracketLeft" => 0x21,
            "BracketRight" => 0x1e,
            "Semicolon" => 0x29,
            "Quote" => 0x27,
            "Backquote" => 0x32,
            "Comma" => 0x2b,
            "Period" => 0x2f,
            "Slash" => 0x2c,
            "Backslash" => 0x2a,
            "Minus" => 0x1b,
            "Equal" => 0x18,
            "A" => 0x00,
            "S" => 0x01,
            "D" => 0x02,
            "F" => 0x03,
            "H" => 0x04,
            "G" => 0x05,
            "Z" => 0x06,
            "X" => 0x07,
            "C" => 0x08,
            "V" => 0x09,
            "B" => 0x0b,
            "Q" => 0x0c,
            "W" => 0x0d,
            "E" => 0x0e,
            "R" => 0x0f,
            "Y" => 0x10,
            "T" => 0x11,
            "1" => 0x12,
            "2" => 0x13,
            "3" => 0x14,
            "4" => 0x15,
            "6" => 0x16,
            "5" => 0x17,
            "9" => 0x19,
            "7" => 0x1a,
            "8" => 0x1c,
            "0" => 0x1d,
            "O" => 0x1f,
            "U" => 0x20,
            "I" => 0x22,
            "P" => 0x23,
            "L" => 0x25,
            "J" => 0x26,
            "K" => 0x28,
            "N" => 0x2d,
            "M" => 0x2e,
            ISO_KEY => 0x0a,
            _ => return None,
        })
    }

    fn typed(layout: &[u8], key: u16, modifiers: u32) -> String {
        typed_on(layout, key, modifiers, u32::from(unsafe { LMGetKbdType() }))
    }

    fn typed_on(layout: &[u8], key: u16, modifiers: u32, keyboard: u32) -> String {
        let mut dead = 0;
        let mut length = 0;
        let mut out = [0_u16; 4];
        let status = unsafe {
            UCKeyTranslate(
                layout.as_ptr(),
                key,
                DISPLAY,
                modifiers,
                keyboard,
                NO_DEAD_KEYS,
                &mut dead,
                out.len(),
                &mut length,
                out.as_mut_ptr(),
            )
        };
        if status != 0 {
            return String::new();
        }
        String::from_utf16_lossy(&out[..length.min(out.len())])
    }

    static CURRENT: RwLock<Vec<u8>> = RwLock::new(Vec::new());

    unsafe fn data_of(source: *const c_void) -> Option<CFData> {
        unsafe {
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            (!data.is_null()).then(|| CFData::wrap_under_get_rule(data as CFDataRef))
        }
    }

    fn selected() -> Option<CFData> {
        unsafe {
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return None;
            }
            let data = data_of(source);
            CFRelease(source);
            data
        }
    }

    fn remember(layout: &[u8]) -> bool {
        let mut current = CURRENT.write().unwrap_or_else(PoisonError::into_inner);
        let changed = *current != layout;
        if changed {
            layout.clone_into(&mut current);
        }
        changed
    }

    extern "C" fn selection_changed(
        _: *mut c_void,
        on_change: *mut c_void,
        _: CFStringRef,
        _: *const c_void,
        _: *const c_void,
    ) {
        if selected().is_some_and(|layout| remember(layout.bytes())) {
            let on_change = unsafe { &*on_change.cast::<Box<dyn Fn()>>() };
            on_change();
        }
    }

    pub(crate) fn follow(on_change: impl Fn() + 'static) {
        if let Some(layout) = selected() {
            remember(layout.bytes());
        }
        let on_change: Box<Box<dyn Fn()>> = Box::new(Box::new(on_change));
        unsafe {
            CFNotificationCenterAddObserver(
                CFNotificationCenterGetDistributedCenter(),
                Box::into_raw(on_change).cast(),
                selection_changed,
                kTISNotifySelectedKeyboardInputSourceChanged,
                std::ptr::null(),
                DELIVER_IMMEDIATELY,
            );
        }
    }

    pub(super) fn character(layout: &[u8], key: u16, shifted: bool, keyboard: u32) -> Option<char> {
        let text = typed_on(layout, key, if shifted { SHIFT } else { 0 }, keyboard);
        let mut characters = text.chars();
        match (characters.next(), characters.next()) {
            (Some(character), None) if !character.is_control() => Some(character),
            _ => None,
        }
    }

    pub(super) fn paste_key_on(layout: &[u8]) -> Option<u16> {
        [COMMAND, 0].into_iter().find_map(|modifiers| {
            TYPING_KEYS
                .into_iter()
                .find(|key| typed_on(layout, *key, modifiers, ANY_KEYBOARD) == "v")
        })
    }

    pub(crate) fn paste_key() -> Option<u16> {
        let layout = CURRENT.read().unwrap_or_else(PoisonError::into_inner);
        if layout.is_empty() {
            return None;
        }
        paste_key_on(&layout)
    }

    pub(crate) fn typed_by(key: u16, shifted: bool, keyboard: u32) -> Option<char> {
        let layout = CURRENT.read().unwrap_or_else(PoisonError::into_inner);
        if layout.is_empty() {
            return None;
        }
        character(&layout, key, shifted, keyboard)
    }

    #[cfg(test)]
    pub(crate) fn named_layout(name: &str) -> Vec<u8> {
        use core_foundation::array::{CFArray, CFArrayRef};
        use core_foundation::base::CFType;
        use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
        use core_foundation::string::CFString;

        #[link(name = "Carbon", kind = "framework")]
        unsafe extern "C" {
            static kTISPropertyInputSourceID: CFStringRef;
            fn TISCreateInputSourceList(filter: CFDictionaryRef, all: u8) -> CFArrayRef;
        }
        static READING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _reading = READING.lock().unwrap_or_else(PoisonError::into_inner);
        unsafe {
            let id = CFString::wrap_under_get_rule(kTISPropertyInputSourceID);
            let name = CFString::new(&format!("com.apple.keylayout.{name}"));
            let filter = CFDictionary::from_CFType_pairs(&[(id, name)]);
            let found = TISCreateInputSourceList(filter.as_concrete_TypeRef(), 1);
            let found = CFArray::<CFType>::wrap_under_create_rule(found);
            data_of(found.get(0).unwrap().as_CFTypeRef())
                .unwrap()
                .bytes()
                .to_vec()
        }
    }

    pub(super) fn current() -> Option<KeyLayout> {
        Some(read(selected()?.bytes()))
    }

    fn labelled(layout: &[u8]) -> impl Iterator<Item = &'static str> {
        let plain: String = TYPING_KEYS.map(|key| typed(layout, key, 0)).collect();
        let latin = ('a'..='z').all(|letter| plain.contains(letter));
        PUNCTUATION
            .into_iter()
            .chain(
                LETTERS_AND_DIGITS
                    .into_iter()
                    .take(if latin { 26 } else { 0 }),
            )
    }

    pub(super) fn read(layout: &[u8]) -> KeyLayout {
        let all = |modifiers: &[u32]| -> String {
            modifiers
                .iter()
                .flat_map(|modifier| TYPING_KEYS.map(|key| typed(layout, key, *modifier)))
                .collect()
        };
        KeyLayout {
            labels: labelled(layout)
                .filter_map(|name| {
                    let character = typed(layout, code(name)?, 0).chars().next()?;
                    Some((name, printable(character)?))
                })
                .collect(),
            missing: Vec::new(),
            places: Default::default(),
            modifier_types: needs_modifier(&all(&[0, SHIFT]), &all(&[OPTION, OPTION | SHIFT])),
            question: named_keys()
                .find(|name| code(name).is_some_and(|key| typed(layout, key, SHIFT) == "?")),
            gnome: false,
            recorded: Default::default(),
            cut_places: cut_places_on(layout),
            characters: named_keys()
                .chain([ISO_KEY])
                .filter_map(|name| {
                    let key = code(name)?;
                    Some((
                        name,
                        [0, SHIFT].map(|modifiers| typed(layout, key, modifiers)),
                    ))
                })
                .collect(),
        }
    }

    fn us_character(name: &str) -> Option<char> {
        Some(match name {
            "BracketLeft" => '[',
            "BracketRight" => ']',
            "Semicolon" => ';',
            "Quote" => '\'',
            "Backquote" => '`',
            "Comma" => ',',
            "Period" => '.',
            "Slash" => '/',
            "Backslash" => '\\',
            "Minus" => '-',
            "Equal" => '=',
            _ => name.chars().next()?.to_ascii_lowercase(),
        })
    }

    fn cut_places_on(layout: &[u8]) -> CutPlaces {
        let keys: Vec<_> = named_keys()
            .filter_map(|name| {
                let key = code(name)?;
                Some((name, typed(layout, key, 0), typed(layout, key, SHIFT)))
            })
            .collect();
        let is_cut = |text: &str| {
            named_keys().any(|name| us_character(name).is_some_and(|key| text == key.to_string()))
        };
        let place = |wanted: &str, name: &str| {
            let plain = || keys.iter().filter(|(_, plain, _)| plain == wanted);
            let shifted = || {
                keys.iter()
                    .filter(|(_, plain, shifted)| shifted == wanted && !is_cut(plain))
            };
            let nearest = |mut found: Vec<&'static str>| {
                found.sort_by_key(|place| *place != name);
                found.first().copied()
            };
            nearest(plain().map(|key| key.0).collect())
                .or_else(|| nearest(shifted().map(|key| key.0).collect()))
        };
        one_cut_to_a_key(
            named_keys()
                .filter_map(|name| Some((name, place(&us_character(name)?.to_string(), name)?)))
                .filter(|(name, place)| name != place)
                .collect(),
        )
    }

    pub(crate) fn cut_places() -> CutPlaces {
        let layout = CURRENT.read().unwrap_or_else(PoisonError::into_inner);
        if layout.is_empty() {
            return CutPlaces::new();
        }
        cut_places_on(&layout)
    }
}

#[cfg(any(target_os = "windows", test))]
mod windows_keys {
    use super::{KeyLayout, PUNCTUATION, named_keys, printable};

    const SHIFT: u8 = 1;

    fn virtual_key(name: &str) -> Option<u32> {
        Some(match name {
            "Semicolon" => 0xba,
            "Equal" => 0xbb,
            "Comma" => 0xbc,
            "Minus" => 0xbd,
            "Period" => 0xbe,
            "Slash" => 0xbf,
            "Backquote" => 0xc0,
            "BracketLeft" => 0xdb,
            "Backslash" => 0xdc,
            "BracketRight" => 0xdd,
            "Quote" => 0xde,
            _ => match name.as_bytes() {
                [key] => u32::from(*key),
                _ => return None,
            },
        })
    }

    pub(super) struct Keyboard<C, S> {
        pub character: C,
        pub scan_code: S,
        pub question: i16,
        pub modifier_types: bool,
    }

    pub(super) fn read<C: Fn(u32) -> u32, S: Fn(u32) -> u32>(
        keyboard: &Keyboard<C, S>,
    ) -> KeyLayout {
        let there =
            |name: &str| virtual_key(name).is_some_and(|key| (keyboard.scan_code)(key) != 0);
        let [held, key] = keyboard.question.to_be_bytes();
        KeyLayout {
            labels: PUNCTUATION
                .into_iter()
                .filter(|name| there(name))
                .filter_map(|name| {
                    let typed = (keyboard.character)(virtual_key(name)?);
                    Some((name, printable(char::from_u32(typed & 0xffff)?)?))
                })
                .collect(),
            missing: named_keys().filter(|name| !there(name)).collect(),
            places: Default::default(),
            modifier_types: keyboard.modifier_types,
            question: named_keys()
                .find(|name| held == SHIFT && virtual_key(name) == Some(u32::from(key))),
            gnome: false,
            recorded: Default::default(),
            cut_places: Default::default(),
            characters: Default::default(),
            #[cfg(target_os = "linux")]
            typed: Default::default(),
        }
    }

    #[cfg(target_os = "windows")]
    pub(super) fn current() -> KeyLayout {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetKeyboardLayout, MAPVK_VK_TO_CHAR, MAPVK_VK_TO_VSC, MapVirtualKeyExW, VkKeyScanExW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };

        const CONTROL_AND_ALT: u8 = 6;
        let layout =
            unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
        let reported = read(&Keyboard {
            character: |key| unsafe { MapVirtualKeyExW(key, MAPVK_VK_TO_CHAR, Some(layout)) },
            scan_code: |key| unsafe { MapVirtualKeyExW(key, MAPVK_VK_TO_VSC, Some(layout)) },
            question: unsafe { VkKeyScanExW(u16::from(b'?'), layout) },
            modifier_types: (0x21_u16..0x250).chain([0x20ac]).any(|character| {
                let scan = unsafe { VkKeyScanExW(character, layout) };
                scan != -1 && scan.to_be_bytes()[0] & CONTROL_AND_ALT == CONTROL_AND_ALT
            }),
        });
        KeyLayout {
            characters: accents(layout),
            ..reported
        }
    }

    #[cfg(target_os = "windows")]
    fn accents(
        layout: windows::Win32::UI::Input::KeyboardAndMouse::HKL,
    ) -> std::collections::BTreeMap<&'static str, [String; 2]> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW, ToUnicodeEx, VK_SHIFT,
        };

        const LEAVE_WAITING_ACCENTS_ALONE: u32 = 4;
        let typed = |scan_code: u32, shifted: bool| {
            let mut state = [0_u8; 256];
            if shifted {
                state[usize::from(VK_SHIFT.0)] = 0x80;
            }
            let mut buffer = [0_u16; 8];
            let waits = unsafe {
                let key = MapVirtualKeyExW(scan_code, MAPVK_VSC_TO_VK_EX, Some(layout));
                ToUnicodeEx(
                    key,
                    scan_code,
                    &state,
                    &mut buffer,
                    LEAVE_WAITING_ACCENTS_ALONE,
                    Some(layout),
                ) < 0
            };
            char::from_u32(buffer[0].into())
                .filter(|accent| waits && !accent.is_control())
                .map(String::from)
                .unwrap_or_default()
        };
        PLACES
            .into_iter()
            .map(|(scan_code, name)| (name, [false, true].map(|shifted| typed(scan_code, shifted))))
            .filter(|(_, typed)| typed.iter().any(|accent| !accent.is_empty()))
            .collect()
    }

    #[cfg(target_os = "windows")]
    const PLACES: [(u32, &str); 48] = [
        (0x02, "1"),
        (0x03, "2"),
        (0x04, "3"),
        (0x05, "4"),
        (0x06, "5"),
        (0x07, "6"),
        (0x08, "7"),
        (0x09, "8"),
        (0x0a, "9"),
        (0x0b, "0"),
        (0x0c, "Minus"),
        (0x0d, "Equal"),
        (0x10, "Q"),
        (0x11, "W"),
        (0x12, "E"),
        (0x13, "R"),
        (0x14, "T"),
        (0x15, "Y"),
        (0x16, "U"),
        (0x17, "I"),
        (0x18, "O"),
        (0x19, "P"),
        (0x1a, "BracketLeft"),
        (0x1b, "BracketRight"),
        (0x1e, "A"),
        (0x1f, "S"),
        (0x20, "D"),
        (0x21, "F"),
        (0x22, "G"),
        (0x23, "H"),
        (0x24, "J"),
        (0x25, "K"),
        (0x26, "L"),
        (0x27, "Semicolon"),
        (0x28, "Quote"),
        (0x29, "Backquote"),
        (0x2b, "Backslash"),
        (0x2c, "Z"),
        (0x2d, "X"),
        (0x2e, "C"),
        (0x2f, "V"),
        (0x30, "B"),
        (0x31, "N"),
        (0x32, "M"),
        (0x33, "Comma"),
        (0x34, "Period"),
        (0x35, "Slash"),
        (0x56, "IntlBackslash"),
    ];
}

#[cfg(target_os = "linux")]
mod x11 {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;

    use super::{KeyLayout, PUNCTUATION, named_keys, printable};
    use crate::{x11_keys::Mapping, x11_shortcuts::keysym};

    pub(super) fn current() -> Option<KeyLayout> {
        let (connection, _) = x11rb::connect(None).ok()?;
        let setup = connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = connection
            .get_keyboard_mapping(first, last - first + 1)
            .ok()?
            .reply()
            .ok()?;
        Some(read(&Mapping {
            first_keycode: first,
            keysyms: &mapping.keysyms,
            columns: usize::from(mapping.keysyms_per_keycode),
        }))
    }

    fn symbol(name: &str) -> Option<u32> {
        let code = match name.as_bytes() {
            [b'0'..=b'9'] => format!("Digit{name}"),
            [_] => format!("Key{name}"),
            _ => name.to_owned(),
        };
        keysym(code.parse().ok()?)
    }

    fn character(keysym: u32) -> Option<char> {
        match keysym {
            0x20..=0xff => char::from_u32(keysym),
            0x0100_0000..=0x0110_ffff => char::from_u32(keysym - 0x0100_0000),
            _ => crate::x11_keys::accent(keysym),
        }
    }

    pub(super) fn read(mapping: &Mapping) -> KeyLayout {
        let mut layout = KeyLayout {
            recorded: mapping.recorded_names().collect(),
            ..KeyLayout::default()
        };
        let place = |keycode: u8| u16::from(keycode - mapping.first_keycode);
        for name in named_keys() {
            let Some(keycode) = symbol(name).and_then(|symbol| mapping.keycode(symbol)) else {
                layout.missing.push(name);
                continue;
            };
            layout.places.insert(name, place(keycode));
            if PUNCTUATION.contains(&name)
                && let Some(label) = mapping
                    .keys()
                    .find(|(key, _)| *key == keycode)
                    .and_then(|(_, symbols)| character(symbols[0]))
                    .and_then(printable)
            {
                layout.labels.insert(name, label);
            }
        }
        let question = mapping
            .keys()
            .find(|(_, symbols)| symbols.get(1) == Some(&u32::from(b'?')))
            .map(|(keycode, _)| place(keycode));
        layout.question = named_keys()
            .find(|name| question.is_some() && layout.places.get(name).copied() == question);
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_modifier_types_when_a_needed_character_has_no_plain_key() {
        assert!(!needs_modifier("[]{}\\|@", "[]@"));
        assert!(needs_modifier("{}\\|", "@[]"));
        assert!(!needs_modifier("abc", "åß∂"));
    }

    #[test]
    fn labels_are_upper_case_and_never_blank() {
        assert_eq!(printable('ö').as_deref(), Some("Ö"));
        assert_eq!(printable('ß').as_deref(), Some("ß"));
        assert_eq!(printable(';').as_deref(), Some(";"));
        assert_eq!(printable(' '), None);
        assert_eq!(printable('\0'), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_names_keys_and_places_cuts_by_what_the_keyboard_types() {
        use super::macos::{named_layout, read};
        let us = read(&named_layout("ABC"));
        assert!(us.cut_places.is_empty());
        assert_eq!(us.characters["S"], ["s", "S"]);
        assert_eq!(us.characters["1"], ["1", "!"]);
        assert_eq!(us.labels["Q"], "Q");

        let french = read(&named_layout("French"));
        assert_eq!(french.labels["Q"], "A");
        assert_eq!(french.labels["M"], ",");
        assert_eq!(french.labels["Semicolon"], "M");
        for (name, place) in [("A", "Q"), ("Q", "A"), ("M", "Semicolon"), ("Comma", "M")] {
            assert_eq!(french.cut_places[name], place);
        }
        assert!(!french.cut_places.contains_key("1"));
        assert_eq!(french.characters["Q"], ["a", "A"]);
        assert_eq!(french.characters["1"], ["&", "1"]);
        assert!(!french.cut_places.contains_key("E"));

        let dvorak = read(&named_layout("Dvorak"));
        assert_eq!(dvorak.cut_places["S"], "Semicolon");
        assert_eq!(dvorak.labels["Semicolon"], "S");

        let russian = read(&named_layout("Russian"));
        assert!(!russian.labels.contains_key("A"));
        assert!(!russian.cut_places.contains_key("A"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn no_two_cuts_share_a_key_on_any_macos_layout() {
        use super::macos::{named_layout, read};
        for name in [
            "ABC",
            "German",
            "Austrian",
            "SwissGerman",
            "SwissFrench",
            "French",
            "ABC-AZERTY",
            "ABC-QWERTZ",
            "Belgian",
            "Turkish",
            "Turkish-QWERTY-PC",
            "Greek",
            "Russian",
            "RussianWin",
            "Spanish-ISO",
            "Italian-Pro",
            "Portuguese",
            "Brazilian-Pro",
            "Swedish-Pro",
            "Norwegian",
            "Danish",
            "Finnish",
            "Polish",
            "PolishPro",
            "Czech",
            "Czech-QWERTY",
            "Slovak",
            "Hungarian",
            "Dvorak",
            "Colemak",
            "British",
            "Ukrainian",
            "Hebrew",
        ] {
            let places = read(&named_layout(name)).cut_places;
            let used: std::collections::BTreeSet<_> = named_keys()
                .map(|key| places.get(key).copied().unwrap_or(key))
                .collect();
            assert_eq!(used.len(), named_keys().count(), "{name}: {places:?}");
        }
        let places = |name| read(&named_layout(name)).cut_places;
        let german = places("German");
        assert_eq!(german["Minus"], "Slash");
        assert_eq!(german["Y"], "Z");
        let turkish = places("Turkish-QWERTY-PC");
        assert_eq!(turkish["I"], "Quote");
        assert!(!places("Greek").contains_key("Semicolon"));
        assert!(!places("Greek").contains_key("Q"));
        assert!(!places("French").contains_key("4"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn accent_keys_on_macos_say_what_they_are_marked_with() {
        use super::macos::{named_layout, read};
        let typed = |layout: &str, key: &str| {
            let keys = read(&named_layout(layout)).characters;
            keys[key].clone()
        };
        assert_eq!(typed("USInternational-PC", "Quote"), ["'", "\""]);
        assert_eq!(typed("French", "BracketLeft"), ["^", "¨"]);
        assert_eq!(typed("German", "Equal"), ["´", "`"]);
        assert_eq!(typed("German", "IntlBackslash")[0], "^");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_paste_presses_the_key_that_types_v_while_command_is_held() {
        use super::macos::{named_layout, paste_key_on};
        const V_PLACE: u16 = 9;
        const PERIOD_PLACE: u16 = 47;
        for (layout, key) in [
            ("DVORAK-QWERTYCMD", V_PLACE),
            ("Dvorak", PERIOD_PLACE),
            ("ABC", V_PLACE),
            ("French", V_PLACE),
            ("Russian", V_PLACE),
        ] {
            assert_eq!(paste_key_on(&named_layout(layout)), Some(key), "{layout}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_key_types_its_own_character_whatever_leader_is_held_on_macos() {
        use super::macos::{character, named_layout};
        const ANSI: u32 = 40;
        const W_PLACE: u16 = 0x0d;
        for (name, plain, shifted) in [
            ("ABC", 'w', 'W'),
            ("French", 'z', 'Z'),
            ("Russian", 'ц', 'Ц'),
        ] {
            let layout = named_layout(name);
            assert_eq!(character(&layout, W_PLACE, false, ANSI), Some(plain));
            assert_eq!(character(&layout, W_PLACE, true, ANSI), Some(shifted));
        }
        assert_eq!(character(&named_layout("ABC"), 0x35, false, ANSI), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn gnome_is_found_among_the_session_s_desktops() {
        assert!(names_gnome("ubuntu:GNOME"));
        assert!(!names_gnome("KDE"));
        assert!(!names_gnome("X-GNOME-Lookalike"));
    }

    type WindowsLayout = (&'static str, i16, bool, &'static [(u32, u32, char)]);

    const WINDOWS: [WindowsLayout; 4] = [
        (
            "us",
            0x01bf,
            false,
            &[
                (0xba, 0x27, ';'),
                (0xbb, 0x0d, '='),
                (0xbc, 0x33, ','),
                (0xbd, 0x0c, '-'),
                (0xbe, 0x34, '.'),
                (0xbf, 0x35, '/'),
                (0xc0, 0x29, '`'),
                (0xdb, 0x1a, '['),
                (0xdc, 0x2b, '\\'),
                (0xdd, 0x1b, ']'),
                (0xde, 0x28, '\''),
            ],
        ),
        (
            "de",
            0x01db,
            true,
            &[
                (0xba, 0x1a, 'ü'),
                (0xbb, 0x1b, '+'),
                (0xbc, 0x33, ','),
                (0xbd, 0x35, '-'),
                (0xbe, 0x34, '.'),
                (0xbf, 0x2b, '#'),
                (0xc0, 0x27, 'ö'),
                (0xdb, 0x0c, 'ß'),
                (0xdc, 0x29, '^'),
                (0xdd, 0x0d, '´'),
                (0xde, 0x28, 'ä'),
            ],
        ),
        (
            "fr",
            0x01bc,
            true,
            &[
                (0xba, 0x1b, '$'),
                (0xbb, 0x0d, '='),
                (0xbc, 0x32, ','),
                (0xbe, 0x33, ';'),
                (0xbf, 0x34, ':'),
                (0xc0, 0x28, 'ù'),
                (0xdb, 0x0c, ')'),
                (0xdc, 0x2b, '*'),
                (0xdd, 0x1a, '^'),
                (0xde, 0x29, '²'),
            ],
        ),
        (
            "cz",
            0x01bc,
            true,
            &[
                (0xba, 0x27, 'ů'),
                (0xbb, 0x0c, '='),
                (0xbc, 0x33, ','),
                (0xbd, 0x35, '-'),
                (0xbe, 0x34, '.'),
                (0xbf, 0x0d, '´'),
                (0xc0, 0x29, ';'),
                (0xdb, 0x1a, 'ú'),
                (0xdc, 0x2b, '¨'),
                (0xdd, 0x1b, ')'),
                (0xde, 0x28, '§'),
            ],
        ),
    ];

    fn windows_layouts() -> BTreeMap<String, KeyLayout> {
        WINDOWS
            .into_iter()
            .map(|(name, question, modifier_types, table)| {
                let find = |key: u32| table.iter().find(|(known, ..)| *known == key);
                let plain = |key: u32| (0x30..=0x5a).contains(&key);
                let layout = windows_keys::read(&windows_keys::Keyboard {
                    character: |key| find(key).map_or(0, |(.., typed)| u32::from(*typed)),
                    scan_code: |key| find(key).map_or(u32::from(plain(key)), |(_, scan, _)| *scan),
                    question,
                    modifier_types,
                });
                (format!("windows-{name}"), layout)
            })
            .collect()
    }

    #[test]
    fn windows_reports_keys_the_keyboard_does_not_have_and_where_the_question_mark_is() {
        let layouts = windows_layouts();
        assert_eq!(layouts["windows-fr"].missing, ["Minus"]);
        assert_eq!(layouts["windows-fr"].question, Some("Comma"));
        assert_eq!(layouts["windows-cz"].question, Some("Comma"));
        assert_eq!(layouts["windows-de"].question, Some("BracketLeft"));
        assert_eq!(layouts["windows-de"].labels["BracketLeft"], "ß");
        assert!(layouts["windows-de"].missing.is_empty());
        assert_eq!(layouts["windows-us"].question, Some("Slash"));
    }

    #[cfg(target_os = "linux")]
    fn mapping(keysyms: &[u32], columns: usize) -> crate::x11_keys::Mapping<'_> {
        crate::x11_keys::Mapping {
            first_keycode: 8,
            keysyms,
            columns,
        }
    }

    #[cfg(target_os = "linux")]
    fn keyboards() -> BTreeMap<String, crate::wayland_keys::Layout> {
        serde_json::from_str(include_str!("../../tests/fixtures/x11-keyboards.json")).unwrap()
    }

    #[cfg(target_os = "linux")]
    fn wayland_layouts() -> BTreeMap<String, KeyLayout> {
        keyboards()
            .into_iter()
            .map(|(name, keyboard)| {
                let layout = KeyLayout {
                    typed: crate::wayland_keys::read(&[keyboard]),
                    ..KeyLayout::default()
                };
                (format!("wayland-{name}"), layout)
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn wayland_names_each_key_by_what_it_types() {
        let layouts = wayland_layouts();
        let name = |layout: &str, key: &str| {
            let [typed] = layouts[layout].typed[key].as_slice() else {
                panic!("{layout} has more than one layout.")
            };
            typed.name
        };
        for (place, typed) in &layouts["wayland-us"].typed {
            let expected = (*place != "IntlBackslash").then_some(*place);
            assert_eq!(typed[0].name, expected);
        }
        assert_eq!(name("wayland-de", "KeyY"), Some("KeyZ"));
        assert_eq!(name("wayland-de", "Slash"), Some("Minus"));
        assert_eq!(name("wayland-de", "Digit7"), Some("Digit7"));
        for key in ["Semicolon", "Minus", "Equal", "Backslash", "BracketRight"] {
            assert_eq!(name("wayland-de", key), None);
        }
        assert_eq!(name("wayland-fr", "KeyM"), Some("Comma"));
        assert_eq!(name("wayland-fr", "Digit1"), Some("Digit1"));
        assert_eq!(name("wayland-fr", "Digit6"), Some("Minus"));
        assert_eq!(name("wayland-cz", "Digit4"), Some("Digit4"));
        assert_eq!(name("wayland-cz", "IntlBackslash"), Some("Backslash"));
        assert_eq!(
            layouts["wayland-de"].typed["Semicolon"][0].types,
            ["ö", "Ö", "Dead", "Dead"]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn every_name_recorded_on_wayland_belongs_to_the_key_that_was_pressed() {
        for (layout, keyboard) in keyboards() {
            for (place, typed) in crate::wayland_keys::read(std::slice::from_ref(&keyboard)) {
                let Some(name) = typed[0].name else { continue };
                let symbol = keysym_of(name);
                let found = (0..5).find_map(|level| {
                    keyboard
                        .iter()
                        .find(|(_, symbols)| symbols.get(level) == Some(&symbol))
                });
                let pressed = crate::x11_keys::PLACES
                    .into_iter()
                    .find(|(_, code)| *code == place)
                    .map(|(keycode, _)| keycode);
                assert_eq!(
                    found.map(|(keycode, _)| *keycode),
                    pressed,
                    "{layout}: {place} recorded as {name}"
                );
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn keysym_of(name: &str) -> u32 {
        crate::x11_keys::unshifted_symbol(
            crate::x11_shortcuts::keysym(name.parse().unwrap()).unwrap(),
        )
    }

    #[cfg(target_os = "linux")]
    fn x11_layouts() -> BTreeMap<String, KeyLayout> {
        keyboards()
            .into_iter()
            .map(|(name, keyboard)| {
                const COLUMNS: usize = 7;
                let mut keysyms = vec![0; 248 * COLUMNS];
                for (keycode, levels) in keyboard {
                    let at = usize::from(keycode - 8) * COLUMNS;
                    let level = |index: usize| levels.get(index).copied().unwrap_or(0);
                    for (column, index) in [0, 1, 0, 1, 2, 3, 2].into_iter().enumerate() {
                        keysyms[at + column] = level(index);
                    }
                }
                (
                    format!("x11-{name}"),
                    x11::read(&mapping(&keysyms, COLUMNS)),
                )
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn x11_finds_the_keys_that_share_a_place() {
        let layouts = x11_layouts();
        let (de, fr, cz) = (&layouts["x11-de"], &layouts["x11-fr"], &layouts["x11-cz"]);
        assert_eq!(de.places["Equal"], de.places["0"]);
        assert_eq!(de.places["Semicolon"], de.places["Comma"]);
        assert_eq!(de.question, Some("Backslash"));
        assert_eq!(fr.places["Semicolon"], fr.places["Period"]);
        assert_eq!(fr.question, Some("Comma"));
        assert_eq!(cz.places["BracketLeft"], cz.places["Slash"]);
        assert_eq!(layouts["x11-us"].question, Some("Slash"));
        assert_eq!(layouts["x11-us"].places.len(), 47);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn x11_records_each_key_under_the_name_that_grabs_it() {
        let layouts = x11_layouts();
        let recorded = |layout: &str, key: &str| layouts[layout].recorded[key];
        for key in ["KeyY", "KeyZ", "Quote", "Semicolon", "Digit1", "Slash"] {
            assert_eq!(recorded("x11-us", key), Some(key));
        }
        assert_eq!(recorded("x11-de", "KeyY"), Some("KeyZ"));
        assert_eq!(recorded("x11-de", "KeyZ"), Some("KeyY"));
        assert_eq!(recorded("x11-de", "Slash"), Some("Minus"));
        assert_eq!(recorded("x11-de", "Comma"), Some("Comma"));
        assert_eq!(recorded("x11-de", "Digit7"), Some("Digit7"));
        for key in ["Semicolon", "Quote", "BracketLeft"] {
            assert_eq!(recorded("x11-de", key), None);
        }
        assert_eq!(recorded("x11-fr", "Digit1"), Some("Digit1"));
        assert_eq!(recorded("x11-fr", "KeyA"), Some("KeyQ"));
        assert_eq!(recorded("x11-fr", "Semicolon"), Some("KeyM"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn every_recorded_x11_name_grabs_the_key_that_was_pressed() {
        const INTL_BACKSLASH: u16 = 86;
        let layouts = x11_layouts();
        let short = |name: &'static str| name.trim_start_matches("Key").trim_start_matches("Digit");
        for (layout, keys) in &layouts {
            for (place, name) in &keys.recorded {
                let Some(name) = name else { continue };
                let pressed = layouts["x11-us"]
                    .places
                    .get(short(place))
                    .copied()
                    .unwrap_or(INTL_BACKSLASH);
                assert_eq!(
                    keys.places[short(name)],
                    pressed,
                    "{layout}: {place} recorded as {name}"
                );
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_setup_tests_use_the_layouts_these_keyboards_report() {
        let mut layouts = windows_layouts();
        layouts.extend(x11_layouts());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/test/keyLayouts.json");
        let reported = format!("{}\n", serde_json::to_string_pretty(&layouts).unwrap());
        if std::env::var_os("NIMBLE_WRITE_FIXTURES").is_some() {
            std::fs::write(path, &reported).unwrap();
        }
        assert_eq!(std::fs::read_to_string(path).unwrap(), reported);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn x11_labels_name_the_key_that_types_the_character() {
        let keys = [
            [u32::from(b'8'), u32::from(b'('), u32::from(b'[')],
            [0xf6, 0xd6, 0],
            [u32::from(b','), u32::from(b';'), 0],
            [u32::from(b'-'), u32::from(b'_'), 0],
        ]
        .concat();
        let layout = x11::read(&mapping(&keys, 3));
        assert_eq!(layout.labels["BracketLeft"], "8");
        assert_eq!(layout.labels["Comma"], ",");
        assert_eq!(layout.labels["Semicolon"], ",");
        assert!(layout.missing.contains(&"Slash"));
        assert!(!layout.missing.contains(&"Minus"));
    }
}
