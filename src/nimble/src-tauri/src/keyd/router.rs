//! Decides what happens to each key while the helper holds the keyboard.
//!
//! Every key Nimble did not ask for is replayed unchanged. A leader key pressed
//! on its own waits: released (Tap) or held long enough (Hold), it tells Nimble
//! which leader was used; pressed with another key, it is replayed first so the
//! chord still works. A right modifier leader also opens on a quick tap, and
//! waits even while a typed key is still on its way up. Apps see it go down at
//! once, so a click keeps it, and a key that types nothing is tapped before it
//! comes up, so the desktop doesn't take it for a press of its own. A click or
//! scroll while a leader waits keeps the menu closed. Keys typed while
//! Nimble's menu opens are held, replayed once it is open, or dropped after a
//! second.

use std::collections::{BTreeSet, HashSet};
use std::time::{Duration, Instant};

use super::protocol::{Config, Hyper, LeaderKey, MENU_WAIT_MS, Mode, QuickPress};

pub const KEY_ESC: u16 = 1;
pub const KEY_LEFTCTRL: u16 = 29;
pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_RIGHTSHIFT: u16 = 54;
pub const KEY_LEFTALT: u16 = 56;
pub const KEY_CAPSLOCK: u16 = 58;
pub const KEY_LEFTMETA: u16 = 125;
pub const KEY_RIGHTCTRL: u16 = 97;
pub const KEY_RIGHTALT: u16 = 100;
pub const KEY_RIGHTMETA: u16 = 126;
pub const KEY_UNKNOWN: u16 = 240;
const RIGHT_MODIFIERS: [u16; 3] = [KEY_RIGHTCTRL, KEY_RIGHTALT, KEY_RIGHTMETA];
const MODIFIERS: [u16; 8] = [
    KEY_LEFTCTRL,
    KEY_RIGHTCTRL,
    KEY_LEFTSHIFT,
    KEY_RIGHTSHIFT,
    KEY_LEFTALT,
    KEY_RIGHTALT,
    KEY_LEFTMETA,
    KEY_RIGHTMETA,
];

/// A quick press of the Hyper key is at most this long.
const QUICK_PRESS: Duration = Duration::from_millis(300);
const RELEASED: i32 = 0;
const PRESSED: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Send this key event through the virtual keyboard.
    Emit { code: u16, value: i32 },
    /// Tell Nimble this leader was used.
    Leader(u32),
    /// Both Shift keys and Escape are down: give the keyboard back for good.
    Emergency,
}

struct Pending {
    leader: LeaderKey,
    at: Instant,
}

struct MenuWait {
    since: Instant,
    held: Vec<(u16, i32)>,
    pressed: HashSet<u16>,
}

#[derive(Default)]
struct HyperHeld {
    at: Option<Instant>,
    chorded: bool,
    modifiers: Vec<u16>,
}

#[derive(Default)]
pub struct Router {
    config: Config,
    down: HashSet<u16>,
    emitted: BTreeSet<u16>,
    swallowed: HashSet<u16>,
    pending: Option<Pending>,
    menu: Option<MenuWait>,
    hyper: HyperHeld,
}

