use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::protocol::{Keys, MOST_LEFT};
use super::uapi::Virtual;

pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_LEFT: u16 = 105;
pub const KEY_INSERT: u16 = 110;
pub const PRESSES: [u16; 3] = [KEY_LEFTSHIFT, KEY_LEFT, KEY_INSERT];

const NAME: &str = "Nimble snippets";
const NOTICED_AFTER: Duration = Duration::from_millis(300);
const EVERY: Duration = Duration::from_millis(8);
const AT_ONCE: usize = 16;

pub fn edges(keys: Keys) -> Vec<(u16, i32)> {
    match keys {
        Keys::Paste => vec![
            (KEY_LEFTSHIFT, 1),
            (KEY_INSERT, 1),
            (KEY_INSERT, 0),
            (KEY_LEFTSHIFT, 0),
        ],
        Keys::Left { count } => (0..count.min(MOST_LEFT))
            .flat_map(|_| [(KEY_LEFT, 1), (KEY_LEFT, 0)])
            .collect(),
    }
}

#[derive(Default)]
pub struct Presses {
    keyboard: Option<Virtual>,
    waiting: VecDeque<(u16, i32)>,
    next: Option<Instant>,
    owed: bool,
}

impl Presses {
    pub fn add(&mut self, keys: Keys, now: Instant) -> std::io::Result<()> {
        if self.keyboard.is_none() {
            self.keyboard = Some(Virtual::pressing(NAME, &PRESSES)?);
            self.next = Some(now + NOTICED_AFTER);
        }
        self.waiting.extend(edges(keys));
        self.owed = true;
        Ok(())
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.owed.then(|| self.next.unwrap_or_else(Instant::now))
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.owed || self.next.is_some_and(|next| now < next) {
            return false;
        }
        if self.waiting.is_empty() {
            self.owed = false;
            return true;
        }
        let Some(keyboard) = &mut self.keyboard else {
            return false;
        };
        for (code, value) in self.waiting.drain(..AT_ONCE.min(self.waiting.len())) {
            let _ = keyboard.key(code, value);
        }
        self.next = Some(now + EVERY);
        false
    }

    pub fn stop(&mut self) {
        self.waiting.clear();
        self.next = None;
        self.owed = false;
        self.keyboard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_answers_once_after_the_new_keyboard_is_noticed_and_the_keys_are_out() {
        let start = Instant::now();
        let mut presses = Presses {
            next: Some(start + NOTICED_AFTER),
            owed: true,
            ..Presses::default()
        };
        assert_eq!(presses.deadline(), Some(start + NOTICED_AFTER));
        assert!(!presses.tick(start));
        assert!(presses.tick(start + NOTICED_AFTER));
        assert!(!presses.tick(start + NOTICED_AFTER));
        assert_eq!(presses.deadline(), None);
    }

    #[test]
    fn only_shift_insert_and_left_are_ever_pressed_and_each_is_let_go() {
        assert_eq!(edges(Keys::Paste), [(42, 1), (110, 1), (110, 0), (42, 0)]);
        assert_eq!(
            edges(Keys::Left { count: 2 }),
            [(105, 1), (105, 0), (105, 1), (105, 0)]
        );
        let most = edges(Keys::Left { count: u32::MAX });
        assert_eq!(most.len(), 2 * MOST_LEFT as usize);
        for (code, _) in most.into_iter().chain(edges(Keys::Paste)) {
            assert!(PRESSES.contains(&code));
        }
    }
}
