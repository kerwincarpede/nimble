//! Tap, Hold and Hyper on Wayland through the opt-in keyboard helper.
//!
//! The helper grabs the keyboards and tells Nimble only which leader was used.
//! Nimble sends it the keys to match, says when a menu has opened so held keys
//! can be replayed into it, and pings it so a hung Nimble loses the keyboard.

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use tauri_plugin_global_shortcut::Code;

use super::super::hyper::{HyperKey, QuickPress as HyperQuickPress};
use super::super::model::TriggerMode;
use super::{Driver, lock};
use crate::keyd::protocol::{
    Config, Event, Hyper, LeaderKey, Mode, QuickPress, Request, SOCKET, VERSION, decode, encode,
};
use crate::keyd::setup::{self, HelperState};

const PING_EVERY: Duration = Duration::from_millis(250);
const RETRY_EVERY: Duration = Duration::from_secs(2);

/// The Linux input key code for each key Nimble can capture.
pub fn evdev_code(code: Code) -> Option<u16> {
    Some(match code {
        Code::Tab => 15,
        Code::Space => 57,
        Code::MetaRight => 126,
        Code::MetaLeft => 125,
        Code::AltRight => 100,
        Code::AltLeft => 56,
        Code::ControlRight => 97,
        Code::ControlLeft => 29,
        Code::ShiftRight => 54,
        Code::ShiftLeft => 42,
        Code::ContextMenu => 127,
        Code::CapsLock => 58,
        Code::Insert => 110,
        Code::Pause => 119,
        Code::ScrollLock => 70,
        Code::F1 => 59,
        Code::F2 => 60,
        Code::F3 => 61,
        Code::F4 => 62,
        Code::F5 => 63,
        Code::F6 => 64,
        Code::F7 => 65,
        Code::F8 => 66,
        Code::F9 => 67,
        Code::F10 => 68,
        Code::F11 => 87,
        Code::F12 => 88,
        Code::F13 => 183,
        Code::F14 => 184,
        Code::F15 => 185,
        Code::F16 => 186,
        Code::F17 => 187,
        Code::F18 => 188,
        Code::F19 => 189,
        Code::F20 => 190,
        Code::F21 => 191,
        Code::F22 => 192,
        Code::F23 => 193,
        Code::F24 => 194,
        _ => return None,
    })
}

/// The helper's config for the current rules, and each leader id's menu path.
pub(super) fn config(
    bindings: &[super::LeaderTrigger],
    hyper: Option<super::HyperRuntime>,
    paused: bool,
) -> (Config, Vec<Vec<String>>) {
    let hyper_key = hyper.and_then(|hyper| evdev_code(hyper.key.code()));
    let mut paths = Vec::new();
    let mut leaders = Vec::new();
    let mut tap_leader = None;
    for trigger in bindings {
        let Some(key) = super::native_code(&trigger.key).and_then(evdev_code) else {
            continue;
        };
        let id = paths.len() as u32;
        paths.push(trigger.path.clone());
        if Some(key) == hyper_key {
            if trigger.mode == TriggerMode::Tap {
                tap_leader = Some(id);
            }
            continue;
        }
        leaders.push(LeaderKey {
            id,
            key,
            mode: if trigger.mode == TriggerMode::Hold {
                Mode::Hold
            } else {
                Mode::Tap
            },
            hold_ms: trigger.hold_ms,
        });
    }
    let hyper = hyper.zip(hyper_key).map(|(hyper, key)| Hyper {
        key,
        quick_press: match hyper.quick_press {
            HyperQuickPress::None => QuickPress::None,
            HyperQuickPress::Escape => QuickPress::Escape,
            HyperQuickPress::CapsLock => QuickPress::CapsLock,
        },
        include_shift: hyper.include_shift,
        tap_leader: (hyper.key == HyperKey::CapsLock)
            .then_some(tap_leader)
            .flatten(),
    });
    leaders.sort_by_key(|leader| leader.id);
    (
        Config {
            leaders,
            hyper,
            paused,
        },
        paths,
    )
}

fn unavailable_reason() -> String {
    match setup::state() {
        HelperState::Unavailable { reason } => reason,
        HelperState::Off => {
            "Wayland doesn't let apps capture key holds. Turn on the keyboard helper in Settings to use Tap, Hold and Hyper.".into()
        }
        HelperState::On => "The keyboard helper isn't answering yet.".into(),
    }
}

pub(super) fn start(driver: Driver) {
    super::x11::observe_session_lock(driver.clone());
    std::thread::spawn(move || {
        loop {
            match UnixStream::connect(SOCKET) {
                Ok(stream) => {
                    let reason = run(&driver, stream);
                    driver.capability(false, Some(reason));
                }
                Err(_) => driver.capability(false, Some(unavailable_reason())),
            }
            std::thread::sleep(RETRY_EVERY);
        }
    });
}

