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

struct Asked {
    id: u64,
    waiting: VecDeque<(u16, i32)>,
}

#[derive(Default)]
pub struct Presses {
    keyboard: Option<Virtual>,
    asked: VecDeque<Asked>,
    next: Option<Instant>,
}

impl Presses {
    pub fn add(&mut self, id: u64, keys: Keys, now: Instant) -> std::io::Result<()> {
        if self.keyboard.is_none() {
            self.keyboard = Some(Virtual::pressing(NAME, &PRESSES)?);
            self.next = Some(now + NOTICED_AFTER);
        }
        self.queue(id, keys);
        Ok(())
    }

    fn queue(&mut self, id: u64, keys: Keys) {
        self.asked.push_back(Asked {
            id,
            waiting: edges(keys).into(),
        });
    }

    pub fn deadline(&self) -> Option<Instant> {
        (!self.asked.is_empty()).then(|| self.next.unwrap_or_else(Instant::now))
    }

    /// Presses the next keys, or returns the request whose keys are all out.
    pub fn tick(&mut self, now: Instant) -> Option<u64> {
        if self.next.is_some_and(|next| now < next) {
            return None;
        }
        let waiting = &mut self.asked.front_mut()?.waiting;
        if waiting.is_empty() {
            return self.asked.pop_front().map(|asked| asked.id);
        }
        for (code, value) in waiting.drain(..AT_ONCE.min(waiting.len())) {
            if let Some(keyboard) = &mut self.keyboard {
                let _ = keyboard.key(code, value);
            }
        }
        self.next = Some(now + EVERY);
        None
    }

    pub fn stop(&mut self) {
        self.asked.clear();
        self.next = None;
        self.keyboard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_request_is_answered_once_its_own_keys_are_out() {
        let start = Instant::now();
        let noticed = start + NOTICED_AFTER;
        let mut presses = Presses {
            next: Some(noticed),
            ..Presses::default()
        };
        assert_eq!(presses.deadline(), None);
        presses.queue(7, Keys::Left { count: 0 });
        presses.queue(8, Keys::Paste);
        presses.queue(9, Keys::Left { count: 1 });
        assert_eq!(presses.deadline(), Some(noticed));
        assert_eq!(presses.tick(start), None);
        assert_eq!(presses.tick(noticed), Some(7));
        assert_eq!(presses.tick(noticed), None);
        assert_eq!(presses.tick(noticed), None);
        assert_eq!(presses.tick(noticed + EVERY), Some(8));
        assert_eq!(presses.tick(noticed + EVERY), None);
        assert_eq!(presses.tick(noticed + EVERY * 2), Some(9));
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
