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

#[cfg(test)]
mod tests {
    use super::*;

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
