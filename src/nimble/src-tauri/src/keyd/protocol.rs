//! Messages between Nimble and the helper: one JSON object per line over the
//! helper's Unix socket. Nimble sends which keys to match; the helper answers
//! only with which leader was used and whether keys Nimble asked for were
//! pressed, never with the keys that were typed.

use serde::{Deserialize, Serialize};

/// The socket the service listens on. systemd creates its folder.
pub const SOCKET: &str = "/run/nimble-keyd/socket";
/// The unit the deb and rpm packages install.
pub const UNIT: &str = "nimble-keyd.service";
/// Where the packages install the helper.
pub const HELPER: &str = "/usr/bin/nimble-keyd";
/// Nimble and its helper must come from the same release.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The helper gives the keyboard back when Nimble is quiet for this long.
/// With Nimble's main-thread check and the helper's 100 ms poll, a hung Nimble
/// loses the keyboard in under a second.
pub const QUIET_LIMIT_MS: u64 = 500;
/// Keys typed while a menu opens are held this long, then dropped.
pub const MENU_WAIT_MS: u64 = 1_000;
/// The helper exits with this code after the emergency keys, so systemd does
/// not start it again until the user turns it on.
pub const EMERGENCY_EXIT: i32 = 75;

/// The only keys a leader may use: Tab, Space, the right modifiers, Menu,
/// Insert, Pause, Scroll Lock, Caps Lock and F1 to F24. The helper drops any
/// other, so a client can never learn when a letter or digit is typed.
pub const LEADER_KEYS: &[u16] = &[
    15, 57, 126, 100, 97, 127, 58, 110, 119, 70, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88,
    183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194,
];
/// The only keys Hyper may use: Caps Lock and the modifiers.
pub const HYPER_KEYS: &[u16] = &[58, 126, 100, 97, 54, 29, 56, 125, 42];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Tap,
    Hold,
}

