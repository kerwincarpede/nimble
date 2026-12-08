use std::sync::{Condvar, Mutex};
#[cfg(target_os = "linux")]
use std::time::Duration;

use serde::Serialize;

use super::lock;

/// Long enough to let go of a shortcut. The menu takes focus after this.
#[cfg(target_os = "linux")]
const CAPTURE_WAIT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Capture {
    #[cfg(target_os = "linux")]
    Pending,
    Active {
        foreground: usize,
    },
    Closing,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Menu {
    pub id: u64,
    pub window: usize,
    pub capture: Capture,
}

#[derive(Default)]
struct State {
    next: u64,
    menu: Option<Menu>,
}

#[derive(Default)]
pub(super) struct DesktopMenu {
    state: Mutex<State>,
    changed: Condvar,
}

impl DesktopMenu {
    pub fn open(&self, window: usize, capture: Capture) -> u64 {
        let mut state = lock(&self.state);
        state.next += 1;
        let id = state.next;
        state.menu = Some(Menu {
            id,
            window,
            capture,
        });
        self.changed.notify_all();
        id
    }

    pub fn current(&self) -> Option<Menu> {
        lock(&self.state).menu
    }

    #[cfg(target_os = "linux")]
    pub fn activate(&self, id: u64, foreground: usize) -> bool {
        let mut state = lock(&self.state);
        let Some(menu) = state
            .menu
            .as_mut()
            .filter(|menu| menu.id == id && menu.capture == Capture::Pending)
        else {
            return false;
        };
        menu.capture = Capture::Active { foreground };
        self.changed.notify_all();
        true
    }

    #[cfg(target_os = "linux")]
    pub fn wait(&self, id: u64) -> bool {
        let (mut state, _) = self
            .changed
            .wait_timeout_while(lock(&self.state), CAPTURE_WAIT, |state| {
                state
                    .menu
                    .is_some_and(|menu| menu.id == id && menu.capture == Capture::Pending)
            })
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(menu) = state.menu.filter(|menu| menu.id == id) {
            if matches!(menu.capture, Capture::Active { .. } | Capture::Closing) {
                return true;
            }
            state.menu = None;
        }
        false
    }

    #[cfg(target_os = "linux")]
    pub fn reject(&self, id: u64) {
        let mut state = lock(&self.state);
        if state
            .menu
            .is_some_and(|menu| menu.id == id && menu.capture == Capture::Pending)
        {
            state.menu = None;
            self.changed.notify_all();
        }
    }

    pub fn close(&self, id: u64) -> Option<usize> {
        let mut state = lock(&self.state);
        let menu = state.menu.as_mut().filter(|menu| menu.id == id)?;
        let Capture::Active { foreground } = menu.capture else {
            return None;
        };
        menu.capture = Capture::Closing;
        Some(foreground)
    }

    pub fn is_closing(&self, id: u64) -> bool {
        self.current()
            .is_some_and(|menu| menu.id == id && menu.capture == Capture::Closing)
    }

    pub fn clear(&self) {
        lock(&self.state).menu = None;
        self.changed.notify_all();
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum MenuInput {
    Key {
        key: String,
    },
    #[cfg(target_os = "windows")]
    Pointer {
        down: bool,
        x: f64,
        y: f64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_cut_cannot_claim_a_dismissed_or_replaced_menu() {
        let input = DesktopMenu::default();
        let first = input.open(100, Capture::Active { foreground: 200 });
        assert_eq!(input.current().map(|menu| menu.id), Some(first));
        assert_eq!(input.close(first), Some(200));
        assert_eq!(input.close(first), None);
        assert!(input.is_closing(first));

        let replacement = input.open(100, Capture::Active { foreground: 300 });
        assert!(!input.is_closing(first));
        assert_eq!(input.close(first), None);
        assert_eq!(input.close(replacement), Some(300));
    }
}