/// Talks to the helper until it goes away, then says why.
fn run(driver: &Driver, stream: UnixStream) -> String {
    let _ = stream.set_read_timeout(Some(PING_EVERY));
    let Ok(mut writer) = stream.try_clone() else {
        return unavailable_reason();
    };
    let mut reader = BufReader::new(stream);
    let mut send = |request: &Request| writer.write_all(&encode(request)).is_ok();
    if !send(&Request::Hello {
        version: VERSION.into(),
    }) {
        return unavailable_reason();
    }
    let mut sent: Option<Config> = None;
    let mut paths = Vec::new();
    let mut menu_open = false;
    let mut pinged = Instant::now();
    let mut ready = false;
    let mut line = Vec::new();
    loop {
        let (mut bindings, hyper, paused, open, generation) = {
            let rules = lock(&driver.input.rules);
            (
                rules.bindings.values().cloned().collect::<Vec<_>>(),
                rules.hyper,
                rules.paused
                    || driver
                        .input
                        .screen_locked
                        .load(std::sync::atomic::Ordering::Relaxed),
                rules.menu_open,
                rules.cancelled,
            )
        };
        bindings.sort_by(|a, b| a.key.cmp(&b.key));
        let (next, next_paths) = config(&bindings, hyper, paused);
        if ready && sent.as_ref() != Some(&next) {
            if !send(&Request::Configure {
                config: next.clone(),
            }) {
                return unavailable_reason();
            }
            sent = Some(next);
            paths = next_paths;
        }
        if open && !menu_open && !send(&Request::MenuOpen) {
            return unavailable_reason();
        }
        menu_open = open;
        if pinged.elapsed() >= PING_EVERY {
            if !send(&Request::Ping) {
                return unavailable_reason();
            }
            pinged = Instant::now();
        }
        // A read that times out keeps what it got, so `line` lives across turns.
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return unavailable_reason(),
            Ok(_) if line.last() != Some(&b'\n') => continue,
            Ok(_) => {}
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                continue;
            }
            Err(_) => return unavailable_reason(),
        }
        let event = decode::<Event>(line.trim_ascii_end());
        line.clear();
        match event {
            Some(Event::Ready { .. }) => {
                ready = true;
                driver.capability(true, None);
            }
            Some(Event::Restarting { .. }) => return "The keyboard helper is restarting.".into(),
            Some(Event::Leader { id }) => {
                if let Some(path) = paths.get(id as usize) {
                    driver.open(Some(path.clone()), generation);
                }
            }
            Some(Event::Released { reason }) if !ready => return reason,
            Some(Event::Released { .. } | Event::Captured) | None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::hyper::{HyperKey, QuickPress as HyperQuickPress};
    use super::super::super::model::{LeaderTrigger, NATIVE_CODES, TriggerMode};
    use super::super::HyperRuntime;
    use super::*;

    #[test]
    fn every_capturable_key_has_a_linux_key_code() {
        for &code in NATIVE_CODES {
            assert!(evdev_code(code).is_some(), "{code}");
        }
        for key in [
            HyperKey::CapsLock,
            HyperKey::RightCommand,
            HyperKey::RightOption,
            HyperKey::RightControl,
            HyperKey::RightShift,
            HyperKey::LeftControl,
            HyperKey::LeftOption,
            HyperKey::LeftCommand,
            HyperKey::LeftShift,
        ] {
            assert!(evdev_code(key.code()).is_some(), "{key:?}");
        }
    }

    #[test]
    fn the_helper_matches_leaders_by_key_and_a_caps_lock_tap_through_hyper() {
        let trigger = |key: &str, mode, path: &str| LeaderTrigger {
            key: key.into(),
            mode,
            path: vec![path.into()],
            hold_ms: 250,
        };
        let bindings = [
            trigger("Tab", TriggerMode::Hold, "tab"),
            trigger("CapsLock", TriggerMode::Tap, "caps"),
        ];
        let hyper = HyperRuntime {
            key: HyperKey::CapsLock,
            quick_press: HyperQuickPress::None,
            include_shift: true,
            secure_input: false,
        };
        let (config, paths) = config(&bindings, Some(hyper), false);
        assert_eq!(
            config.leaders,
            [LeaderKey {
                id: 0,
                key: 15,
                mode: Mode::Hold,
                hold_ms: 250
            }]
        );
        let hyper = config.hyper.expect("hyper");
        assert_eq!((hyper.key, hyper.tap_leader), (58, Some(1)));
        assert_eq!(paths[1], ["caps"]);

        let (plain, _) = config_without_hyper(&bindings);
        assert_eq!(plain.leaders.len(), 2);
        assert!(plain.hyper.is_none());
    }

    fn config_without_hyper(bindings: &[LeaderTrigger]) -> (Config, Vec<Vec<String>>) {
        config(bindings, None, false)
    }
}