impl Router {
    #[must_use]
    pub fn configure(&mut self, config: Config) -> Vec<Output> {
        let mut out = Vec::new();
        let config = config.allowed();
        if self.config == config {
            return out;
        }
        let moved = self.config.hyper.as_ref().map(|hyper| hyper.key)
            != config.hyper.as_ref().map(|hyper| hyper.key);
        if moved && self.hyper.at.is_some() {
            if let Some(hyper) = &self.config.hyper {
                self.swallowed.insert(hyper.key);
            }
            self.lift_hyper(&mut out);
        }
        self.config = config;
        if let Some(pending) = self.pending.take() {
            self.lift_unused(pending.leader.key, &mut out);
            self.swallowed.insert(pending.leader.key);
        }
        out
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn any_modifier(keys: &[u16]) -> bool {
        keys.iter().any(|key| MODIFIERS.contains(key))
    }

    pub fn holds_modifier(&self) -> bool {
        MODIFIERS
            .iter()
            .any(|key| self.down.contains(key) || self.emitted.contains(key))
    }

    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    pub fn pointer_used(&mut self) -> Vec<Output> {
        let mut out = Vec::new();
        self.pass_waiting_leader(&mut out);
        out
    }

    /// The soonest time `tick` has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        let hold = self.pending.as_ref().and_then(|pending| {
            (pending.leader.mode == Mode::Hold)
                .then(|| pending.at + Duration::from_millis(pending.leader.hold_ms))
        });
        let menu = self
            .menu
            .as_ref()
            .map(|menu| menu.since + Duration::from_millis(MENU_WAIT_MS));
        hold.into_iter().chain(menu).min()
    }

    pub fn key(&mut self, code: u16, value: i32, now: Instant) -> Vec<Output> {
        let mut out = Vec::new();
        match value {
            PRESSED => {
                self.down.insert(code);
                if [KEY_LEFTSHIFT, KEY_RIGHTSHIFT, KEY_ESC]
                    .iter()
                    .all(|key| self.down.contains(key))
                {
                    out.extend(self.release_all());
                    out.push(Output::Emergency);
                    return out;
                }
            }
            RELEASED => {
                self.down.remove(&code);
            }
            _ => {}
        }
        if self.swallowed.contains(&code) {
            if value == RELEASED {
                self.swallowed.remove(&code);
            }
            return out;
        }
        if let Some(hyper) = self.config.hyper.clone()
            && hyper.key == code
            && (self.hyper.at.is_some() || !self.emitted.contains(&code))
        {
            self.hyper_key(&hyper, value, now, &mut out);
            return out;
        }
        if self.hyper.at.is_some() && value == PRESSED {
            self.hyper_chord(&mut out);
        }
        if let Some(menu) = &mut self.menu {
            if value == PRESSED {
                menu.pressed.insert(code);
            }
            if menu.pressed.contains(&code) {
                menu.held.push((code, value));
                return out;
            }
            self.emit(code, value, &mut out);
            return out;
        }
        if let Some(pending) = &self.pending {
            if pending.leader.key == code {
                if value == RELEASED {
                    let Some(pending) = self.pending.take() else {
                        return out;
                    };
                    let held = Duration::from_millis(pending.leader.hold_ms);
                    if pending.leader.mode == Mode::Tap
                        || RIGHT_MODIFIERS.contains(&code)
                        || now >= pending.at + held
                    {
                        self.lift_unused(code, &mut out);
                        self.fire(pending.leader.id, now, &mut out);
                    } else {
                        self.emit(code, PRESSED, &mut out);
                        self.emit(code, RELEASED, &mut out);
                    }
                }
                return out;
            }
            if value == PRESSED {
                self.pass_waiting_leader(&mut out);
            }
        } else if value == PRESSED
            && !self.config.menu_open
            && self.alone(code)
            && self.hyper.at.is_none()
            && let Some(leader) = self.leader(code)
        {
            self.pending = Some(Pending { leader, at: now });
            if RIGHT_MODIFIERS.contains(&code) {
                self.emit(code, PRESSED, &mut out);
            }
            return out;
        }
        self.emit(code, value, &mut out);
        out
    }

    /// Fires a held leader once its time is up, and drops keys a menu never
    /// took.
    pub fn tick(&mut self, now: Instant) -> Vec<Output> {
        let mut out = Vec::new();
        if let Some(pending) = &self.pending
            && pending.leader.mode == Mode::Hold
            && now >= pending.at + Duration::from_millis(pending.leader.hold_ms)
        {
            let (id, key) = (pending.leader.id, pending.leader.key);
            self.pending = None;
            self.lift_unused(key, &mut out);
            self.swallowed.insert(key);
            self.fire(id, now, &mut out);
        }
        if let Some(menu) = &self.menu
            && now >= menu.since + Duration::from_millis(MENU_WAIT_MS)
        {
            let menu = self.menu.take().into_iter().flat_map(|menu| menu.pressed);
            let still_down: Vec<u16> = menu.filter(|key| self.down.contains(key)).collect();
            self.swallowed.extend(still_down);
        }
        out
    }

    /// Nimble's menu has focus, so the keys typed meanwhile go to it.
    pub fn menu_open(&mut self) -> Vec<Output> {
        let mut out = Vec::new();
        if let Some(menu) = self.menu.take() {
            for (code, value) in menu.held {
                self.emit(code, value, &mut out);
            }
        }
        out
    }

    /// Lifts every key the virtual keyboard holds, before the grab ends.
    pub fn release_all(&mut self) -> Vec<Output> {
        let out = self
            .emitted
            .iter()
            .map(|&code| Output::Emit {
                code,
                value: RELEASED,
            })
            .collect();
        self.emitted.clear();
        self.pending = None;
        self.menu = None;
        self.hyper = HyperHeld::default();
        self.swallowed = self.down.clone();
        out
    }

    /// Forgets keys after the grab is taken again.
    pub fn reset(&mut self, down: impl IntoIterator<Item = u16>) {
        self.down = down.into_iter().collect();
        self.swallowed = self.down.clone();
        self.emitted.clear();
        self.pending = None;
        self.menu = None;
        self.hyper = HyperHeld::default();
    }

    fn alone(&self, code: u16) -> bool {
        if RIGHT_MODIFIERS.contains(&code) {
            !self
                .down
                .iter()
                .any(|other| *other != code && MODIFIERS.contains(other))
        } else {
            self.down.len() == 1
        }
    }

    fn leader(&self, code: u16) -> Option<LeaderKey> {
        self.config
            .leaders
            .iter()
            .find(|leader| leader.key == code)
            .cloned()
    }

    fn pass_waiting_leader(&mut self, out: &mut Vec<Output>) {
        if let Some(pending) = self.pending.take()
            && !self.emitted.contains(&pending.leader.key)
        {
            self.emit(pending.leader.key, PRESSED, out);
        }
    }

    fn lift_unused(&mut self, key: u16, out: &mut Vec<Output>) {
        if self.emitted.contains(&key) {
            self.tap(KEY_UNKNOWN, out);
            self.emit(key, RELEASED, out);
        }
    }

    fn fire(&mut self, id: u32, now: Instant, out: &mut Vec<Output>) {
        out.push(Output::Leader(id));
        self.menu = Some(MenuWait {
            since: now,
            held: Vec::new(),
            pressed: HashSet::new(),
        });
    }

    fn emit(&mut self, code: u16, value: i32, out: &mut Vec<Output>) {
        match value {
            PRESSED => {
                self.emitted.insert(code);
            }
            RELEASED => {
                self.emitted.remove(&code);
            }
            _ => {}
        }
        out.push(Output::Emit { code, value });
    }

    fn hyper_key(&mut self, hyper: &Hyper, value: i32, now: Instant, out: &mut Vec<Output>) {
        match value {
            PRESSED if self.hyper.at.is_none() => {
                self.hyper = HyperHeld {
                    at: Some(now),
                    ..HyperHeld::default()
                };
            }
            RELEASED => {
                let held = self.lift_hyper(out);
                let quick = held
                    .at
                    .is_some_and(|at| now.saturating_duration_since(at) <= QUICK_PRESS);
                if held.chorded || !quick {
                    return;
                }
                match (hyper.quick_press, hyper.tap_leader) {
                    (QuickPress::Escape, _) => self.tap(KEY_ESC, out),
                    (QuickPress::CapsLock, _) => self.tap(KEY_CAPSLOCK, out),
                    // An open menu takes the key, as on X11.
                    (QuickPress::None, Some(id)) if !self.config.menu_open => {
                        self.fire(id, now, out);
                    }
                    (QuickPress::None, _) => {}
                }
            }
            _ => {}
        }
    }

    fn lift_hyper(&mut self, out: &mut Vec<Output>) -> HyperHeld {
        let mut held = std::mem::take(&mut self.hyper);
        for code in held.modifiers.drain(..).rev() {
            self.emit(code, RELEASED, out);
        }
        held
    }

    fn hyper_chord(&mut self, out: &mut Vec<Output>) {
        self.hyper.chorded = true;
        if !self.hyper.modifiers.is_empty() {
            return;
        }
        let include_shift = self
            .config
            .hyper
            .as_ref()
            .is_some_and(|hyper| hyper.include_shift);
        let mut modifiers = vec![KEY_LEFTCTRL, KEY_LEFTALT, KEY_LEFTMETA];
        if include_shift {
            modifiers.push(KEY_LEFTSHIFT);
        }
        for &code in &modifiers {
            if !self.emitted.contains(&code) {
                self.emit(code, PRESSED, out);
                self.hyper.modifiers.push(code);
            }
        }
    }

    fn tap(&mut self, code: u16, out: &mut Vec<Output>) {
        self.emit(code, PRESSED, out);
        self.emit(code, RELEASED, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyd::protocol::{Hyper, LeaderKey, Mode, QuickPress};

    const TAB: u16 = 15;
    const A: u16 = 30;
    const B: u16 = 48;
    const F1: u16 = 59;

    fn emit(code: u16, value: i32) -> Output {
        Output::Emit { code, value }
    }

    fn router(leaders: Vec<LeaderKey>, hyper: Option<Hyper>) -> Router {
        let mut router = Router::default();
        let released = router.configure(Config {
            leaders,
            hyper,
            ..Config::default()
        });
        assert!(released.is_empty());
        router
    }

    fn tap(id: u32, key: u16) -> LeaderKey {
        LeaderKey {
            id,
            key,
            mode: Mode::Tap,
            hold_ms: 0,
        }
    }

    fn hold(id: u32, key: u16, hold_ms: u64) -> LeaderKey {
        LeaderKey {
            id,
            key,
            mode: Mode::Hold,
            hold_ms,
        }
    }

    #[test]
    fn keys_nimble_did_not_ask_for_pass_unchanged() {
        let mut router = router(vec![tap(1, F1)], None);
        let now = Instant::now();
        assert_eq!(router.key(A, 1, now), [emit(A, 1)]);
        assert_eq!(router.key(A, 2, now), [emit(A, 2)]);
        assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
    }

    #[test]
    fn a_tapped_leader_opens_and_its_key_never_reaches_apps() {
        let mut router = router(vec![tap(7, F1)], None);
        let now = Instant::now();
        assert!(router.key(F1, 1, now).is_empty());
        assert!(router.key(F1, 2, now).is_empty());
        assert_eq!(router.key(F1, 0, now), [Output::Leader(7)]);
    }

    #[test]
    fn a_leader_pressed_with_another_key_keeps_the_chord() {
        let mut router = router(vec![tap(1, TAB)], None);
        let now = Instant::now();
        assert!(router.key(TAB, 1, now).is_empty());
        assert_eq!(router.key(A, 1, now), [emit(TAB, 1), emit(A, 1)]);
        assert_eq!(router.key(TAB, 0, now), [emit(TAB, 0)]);
        assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
    }

    #[test]
    fn a_leader_after_a_modifier_is_a_plain_shortcut() {
        let mut router = router(vec![tap(1, TAB)], None);
        let now = Instant::now();
        router.key(KEY_LEFTALT, 1, now);
        assert_eq!(router.key(TAB, 1, now), [emit(TAB, 1)]);
        assert_eq!(router.key(TAB, 0, now), [emit(TAB, 0)]);
    }

    #[test]
    fn a_short_hold_replays_the_key_and_a_long_one_opens_the_leader() {
        let mut router = router(vec![hold(3, TAB, 300)], None);
        let start = Instant::now();
        router.key(TAB, 1, start);
        assert!(router.tick(start + Duration::from_millis(299)).is_empty());
        assert_eq!(
            router.key(TAB, 0, start + Duration::from_millis(299)),
            [emit(TAB, 1), emit(TAB, 0)]
        );

        router.key(TAB, 1, start);
        assert_eq!(router.deadline(), Some(start + Duration::from_millis(300)));
        assert_eq!(
            router.tick(start + Duration::from_millis(300)),
            [Output::Leader(3)]
        );
        assert!(router.key(TAB, 2, start).is_empty());
        assert!(router.key(TAB, 0, start).is_empty());
    }

    fn opened_unused(key: u16, leader: u32) -> [Output; 4] {
        [
            emit(KEY_UNKNOWN, 1),
            emit(KEY_UNKNOWN, 0),
            emit(key, 0),
            Output::Leader(leader),
        ]
    }

    #[test]
    fn a_quick_tap_of_a_held_right_modifier_opens_its_leader() {
        let mut router = router(vec![hold(4, KEY_RIGHTMETA, 300)], None);
        let start = Instant::now();
        assert_eq!(
            router.key(KEY_RIGHTMETA, 1, start),
            [emit(KEY_RIGHTMETA, 1)]
        );
        assert_eq!(
            router.key(KEY_RIGHTMETA, 0, start + Duration::from_millis(120)),
            opened_unused(KEY_RIGHTMETA, 4)
        );
        assert!(router.tick(start + Duration::from_millis(300)).is_empty());
    }

    #[test]
    fn a_click_keeps_a_right_modifier_and_its_menu_closed() {
        let start = Instant::now();
        for leader in [tap(5, KEY_RIGHTCTRL), hold(5, KEY_RIGHTCTRL, 300)] {
            let mut router = router(vec![leader], None);
            assert_eq!(
                router.key(KEY_RIGHTCTRL, 1, start),
                [emit(KEY_RIGHTCTRL, 1)],
                "the app has Ctrl before the click"
            );
            assert!(router.waiting());
            assert!(router.pointer_used().is_empty());
            assert!(!router.waiting());
            assert!(router.tick(start + Duration::from_secs(1)).is_empty());
            assert_eq!(
                router.key(KEY_RIGHTCTRL, 0, start + Duration::from_secs(1)),
                [emit(KEY_RIGHTCTRL, 0)]
            );
            assert!(router.release_all().is_empty(), "no key stays down");
        }
    }

    #[test]
    fn a_click_while_a_typing_leader_waits_types_it_and_keeps_its_menu_closed() {
        let mut router = router(vec![hold(3, TAB, 300)], None);
        let start = Instant::now();
        assert!(router.pointer_used().is_empty());
        router.key(TAB, 1, start);
        assert_eq!(router.pointer_used(), [emit(TAB, 1)]);
        assert!(router.tick(start + Duration::from_secs(1)).is_empty());
        assert_eq!(router.key(TAB, 0, start), [emit(TAB, 0)]);
    }

    #[test]
    fn a_right_modifier_pressed_with_another_key_is_passed_on_once() {
        let mut router = router(vec![hold(4, KEY_RIGHTALT, 300)], None);
        let now = Instant::now();
        assert_eq!(router.key(KEY_RIGHTALT, 1, now), [emit(KEY_RIGHTALT, 1)]);
        assert_eq!(router.key(A, 1, now), [emit(A, 1)]);
        assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
        assert_eq!(router.key(KEY_RIGHTALT, 0, now), [emit(KEY_RIGHTALT, 0)]);
    }

    #[test]
    fn a_new_config_lifts_a_waiting_right_modifier() {
        let mut router = router(vec![tap(1, KEY_RIGHTMETA)], None);
        let now = Instant::now();
        router.key(KEY_RIGHTMETA, 1, now);
        assert_eq!(
            router.configure(Config::default()),
            opened_unused(KEY_RIGHTMETA, 1)[..3]
        );
        assert!(router.key(KEY_RIGHTMETA, 0, now).is_empty());
        assert!(router.release_all().is_empty(), "no key stays down");
    }

    #[test]
    fn a_right_modifier_pressed_before_the_last_typed_key_lifts_still_opens() {
        let start = Instant::now();
        for leader in [tap(5, KEY_RIGHTMETA), hold(5, KEY_RIGHTMETA, 300)] {
            let mut router = router(vec![leader.clone()], None);
            assert_eq!(router.key(A, 1, start), [emit(A, 1)]);
            assert_eq!(
                router.key(KEY_RIGHTMETA, 1, start),
                [emit(KEY_RIGHTMETA, 1)]
            );
            assert_eq!(router.key(A, 0, start), [emit(A, 0)]);
            let opened = if leader.mode == Mode::Hold {
                router.tick(start + Duration::from_millis(300))
            } else {
                router.key(KEY_RIGHTMETA, 0, start)
            };
            assert_eq!(opened, opened_unused(KEY_RIGHTMETA, 5), "{:?}", leader.mode);
        }
    }

    #[test]
    fn a_typing_key_still_down_keeps_tab_typing() {
        let mut router = router(vec![hold(3, TAB, 300)], None);
        let now = Instant::now();
        router.key(A, 1, now);
        assert_eq!(router.key(TAB, 1, now), [emit(TAB, 1)]);
    }

    #[test]
    fn a_right_modifier_used_with_another_modifier_stays_a_shortcut() {
        let mut router = router(vec![hold(4, KEY_RIGHTMETA, 300)], None);
        let now = Instant::now();
        router.key(KEY_LEFTSHIFT, 1, now);
        assert_eq!(router.key(KEY_RIGHTMETA, 1, now), [emit(KEY_RIGHTMETA, 1)]);
        assert!(router.tick(now + Duration::from_millis(300)).is_empty());
    }

    #[test]
    fn keys_typed_while_the_menu_opens_are_replayed_into_it() {
        let mut router = router(vec![tap(1, F1)], None);
        let now = Instant::now();
        router.key(F1, 1, now);
        router.key(F1, 0, now);
        assert!(router.key(A, 1, now).is_empty());
        assert!(router.key(A, 0, now).is_empty());
        assert_eq!(router.menu_open(), [emit(A, 1), emit(A, 0)]);
        assert_eq!(router.key(B, 1, now), [emit(B, 1)]);
    }

    #[test]
    fn a_leader_key_goes_to_an_open_menu() {
        let mut router = router(vec![tap(1, TAB)], None);
        let now = Instant::now();
        let _ = router.configure(Config {
            leaders: vec![tap(1, TAB)],
            menu_open: true,
            ..Config::default()
        });
        assert_eq!(router.key(TAB, 1, now), [emit(TAB, 1)]);
        assert_eq!(router.key(TAB, 0, now), [emit(TAB, 0)]);
    }

    #[test]
    fn a_letter_cannot_become_a_leader() {
        let mut router = router(vec![tap(1, A)], None);
        let now = Instant::now();
        assert_eq!(router.key(A, 1, now), [emit(A, 1)]);
        assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
    }

    #[test]
    fn keys_a_menu_never_took_are_dropped_after_a_second() {
        let mut router = router(vec![tap(1, F1)], None);
        let now = Instant::now();
        router.key(KEY_LEFTSHIFT, 1, now);
        router.key(KEY_LEFTSHIFT, 0, now);
        router.key(F1, 1, now);
        router.key(F1, 0, now);
        router.key(A, 1, now);
        router.key(B, 1, now);
        router.key(B, 0, now);
        assert!(router.tick(now + Duration::from_millis(999)).is_empty());
        router.tick(now + Duration::from_secs(1));
        assert!(router.menu_open().is_empty());
        assert!(router.key(A, 0, now).is_empty(), "the held key stays quiet");
        assert_eq!(router.key(B, 1, now), [emit(B, 1)]);
    }

    #[test]
    fn hyper_adds_the_modifiers_to_keys_pressed_with_it() {
        let hyper = Hyper {
            key: KEY_CAPSLOCK,
            quick_press: QuickPress::Escape,
            include_shift: true,
            tap_leader: None,
        };
        let mut router = router(Vec::new(), Some(hyper));
        let now = Instant::now();
        assert!(router.key(KEY_CAPSLOCK, 1, now).is_empty());
        assert_eq!(
            router.key(A, 1, now),
            [
                emit(KEY_LEFTCTRL, 1),
                emit(KEY_LEFTALT, 1),
                emit(KEY_LEFTMETA, 1),
                emit(KEY_LEFTSHIFT, 1),
                emit(A, 1),
            ]
        );
        assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
        assert_eq!(
            router.key(KEY_CAPSLOCK, 0, now),
            [
                emit(KEY_LEFTSHIFT, 0),
                emit(KEY_LEFTMETA, 0),
                emit(KEY_LEFTALT, 0),
                emit(KEY_LEFTCTRL, 0),
            ]
        );
    }

    fn hyper(key: u16) -> Hyper {
        Hyper {
            key,
            quick_press: QuickPress::None,
            include_shift: false,
            tap_leader: None,
        }
    }

    fn hyper_config(hyper: Option<Hyper>) -> Config {
        Config {
            leaders: vec![tap(1, F1)],
            hyper,
            ..Config::default()
        }
    }

    const HYPER_RELEASED: [Output; 3] = [
        Output::Emit {
            code: KEY_LEFTMETA,
            value: RELEASED,
        },
        Output::Emit {
            code: KEY_LEFTALT,
            value: RELEASED,
        },
        Output::Emit {
            code: KEY_LEFTCTRL,
            value: RELEASED,
        },
    ];

    #[test]
    fn removing_or_moving_a_held_hyper_lifts_its_modifiers_and_swallows_its_key() {
        for next in [None, Some(hyper(KEY_RIGHTCTRL))] {
            let mut router = router(vec![tap(1, F1)], Some(hyper(KEY_CAPSLOCK)));
            let now = Instant::now();
            router.key(KEY_CAPSLOCK, 1, now);
            router.key(A, 1, now);
            assert_eq!(router.configure(hyper_config(next)), HYPER_RELEASED);
            assert!(router.key(KEY_CAPSLOCK, 2, now).is_empty());
            assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
            assert_eq!(router.key(B, 1, now), [emit(B, 1)]);
            assert_eq!(router.key(B, 0, now), [emit(B, 0)]);
            assert!(router.key(KEY_CAPSLOCK, 0, now).is_empty());
            assert!(router.release_all().is_empty(), "no key stays down");
            assert_eq!(router.key(KEY_CAPSLOCK, 1, now), [emit(KEY_CAPSLOCK, 1)]);
        }
    }

    #[test]
    fn a_held_hyper_survives_a_change_to_the_leaders() {
        let mut router = router(vec![tap(1, F1)], Some(hyper(KEY_CAPSLOCK)));
        let now = Instant::now();
        router.key(KEY_CAPSLOCK, 1, now);
        router.key(A, 1, now);
        let released = router.configure(Config {
            leaders: vec![tap(1, TAB)],
            ..hyper_config(Some(hyper(KEY_CAPSLOCK)))
        });
        assert!(released.is_empty());
        assert_eq!(router.key(A, 0, now), [emit(A, 0)]);
        assert_eq!(router.key(B, 1, now), [emit(B, 1)]);
        assert_eq!(router.key(B, 0, now), [emit(B, 0)]);
        assert_eq!(router.key(KEY_CAPSLOCK, 0, now), HYPER_RELEASED);
    }

    #[test]
    fn a_key_already_down_is_let_go_when_hyper_moves_to_it() {
        let mut router = router(Vec::new(), Some(hyper(KEY_CAPSLOCK)));
        let now = Instant::now();
        assert_eq!(router.key(KEY_RIGHTCTRL, 1, now), [emit(KEY_RIGHTCTRL, 1)]);
        assert!(
            router
                .configure(hyper_config(Some(hyper(KEY_RIGHTCTRL))))
                .is_empty()
        );
        assert_eq!(router.key(KEY_RIGHTCTRL, 0, now), [emit(KEY_RIGHTCTRL, 0)]);
        assert!(router.key(KEY_RIGHTCTRL, 1, now).is_empty());
    }

    #[test]
    fn a_caps_lock_tap_leader_does_not_fire_in_an_open_menu() {
        let hyper = Hyper {
            key: KEY_CAPSLOCK,
            quick_press: QuickPress::None,
            include_shift: false,
            tap_leader: Some(4),
        };
        let mut router = router(Vec::new(), Some(hyper.clone()));
        let _ = router.configure(Config {
            hyper: Some(hyper),
            menu_open: true,
            ..Config::default()
        });
        let now = Instant::now();
        router.key(KEY_CAPSLOCK, 1, now);
        assert!(
            router
                .key(KEY_CAPSLOCK, 0, now + Duration::from_millis(100))
                .is_empty()
        );
        assert_eq!(router.key(A, 1, now), [emit(A, 1)], "no new menu wait");
    }

    #[test]
    fn a_quick_hyper_press_does_what_quick_press_says() {
        let now = Instant::now();
        let quick = |quick_press, tap_leader| {
            let mut router = router(
                Vec::new(),
                Some(Hyper {
                    key: KEY_CAPSLOCK,
                    quick_press,
                    include_shift: false,
                    tap_leader,
                }),
            );
            router.key(KEY_CAPSLOCK, 1, now);
            router.key(KEY_CAPSLOCK, 0, now + Duration::from_millis(100))
        };
        assert_eq!(
            quick(QuickPress::Escape, None),
            [emit(KEY_ESC, 1), emit(KEY_ESC, 0)]
        );
        assert_eq!(
            quick(QuickPress::CapsLock, None),
            [emit(KEY_CAPSLOCK, 1), emit(KEY_CAPSLOCK, 0)]
        );
        assert_eq!(quick(QuickPress::None, Some(4)), [Output::Leader(4)]);
        assert!(quick(QuickPress::None, None).is_empty());

        let mut slow = router(
            Vec::new(),
            Some(Hyper {
                key: KEY_CAPSLOCK,
                quick_press: QuickPress::Escape,
                include_shift: false,
                tap_leader: None,
            }),
        );
        slow.key(KEY_CAPSLOCK, 1, now);
        assert!(
            slow.key(KEY_CAPSLOCK, 0, now + Duration::from_millis(301))
                .is_empty()
        );
    }

    #[test]
    fn both_shifts_and_escape_give_the_keyboard_back() {
        let mut router = router(vec![tap(1, F1)], None);
        let now = Instant::now();
        router.key(KEY_LEFTSHIFT, 1, now);
        router.key(KEY_RIGHTSHIFT, 1, now);
        assert_eq!(
            router.key(KEY_ESC, 1, now),
            [
                emit(KEY_LEFTSHIFT, 0),
                emit(KEY_RIGHTSHIFT, 0),
                Output::Emergency
            ]
        );
    }

    #[test]
    fn releasing_lifts_every_key_the_virtual_keyboard_holds() {
        let mut router = router(vec![tap(1, F1)], None);
        let now = Instant::now();
        router.key(A, 1, now);
        router.key(F1, 1, now);
        assert_eq!(router.release_all(), [emit(A, 0), emit(F1, 0)]);
        assert!(router.key(A, 0, now).is_empty());
        assert!(router.key(F1, 0, now).is_empty());
        assert_eq!(router.key(B, 1, now), [emit(B, 1)]);
    }

    #[test]
    fn a_new_config_cancels_a_waiting_leader_and_swallows_its_release() {
        let mut router = router(vec![tap(1, F1)], None);
        let now = Instant::now();
        router.key(F1, 1, now);
        assert!(router.configure(Config::default()).is_empty());
        assert!(router.key(F1, 0, now).is_empty());
        assert_eq!(router.key(F1, 1, now), [emit(F1, 1)]);
    }

    #[test]
    fn keys_held_when_the_grab_is_taken_stay_quiet_until_released() {
        let mut router = router(Vec::new(), None);
        router.reset([A]);
        let now = Instant::now();
        assert!(router.key(A, 0, now).is_empty());
        assert_eq!(router.key(A, 1, now), [emit(A, 1)]);
    }
}