/// A leader key, by its Linux input key code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderKey {
    pub id: u32,
    pub key: u16,
    pub mode: Mode,
    pub hold_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuickPress {
    None,
    Escape,
    CapsLock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hyper {
    pub key: u16,
    pub quick_press: QuickPress,
    pub include_shift: bool,
    /// A Tap leader on the Hyper key, used for a quick press on its own.
    pub tap_leader: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub leaders: Vec<LeaderKey>,
    pub hyper: Option<Hyper>,
    /// Paused while Nimble records a key or the session is locked.
    pub paused: bool,
    /// While Nimble's menu is open, leader keys go to the menu.
    #[serde(default)]
    pub menu_open: bool,
}

impl Config {
    /// Drops leader and Hyper keys outside the allowed sets.
    pub fn allowed(mut self) -> Self {
        self.leaders
            .retain(|leader| LEADER_KEYS.contains(&leader.key));
        self.hyper = self.hyper.filter(|hyper| HYPER_KEYS.contains(&hyper.key));
        self
    }

    pub fn captures(&self) -> bool {
        !self.paused && (!self.leaders.is_empty() || self.hyper.is_some())
    }
}

pub const MOST_LEFT: u32 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "key",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Keys {
    Paste,
    Left { count: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Request {
    Press {
        id: u64,
        keys: Keys,
    },
    Hello {
        version: String,
    },
    Configure {
        config: Config,
    },
    /// Nimble's menu has opened, so keys held for it can be replayed.
    MenuOpen,
    /// Nimble is still responding.
    Ping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Pressed {
        id: u64,
        done: bool,
    },
    Ready {
        version: String,
    },
    /// A different release of the helper is running. It exits so systemd
    /// starts the installed one.
    Restarting {
        version: String,
    },
    Leader {
        id: u32,
    },
    /// The helper is not capturing, with the reason to show.
    Released {
        reason: String,
    },
    Captured,
}

pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    let mut line = serde_json::to_vec(message).unwrap_or_default();
    line.push(b'\n');
    line
}

pub fn decode<'a, T: Deserialize<'a>>(line: &'a [u8]) -> Option<T> {
    serde_json::from_slice(line).ok()
}

/// Splits complete lines off a read buffer. Lines longer than `limit` are
/// dropped, so a client cannot make the helper hold unbounded memory.
pub fn take_lines(buffer: &mut Vec<u8>, limit: usize) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    while let Some(end) = buffer.iter().position(|&byte| byte == b'\n') {
        let line: Vec<u8> = buffer.drain(..=end).collect();
        lines.push(line[..end].to_vec());
    }
    if buffer.len() > limit {
        buffer.clear();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip_as_single_lines() {
        let request = Request::Configure {
            config: Config {
                leaders: vec![LeaderKey {
                    id: 2,
                    key: 15,
                    mode: Mode::Hold,
                    hold_ms: 300,
                }],
                hyper: Some(Hyper {
                    key: 58,
                    quick_press: QuickPress::Escape,
                    include_shift: true,
                    tap_leader: None,
                }),
                paused: false,
                menu_open: false,
            },
        };
        let mut buffer = encode(&request);
        buffer.extend(encode(&Event::Leader { id: 2 }));
        buffer.extend(b"{\"kind\":\"pi");
        let lines = take_lines(&mut buffer, 64 * 1024);
        assert_eq!(lines.len(), 2);
        assert_eq!(decode::<Request>(&lines[0]), Some(request));
        assert_eq!(decode::<Event>(&lines[1]), Some(Event::Leader { id: 2 }));
        assert_eq!(buffer, b"{\"kind\":\"pi");
        buffer.extend(b"ng\"}\n");
        let lines = take_lines(&mut buffer, 64 * 1024);
        assert_eq!(decode::<Request>(&lines[0]), Some(Request::Ping));
    }

    #[test]
    fn letters_digits_and_other_keys_are_never_matched() {
        let leader = |key| LeaderKey {
            id: u32::from(key),
            key,
            mode: Mode::Tap,
            hold_ms: 0,
        };
        let hyper = |key| Hyper {
            key,
            quick_press: QuickPress::None,
            include_shift: false,
            tap_leader: None,
        };
        // A (30), Z (44), 1 (2) and Enter (28) would let a client log typing.
        let config = Config {
            leaders: [15, 30, 44, 2, 28, 59].map(leader).to_vec(),
            hyper: Some(hyper(30)),
            ..Config::default()
        }
        .allowed();
        assert_eq!(
            config.leaders.iter().map(|l| l.key).collect::<Vec<_>>(),
            [15, 59]
        );
        assert!(config.hyper.is_none());
        let caps = Config {
            hyper: Some(hyper(58)),
            ..Config::default()
        }
        .allowed();
        assert!(caps.hyper.is_some());
    }

    #[test]
    fn nimble_can_press_only_shift_insert_and_left() {
        for line in [
            r#"{"kind":"press","id":1,"keys":{"key":"enter"}}"#,
            r#"{"kind":"press","id":1,"keys":{"key":"left"}}"#,
            r#"{"kind":"press","id":1,"keys":30}"#,
        ] {
            assert_eq!(decode::<Request>(line.as_bytes()), None, "{line}");
        }
        for keys in [Keys::Paste, Keys::Left { count: 3 }] {
            let request = Request::Press { id: 1, keys };
            assert_eq!(
                decode::<Request>(encode(&request).trim_ascii_end()),
                Some(request)
            );
        }
    }

    #[test]
    fn an_overlong_line_is_dropped() {
        let mut buffer = vec![b'x'; 100];
        assert!(take_lines(&mut buffer, 64).is_empty());
        assert!(buffer.is_empty());
    }

    #[test]
    fn a_paused_or_empty_config_captures_nothing() {
        assert!(!Config::default().captures());
        let config = Config {
            leaders: vec![LeaderKey {
                id: 0,
                key: 15,
                mode: Mode::Tap,
                hold_ms: 0,
            }],
            ..Config::default()
        };
        assert!(config.captures());
        assert!(
            !Config {
                paused: true,
                ..config
            }
            .captures()
        );
    }
}
