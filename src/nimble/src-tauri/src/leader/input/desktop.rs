use std::sync::{Condvar, Mutex};
#[cfg(target_os = "linux")]
use std::time::Duration;

use serde::Serialize;

use super::lock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Capture {
    #[cfg(target_os = "linux")]
    Pending,
    Active {
        foreground: usize,
    },
    Closing,
}

#[derive(Clone, Copy)]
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
            .wait_timeout_while(lock(&self.state), Duration::from_millis(150), |state| {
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

    pub fn close(&self, id: u64) -> bool {
        let mut state = lock(&self.state);
        let Some(menu) = state
            .menu
            .as_mut()
            .filter(|menu| menu.id == id && matches!(menu.capture, Capture::Active { .. }))
        else {
            return false;
        };
        menu.capture = Capture::Closing;
        true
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
    Click {
        x: f64,
        y: f64,
    },
}
