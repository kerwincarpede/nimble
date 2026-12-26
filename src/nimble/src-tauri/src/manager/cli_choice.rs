//! Remembers that the user ran `nimble uninstall-cli`, so Nimble doesn't put
//! the command back on PATH the next time it starts.

use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) const IDENTIFIER: &str = "com.kerwincarpede.nimble";

/// A file in Nimble's local data folder, found from the home folder alone so
/// the command line can reach it without the app.
fn marker(home: &Path) -> PathBuf {
    let data = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        home.join("AppData/Local")
    } else {
        home.join(".local/share")
    };
    data.join(IDENTIFIER).join("cli-removed")
}

pub(super) fn removed(home: &Path) -> bool {
    marker(home).exists()
}

/// Records whether the command is installed. Failing to record it only means
/// Nimble may set the command up again on its next start.
pub(super) fn remember(home: &Path, installed: bool) {
    let marker = marker(home);
    let _ = if installed {
        fs::remove_file(&marker)
    } else {
        fs::create_dir_all(marker.parent().unwrap()).and_then(|()| fs::write(&marker, ""))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstalling_is_remembered_until_the_next_install() {
        let home = tempfile::tempdir().unwrap();
        assert!(!removed(home.path()));
        remember(home.path(), false);
        assert!(removed(home.path()));
        remember(home.path(), true);
        assert!(!removed(home.path()));
    }
}
