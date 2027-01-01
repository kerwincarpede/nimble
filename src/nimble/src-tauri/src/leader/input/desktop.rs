use std::sync::Mutex;

use serde::Serialize;

use super::lock;

/// Opens a waiting menu with its capture, or with `None` when it has to take focus.
#[cfg(target_os = "linux")]
pub(super) type Opening = Box<dyn FnOnce(Option<u64>) + Send>;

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
    #[cfg(target_os = "linux")]
    opening: Option<Opening>,
}

impl State {
    fn open(&mut self, window: usize, capture: Capture) -> u64 {
        self.next += 1;
        self.menu = Some(Menu {
            id: self.next,
            window,
            capture,
        });
        self.next
    }
}

#[derive(Default)]
pub(super) struct DesktopMenu {
    state: Mutex<State>,
}

impl DesktopMenu {
    #[cfg(any(target_os = "windows", test))]
    pub fn open(&self, window: usize, capture: Capture) -> u64 {
        lock(&self.state).open(window, capture)
    }

    /// Replaces any menu still waiting, which then never opens.
    #[cfg(target_os = "linux")]
    pub fn request(&self, window: usize, opening: Opening) -> u64 {
        let mut state = lock(&self.state);
        state.opening = Some(opening);
        state.open(window, Capture::Pending)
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
        let opening = state.opening.take();
        drop(state);
        if let Some(opening) = opening {
            opening(Some(id));
        }
        true
    }

    #[cfg(target_os = "linux")]
    pub fn reject(&self, id: u64) {
        let mut state = lock(&self.state);
        if state
            .menu
            .is_some_and(|menu| menu.id == id && menu.capture == Capture::Pending)
        {
            state.menu = None;
            let opening = state.opening.take();
            drop(state);
            if let Some(opening) = opening {
                opening(None);
            }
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
        let mut state = lock(&self.state);
        state.menu = None;
        #[cfg(target_os = "linux")]
        {
            state.opening = None;
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum MenuInput {
    Key {
        key: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        latin: Option<char>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        accent: bool,
    },
    #[cfg(target_os = "windows")]
    Pointer { down: bool, x: f64, y: f64 },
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

    #[cfg(target_os = "linux")]
    #[test]
    fn a_waiting_menu_opens_once_unless_it_is_replaced_or_dismissed() {
        use std::sync::mpsc::channel;

        let input = DesktopMenu::default();
        let (opened, openings) = channel();
        let request = |name: &'static str| {
            let opened = opened.clone();
            let opening: Opening = Box::new(move |capture| opened.send((name, capture)).unwrap());
            input.request(100, opening)
        };
        let replaced = request("replaced");
        let captured = request("captured");
        input.reject(replaced);
        assert!(!input.activate(replaced, 200));
        assert!(input.activate(captured, 200));
        assert!(!input.activate(captured, 200));
        input.reject(captured);

        let dismissed = request("dismissed");
        input.clear();
        assert!(!input.activate(dismissed, 200));
        input.reject(dismissed);

        let focused = request("focused");
        input.reject(focused);
        input.reject(focused);
        assert_eq!(
            openings.try_iter().collect::<Vec<_>>(),
            [("captured", Some(captured)), ("focused", None)]
        );
    }
}
