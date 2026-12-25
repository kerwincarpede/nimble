use std::path::Path;
use std::time::{Duration, SystemTime};

pub(super) const FILE: &str = "restarting.json";
const LASTS: Duration = Duration::from_secs(600);

fn read(file: &Path, now: SystemTime) -> Option<bool> {
    let noted = std::fs::metadata(file).ok()?.modified().ok()?;
    if now.duration_since(noted).unwrap_or_default() > LASTS {
        return None;
    }
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

pub(super) fn note(file: &Path, managing: bool) -> Result<(), String> {
    let managing = managing || read(file, SystemTime::now()) == Some(true);
    let bytes = serde_json::to_vec(&managing).map_err(|error| error.to_string())?;
    crate::runtime::config::write_atomic(file, &bytes).map_err(|error| error.to_string())
}

pub(super) fn forget(file: &Path) {
    let _ = std::fs::remove_file(file);
}

pub(super) fn take(file: &Path, now: SystemTime) -> Option<bool> {
    let managing = read(file, now);
    forget(file);
    managing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_is_noted_for_one_launch() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        assert_eq!(take(&file, SystemTime::now()), None);
        for managing in [true, false] {
            note(&file, managing).unwrap();
            assert_eq!(take(&file, SystemTime::now()), Some(managing));
            assert_eq!(take(&file, SystemTime::now()), None);
        }
    }

    #[test]
    fn a_restart_prepared_twice_remembers_that_nimble_managed_windows() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        note(&file, true).unwrap();
        note(&file, false).unwrap();
        assert_eq!(take(&file, SystemTime::now()), Some(true));
    }

    #[test]
    fn a_restart_that_never_happened_does_not_change_a_later_login() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        note(&file, true).unwrap();
        let later = SystemTime::now() + LASTS + Duration::from_secs(60);
        assert_eq!(take(&file, later), None);
        assert!(!file.exists());
        note(&file, true).unwrap();
        forget(&file);
        assert_eq!(take(&file, SystemTime::now()), None);
    }

    #[test]
    fn a_broken_note_is_ignored_and_removed() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(take(&file, SystemTime::now()), None);
        assert!(!file.exists());
    }
}
