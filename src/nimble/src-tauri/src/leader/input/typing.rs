use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{Hold, lock};

const LIMIT: Duration = Duration::from_secs(6);

#[derive(Default)]
struct State {
    hold: Hold,
    until: Option<Instant>,
    paste_waits: bool,
}

#[derive(Default)]
pub(super) struct Typing(Mutex<State>);

impl Typing {
    pub(super) fn set(&self, hold: Hold, now: Instant) {
        *lock(&self.0) = State {
            hold,
            until: (hold != Hold::Nothing).then(|| now + LIMIT),
            paste_waits: false,
        };
    }

    pub(super) fn paste_waits(&self) -> bool {
        lock(&self.0).paste_waits
    }

    fn now(&self, now: Instant) -> Hold {
        let state = lock(&self.0);
        if state.until.is_some_and(|until| now < until) {
            state.hold
        } else {
            Hold::Nothing
        }
    }
}

struct Key<E> {
    event: E,
    pastes: bool,
}

pub(super) struct Held<E>(VecDeque<Key<E>>);

impl<E> Default for Held<E> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<E> Held<E> {
    pub(super) fn holds(&self, typing: &Typing, pastes: impl FnOnce() -> bool) -> bool {
        !self.0.is_empty()
            || match typing.now(Instant::now()) {
                Hold::Nothing => false,
                Hold::FromAPaste => pastes(),
                Hold::Everything => true,
            }
    }

    pub(super) fn keep(&mut self, typing: &Typing, event: E, pastes: bool) {
        self.0.push_back(Key { event, pastes });
        self.tell(typing);
    }

    pub(super) fn let_go(&mut self, typing: &Typing, now: Instant) -> Vec<E> {
        if self.0.is_empty() {
            return Vec::new();
        }
        let free = match typing.now(now) {
            Hold::Nothing => self.0.len(),
            Hold::FromAPaste => self
                .0
                .iter()
                .position(|key| key.pastes)
                .unwrap_or(self.0.len()),
            Hold::Everything => 0,
        };
        let free = self.0.drain(..free).map(|key| key.event).collect();
        self.tell(typing);
        free
    }

    pub(super) fn all(&mut self) -> Vec<E> {
        self.0.drain(..).map(|key| key.event).collect()
    }

    fn tell(&self, typing: &Typing) {
        if self.0.iter().any(|key| key.pastes) {
            lock(&typing.0).paste_waits = true;
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn deadline(&self, typing: &Typing) -> Option<Instant> {
        if self.0.is_empty() {
            return None;
        }
        lock(&typing.0).until
    }

    #[cfg(any(test, target_os = "windows"))]
    pub(super) fn any(&self, matches: impl Fn(&E) -> bool) -> bool {
        self.0.iter().any(|key| matches(&key.event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Keyboard {
        typing: Typing,
        held: Held<char>,
        now: Instant,
        app: String,
    }

    impl Keyboard {
        fn new() -> Self {
            Self {
                typing: Typing::default(),
                held: Held::default(),
                now: Instant::now(),
                app: String::new(),
            }
        }

        fn hold(&mut self, hold: Hold) {
            self.typing.set(hold, self.now);
            self.settle();
        }

        fn settle(&mut self) {
            self.app.extend(self.held.let_go(&self.typing, self.now));
        }

        fn types(&mut self, keys: &str) {
            for key in keys.chars() {
                self.settle();
                let pastes = key == 'V';
                if self.held.holds(&self.typing, || pastes) {
                    self.held.keep(&self.typing, key, pastes);
                } else {
                    self.app.push(key);
                }
            }
        }
    }

    #[test]
    fn keys_typed_while_a_snippet_is_placed_arrive_after_it_in_order() {
        let mut keyboard = Keyboard::new();
        keyboard.types("a");
        keyboard.hold(Hold::Everything);
        keyboard.types("bcVd");
        assert_eq!(keyboard.app, "a");
        keyboard.hold(Hold::FromAPaste);
        assert_eq!(keyboard.app, "abc");
        assert!(keyboard.typing.paste_waits());
        keyboard.types("e");
        assert_eq!(keyboard.app, "abc");
        keyboard.hold(Hold::Nothing);
        keyboard.types("f");
        assert_eq!(keyboard.app, "abcVdef");
        assert!(!keyboard.typing.paste_waits());
    }

    #[test]
    fn only_a_paste_waits_for_the_clipboard() {
        let mut keyboard = Keyboard::new();
        keyboard.hold(Hold::FromAPaste);
        keyboard.types("ab");
        assert!(!keyboard.typing.paste_waits());
        keyboard.types("Vc");
        assert_eq!(keyboard.app, "ab");
        assert!(keyboard.typing.paste_waits());
        keyboard.hold(Hold::Nothing);
        assert_eq!(keyboard.app, "abVc");
    }

    #[test]
    fn no_key_is_held_for_good_or_lost_when_capture_ends() {
        let mut keyboard = Keyboard::new();
        keyboard.hold(Hold::Everything);
        keyboard.types("ab");
        assert!(keyboard.held.any(|key| *key == 'b'));
        keyboard.now += LIMIT;
        keyboard.settle();
        assert_eq!(keyboard.app, "ab");

        keyboard.hold(Hold::Everything);
        keyboard.types("cd");
        assert_eq!(keyboard.held.all(), ['c', 'd']);
    }
}
