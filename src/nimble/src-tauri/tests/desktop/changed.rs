use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Changed<T>(Mutex<Option<T>>);

impl<T: Copy> Changed<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub fn remember_if_first(&self, before: T) -> bool {
        let mut saved = self.saved();
        let first = saved.is_none();
        saved.get_or_insert(before);
        first
    }

    pub fn put_back_or_keep(
        &self,
        set: impl FnOnce(T) -> Result<(), String>,
    ) -> Result<(), String> {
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
