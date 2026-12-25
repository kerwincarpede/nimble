use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a system setting was before a case changed it. It is kept outside the
/// case, so the runner can put it back after the case panics or runs out of
/// time.
pub struct Changed<T>(Mutex<Option<T>>);

impl<T: Copy> Changed<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Keeps the setting from before the first change, and says whether this
    /// was that change.
    pub fn remember(&self, before: T) -> bool {
        let mut saved = self.saved();
        let first = saved.is_none();
        saved.get_or_insert(before);
        first
    }

    /// Puts the setting back if a case changed it, and keeps it for another
    /// try if that fails.
    pub fn put_back(&self, set: impl FnOnce(T) -> Result<(), String>) -> Result<(), String> {
        let Some(before) = *self.saved() else {
            return Ok(());
        };
        set(before)?;
        *self.saved() = None;
        Ok(())
    }

    fn saved(&self) -> MutexGuard<'_, Option<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
