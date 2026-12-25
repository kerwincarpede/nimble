use std::path::Path;

use serde::{Deserialize, Serialize};

pub(super) const FILE: &str = "last-run.json";

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Run {
    version: String,
    #[serde(default)]
    updating: Option<bool>,
}

fn read(file: &Path) -> Option<Run> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

fn save(file: &Path, version: &str, updating: Option<bool>) -> Result<(), String> {
    let run = Run {
        version: version.into(),
        updating,
    };
    if read(file).as_ref() == Some(&run) {
        return Ok(());
    }
    let bytes = serde_json::to_vec(&run).map_err(|error| error.to_string())?;
    crate::runtime::config::write_atomic(file, &bytes).map_err(|error| error.to_string())
}

pub(super) fn note_update(file: &Path, version: &str, managing: bool) -> Result<(), String> {
    let managing = managing || read(file).and_then(|run| run.updating) == Some(true);
    save(file, version, Some(managing))
}

pub(super) fn forget_update(file: &Path, version: &str) -> Result<(), String> {
    save(file, version, None)
}

pub(super) fn after_update(
    file: &Path,
    version: &str,
    restarted: impl FnOnce() -> bool,
) -> Result<Option<bool>, String> {
    let unrecorded = !file.exists();
    let last = read(file);
    save(file, version, None)?;
    if unrecorded {
        return Ok(restarted().then_some(true));
    }
    Ok(last
        .filter(|run| run.version != version)
        .and_then(|run| run.updating))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        (folder, file)
    }

    #[test]
    fn the_update_from_a_version_that_left_no_note_is_recognised_once() {
        let (_folder, file) = file();
        assert_eq!(after_update(&file, "1.0.0", || true), Ok(Some(true)));
        assert_eq!(after_update(&file, "1.0.0", || true), Ok(None));
    }

    #[test]
    fn a_sign_in_without_a_record_is_not_an_update() {
        let (_folder, file) = file();
        assert_eq!(after_update(&file, "1.0.0", || false), Ok(None));
        note_update(&file, "1.0.0", true).unwrap();
        assert_eq!(after_update(&file, "1.1.0", || false), Ok(Some(true)));
    }

    #[test]
    fn an_update_is_followed_by_one_launch_that_knows_if_windows_were_managed() {
        let (_folder, file) = file();
        after_update(&file, "1.0.0", || true).unwrap();
        for (managing, from, to) in [(true, "1.0.0", "1.1.0"), (false, "1.1.0", "1.2.0")] {
            note_update(&file, from, managing).unwrap();
            assert_eq!(after_update(&file, to, || true), Ok(Some(managing)));
            assert_eq!(after_update(&file, to, || true), Ok(None));
        }
    }

    #[test]
    fn an_update_that_was_never_installed_does_not_change_the_next_login() {
        let (_folder, file) = file();
        after_update(&file, "1.0.0", || true).unwrap();
        note_update(&file, "1.0.0", true).unwrap();
        assert_eq!(after_update(&file, "1.0.0", || true), Ok(None));
        assert_eq!(after_update(&file, "1.1.0", || true), Ok(None));
        note_update(&file, "1.1.0", true).unwrap();
        forget_update(&file, "1.1.0").unwrap();
        assert_eq!(after_update(&file, "1.2.0", || true), Ok(None));
    }

    #[test]
    fn preparing_an_update_twice_remembers_that_windows_were_managed() {
        let (_folder, file) = file();
        note_update(&file, "1.0.0", true).unwrap();
        note_update(&file, "1.0.0", false).unwrap();
        assert_eq!(after_update(&file, "1.1.0", || true), Ok(Some(true)));
    }

    #[test]
    fn a_broken_or_unwritable_record_is_not_an_update() {
        let (folder, file) = file();
        std::fs::write(&file, "{").unwrap();
        assert_eq!(after_update(&file, "1.0.0", || true), Ok(None));
        let blocked = folder.path().join("blocked");
        std::fs::write(&blocked, "").unwrap();
        assert!(after_update(&blocked.join(FILE), "1.0.0", || true).is_err());
    }
}
