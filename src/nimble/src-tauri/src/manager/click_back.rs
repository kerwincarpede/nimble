use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

/// Listens for a click while the focused window is on a Workspace that shows
/// but isn't current: a switch to an empty Workspace on another display leaves
/// focus where it was, so clicking that window changes no focus.
#[derive(Debug, Default)]
pub(super) struct ClickBack {
    listening: AtomicBool,
    at: Mutex<Option<(i32, i32)>>,
}

impl ClickBack {
    pub(super) fn listen(&self, listening: bool) {
        self.listening.store(listening, Ordering::Release);
    }

    /// Returns whether the click was wanted.
    pub(super) fn clicked(&self, at: impl FnOnce() -> Option<(i32, i32)>) -> bool {
        if !self.listening.load(Ordering::Acquire) {
            return false;
        }
        let at = at();
        *self.at.lock().unwrap() = at;
        at.is_some()
    }

    pub(super) fn take(&self) -> Option<(i32, i32)> {
        self.at.lock().unwrap().take()
    }
}
