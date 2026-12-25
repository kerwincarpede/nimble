use std::{
    fs,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Serialize, de::DeserializeOwned};

pub struct Changed<T> {
    name: &'static str,
    record_folder: fn() -> PathBuf,
    saved: Mutex<Option<T>>,
}

impl<T: Copy + Serialize + DeserializeOwned> Changed<T> {
    pub const fn new(name: &'static str, record_folder: fn() -> PathBuf) -> Self {
        Self {
            name,
            record_folder,
            saved: Mutex::new(None),
        }
    }

    pub fn remember_if_first(&self, before: T) -> Result<bool, String> {
        let mut saved = self.saved();
        if saved.is_some() {
            return Ok(false);
        }
        let before = match self.left_by_a_killed_run()? {
            Some(earlier) => earlier,
            None => {
                self.record(before)?;
                before
            }
        };
        *saved = Some(before);
        Ok(true)
    }

    pub fn put_back_or_keep(
        &self,
        set: impl FnOnce(T) -> Result<(), String>,
    ) -> Result<(), String> {
        let in_this_run = *self.saved();
        let Some(before) = (match in_this_run {
            Some(before) => Some(before),
            None => self.left_by_a_killed_run()?,
        }) else {
            return Ok(());
        };
        set(before)?;
        *self.saved() = None;
        match fs::remove_file(self.file()) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(self.problem(error)),
            _ => Ok(()),
        }
    }

    fn file(&self) -> PathBuf {
        (self.record_folder)().join(self.name)
    }

    fn record(&self, before: T) -> Result<(), String> {
        let file = self.file();
        let half_written = file.with_extension("new");
        let text = serde_json::to_string(&before).map_err(|error| self.problem(error))?;
        fs::create_dir_all((self.record_folder)())
            .and_then(|()| fs::write(&half_written, text))
            .and_then(|()| fs::rename(&half_written, &file))
            .map_err(|error| self.problem(error))
    }

    fn left_by_a_killed_run(&self) -> Result<Option<T>, String> {
        match fs::read_to_string(self.file()) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|error| {
                let _ = fs::remove_file(self.file());
                self.problem(error)
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(self.problem(error)),
        }
    }

    fn problem(&self, error: impl std::fmt::Display) -> String {
        format!("The record {} failed. {error}", self.file().display())
    }

    fn saved(&self) -> MutexGuard<'_, Option<T>> {
        self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
