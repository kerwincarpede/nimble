use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyLayout {
    pub labels: BTreeMap<&'static str, String>,
    pub missing: Vec<&'static str>,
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

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const NEEDED_TO_TYPE: &str = "@[]{}\\|";

fn printable(character: char) -> Option<String> {
    (!character.is_control() && !character.is_whitespace())
        .then(|| character.to_uppercase().collect())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn needs_modifier(plain: &str, modified: &str) -> bool {
    NEEDED_TO_TYPE
        .chars()
        .any(|wanted| !plain.contains(wanted) && modified.contains(wanted))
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
    let layout = if crate::leader::menu::wayland() {
        KeyLayout::default()
    } else {
        x11::current().unwrap_or_default()
    };
    KeyLayout {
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
mod macos {
    use std::ffi::c_void;

    use core_foundation::base::{CFRelease, TCFType};
    use core_foundation::data::{CFData, CFDataRef};
    use core_foundation::string::CFStringRef;

    use super::{KeyLayout, PUNCTUATION, needs_modifier, printable};

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: CFStringRef;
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

    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;
    const SHIFT: u32 = 2;
    const OPTION: u32 = 8;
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
            _ => return None,
        })
    }

    fn typed(layout: &[u8], key: u16, modifiers: u32) -> String {
        let mut dead = 0;
        let mut length = 0;
        let mut out = [0_u16; 4];
        let status = unsafe {
            UCKeyTranslate(
                layout.as_ptr(),
                key,
                DISPLAY,
                modifiers,
                u32::from(LMGetKbdType()),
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

    pub(super) fn current() -> Option<KeyLayout> {
        let data = unsafe {
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return None;
            }
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            let data = (!data.is_null()).then(|| CFData::wrap_under_get_rule(data as CFDataRef));
            CFRelease(source);
            data?
        };
        let layout = data.bytes();
        let all = |modifiers: &[u32]| -> String {
            modifiers
                .iter()
                .flat_map(|modifier| TYPING_KEYS.map(|key| typed(layout, key, *modifier)))
                .collect()
        };
        Some(KeyLayout {
            labels: PUNCTUATION
                .into_iter()
                .filter_map(|name| {
                    let character = typed(layout, code(name)?, 0).chars().next()?;
                    Some((name, printable(character)?))
                })
                .collect(),
            missing: Vec::new(),
            modifier_types: needs_modifier(&all(&[0, SHIFT]), &all(&[OPTION, OPTION | SHIFT])),
            question: PUNCTUATION
                .into_iter()
                .find(|name| code(name).is_some_and(|key| typed(layout, key, SHIFT) == "?")),
            gnome: false,
        })
    }
}

#[cfg(target_os = "windows")]
mod windows_keys {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, MAPVK_VK_TO_CHAR, MapVirtualKeyExW, VkKeyScanExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    use super::{KeyLayout, PUNCTUATION, printable};

    const SHIFT: u8 = 1;
    const CONTROL_AND_ALT: u8 = 6;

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
            _ => return None,
        })
    }

    pub(super) fn current() -> KeyLayout {
        let layout =
            unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
        let character = |name| {
            let typed =
                unsafe { MapVirtualKeyExW(virtual_key(name)?, MAPVK_VK_TO_CHAR, Some(layout)) };
            printable(char::from_u32(typed & 0xffff)?)
        };
        let labels = PUNCTUATION
            .into_iter()
            .filter_map(|name| Some((name, character(name)?)))
            .collect();
        let modifier_types = (0x21_u16..0x250).chain([0x20ac]).any(|character| {
            let scan = unsafe { VkKeyScanExW(character, layout) };
            scan != -1 && scan.to_be_bytes()[0] & CONTROL_AND_ALT == CONTROL_AND_ALT
        });
        let question = unsafe { VkKeyScanExW(u16::from(b'?'), layout) };
        let question = PUNCTUATION.into_iter().find(|name| {
            let [held, key] = question.to_be_bytes();
            held == SHIFT && virtual_key(name) == Some(u32::from(key))
        });
        KeyLayout {
            labels,
            missing: Vec::new(),
            modifier_types,
            question,
            gnome: false,
        }
    }
}

#[cfg(target_os = "linux")]
mod x11 {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;

    use super::{KeyLayout, PUNCTUATION, printable};

    pub(super) fn current() -> Option<KeyLayout> {
        let (connection, _) = x11rb::connect(None).ok()?;
        let setup = connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = connection
            .get_keyboard_mapping(first, last - first + 1)
            .ok()?
            .reply()
            .ok()?;
        Some(read(
            &mapping.keysyms,
            usize::from(mapping.keysyms_per_keycode),
        ))
    }

    fn keysym(name: &str) -> Option<u32> {
        Some(u32::from(match name {
            "BracketLeft" => b'[',
            "BracketRight" => b']',
            "Semicolon" => b';',
            "Quote" => b'\'',
            "Backquote" => b'`',
            "Comma" => b',',
            "Period" => b'.',
            "Slash" => b'/',
            "Backslash" => b'\\',
            "Minus" => b'-',
            "Equal" => b'=',
            _ => return None,
        }))
    }

    fn character(keysym: u32) -> Option<char> {
        match keysym {
            0x20..=0xff => char::from_u32(keysym),
            0x0100_0000..=0x0110_ffff => char::from_u32(keysym - 0x0100_0000),
            0xfe50 => Some('`'),
            0xfe51 => Some('´'),
            0xfe52 => Some('^'),
            0xfe53 => Some('~'),
            0xfe57 => Some('¨'),
            _ => None,
        }
    }

    pub(super) fn read(keysyms: &[u32], columns: usize) -> KeyLayout {
        let mut layout = KeyLayout::default();
        for name in PUNCTUATION {
            let Some(wanted) = keysym(name) else {
                continue;
            };
            let key = (0..columns).find_map(|column| {
                keysyms
                    .chunks_exact(columns)
                    .find(|key| key[column] == wanted)
            });
            match key {
                Some(key) => {
                    if let Some(label) = character(key[0]).and_then(printable) {
                        layout.labels.insert(name, label);
                    }
                }
                None => layout.missing.push(name),
            }
        }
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
        assert_eq!(printable(';').as_deref(), Some(";"));
        assert_eq!(printable(' '), None);
        assert_eq!(printable('\0'), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn gnome_is_found_among_the_session_s_desktops() {
        assert!(names_gnome("ubuntu:GNOME"));
        assert!(!names_gnome("KDE"));
        assert!(!names_gnome("X-GNOME-Lookalike"));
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
        let layout = x11::read(&keys, 3);
        assert_eq!(layout.labels["BracketLeft"], "8");
        assert_eq!(layout.labels["Comma"], ",");
        assert_eq!(layout.labels["Semicolon"], ",");
        assert!(layout.missing.contains(&"Slash"));
        assert!(!layout.missing.contains(&"Minus"));
    }
}
