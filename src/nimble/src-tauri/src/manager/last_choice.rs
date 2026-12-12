use std::path::Path;

const FILE: &str = "window-management.json";

pub(super) fn read(folder: &Path) -> bool {
    std::fs::read(folder.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<bool>(&bytes).ok())
        .unwrap_or(false)
}

pub(super) fn save(folder: &Path, enabled: bool) -> Result<(), String> {
    let bytes = serde_json::to_vec(&enabled).map_err(|error| error.to_string())?;
    crate::runtime::config::write_atomic(&folder.join(FILE), &bytes)
        .map_err(|error| error.to_string())
}

/// macOS turns window management on at every launch, whatever the last choice
/// was. Setup holds that off when it restarts Nimble before anything is chosen.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub(super) fn hold(folder: &Path) -> Result<(), String> {
    save(folder, false)
}

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub(super) fn held(folder: &Path) -> bool {
    folder.join(FILE).exists() && !read(folder)
}

/// Window management was turned on, so later launches turn it on again.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub(super) fn release(folder: &Path) -> Result<(), String> {
    if held(folder) {
        save(folder, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_holds_management_off_until_it_is_turned_on() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!held(folder.path()));
        release(folder.path()).unwrap();
        assert!(!folder.path().join(FILE).exists());
        hold(folder.path()).unwrap();
        assert!(held(folder.path()));
        release(folder.path()).unwrap();
        assert!(!held(folder.path()));
    }

    #[test]
    fn starts_off_and_keeps_the_last_choice() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!read(folder.path()));
        save(folder.path(), true).unwrap();
        assert!(read(folder.path()));
        save(folder.path(), false).unwrap();
        assert!(!read(folder.path()));
        std::fs::write(folder.path().join(FILE), "yes").unwrap();
        assert!(!read(folder.path()));
    }
}
