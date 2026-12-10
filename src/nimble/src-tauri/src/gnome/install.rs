//! Installs, updates and removes the bundled extension for the current user.
//! Nothing here reaches the network: the files ship inside Nimble.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::UUID;

pub const METADATA: &str = include_str!("../../gnome/nimble@kerwincarpede.github.io/metadata.json");
pub const SCRIPT: &str = include_str!("../../gnome/nimble@kerwincarpede.github.io/extension.js");
pub const FILES: [(&str, &str); 2] = [("metadata.json", METADATA), ("extension.js", SCRIPT)];

pub fn metadata_version(text: &str) -> Option<u32> {
    let metadata: serde_json::Value = serde_json::from_str(text).ok()?;
    u32::try_from(metadata.get("version")?.as_u64()?).ok()
}

/// `$XDG_DATA_HOME/gnome-shell/extensions/<uuid>`, or under
/// `~/.local/share` when `XDG_DATA_HOME` is unset or relative.
pub fn extension_dir(data_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    let base = match data_home.filter(|path| Path::new(path).is_absolute()) {
        Some(data) => PathBuf::from(data),
        None => Path::new(home.filter(|path| !path.is_empty())?).join(".local/share"),
    };
    Some(base.join("gnome-shell/extensions").join(UUID))
}

pub fn installed_version(dir: &Path) -> Option<u32> {
    metadata_version(&fs::read_to_string(dir.join("metadata.json")).ok()?)
}

/// Writes the bundled files beside `dir`, then swaps them in, so GNOME never
/// sees half an extension.
pub fn write(dir: &Path) -> io::Result<()> {
    let parent = dir
        .parent()
        .ok_or_else(|| io::Error::other("The extension folder has no parent."))?;
    fs::create_dir_all(parent)?;
    let staging = parent.join(format!(".{UUID}.new"));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;
    for (name, contents) in FILES {
        fs::write(staging.join(name), contents)?;
    }
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::rename(&staging, dir)
}

pub fn remove(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Reads `gsettings get org.gnome.shell enabled-extensions` output.
pub fn enabled_list(text: &str) -> Vec<String> {
    let text = text.trim().trim_start_matches("@as").trim();
    text.trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|item| {
            item.trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_string()
        })
        .filter(|item| !item.is_empty())
        .collect()
}

/// The GVariant text for the list with the extension added or removed.
pub fn with_enabled(list: &[String], enabled: bool) -> String {
    let mut items: Vec<&str> = list
        .iter()
        .map(String::as_str)
        .filter(|item| *item != UUID)
        .collect();
    if enabled {
        items.push(UUID);
    }
    let quoted: Vec<String> = items.iter().map(|item| format!("'{item}'")).collect();
    format!("[{}]", quoted.join(", "))
}

#[cfg(target_os = "linux")]
mod system {
    use std::process::Command;

    use super::*;

    fn output(program: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(program).args(args).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn dir() -> Option<PathBuf> {
        extension_dir(
            std::env::var("XDG_DATA_HOME").ok().as_deref(),
            std::env::var("HOME").ok().as_deref(),
        )
    }

    pub fn shell() -> Option<u32> {
        super::super::shell_major(&output("gnome-shell", &["--version"])?)
    }

    pub fn enabled() -> bool {
        output(
            "gsettings",
            &["get", "org.gnome.shell", "enabled-extensions"],
        )
        .is_some_and(|list| enabled_list(&list).iter().any(|item| item == UUID))
    }

    /// GNOME refuses `gnome-extensions enable` for an extension it has not
    /// loaded yet, so write the setting it reads at the next sign-in.
    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let verb = if enabled { "enable" } else { "disable" };
        if output("gnome-extensions", &[verb, UUID]).is_some() {
            return Ok(());
        }
        let list = output(
            "gsettings",
            &["get", "org.gnome.shell", "enabled-extensions"],
        )
        .map(|text| enabled_list(&text))
        .unwrap_or_default();
        let value = with_enabled(&list, enabled);
        output(
            "gsettings",
            &["set", "org.gnome.shell", "enabled-extensions", &value],
        )
        .map(|_| ())
        .ok_or_else(|| format!("Could not {verb} Nimble's GNOME extension."))
    }
}

#[cfg(target_os = "linux")]
pub use system::{dir, enabled, set_enabled, shell};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_into_the_user_data_folder() {
        let root = std::env::temp_dir();
        let (data, home) = (root.join("data"), root.join("home"));
        let (data, home) = (data.to_str().unwrap(), home.to_str().unwrap());
        assert_eq!(
            extension_dir(Some(data), Some(home)),
            Some(
                Path::new(data)
                    .join("gnome-shell")
                    .join("extensions")
                    .join(UUID)
            )
        );
        assert_eq!(
            extension_dir(Some("relative"), Some(home)),
            Some(
                Path::new(home)
                    .join(".local/share/gnome-shell/extensions")
                    .join(UUID)
            )
        );
        assert_eq!(extension_dir(None, None), None);
        assert_eq!(extension_dir(None, Some("")), None);
    }

    #[test]
    fn writes_updates_and_removes_the_files() {
        let root = std::env::temp_dir().join(format!("nimble-gnome-{}", std::process::id()));
        let dir = root.join("gnome-shell/extensions").join(UUID);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(installed_version(&dir), None);
        write(&dir).unwrap();
        assert_eq!(installed_version(&dir), metadata_version(METADATA));
        fs::write(dir.join("stale.js"), "old").unwrap();
        write(&dir).unwrap();
        assert!(!dir.join("stale.js").exists());
        assert_eq!(
            fs::read_to_string(dir.join("extension.js")).unwrap(),
            SCRIPT
        );
        remove(&dir).unwrap();
        assert!(!dir.exists());
        remove(&dir).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn edits_the_enabled_extensions_setting() {
        assert!(enabled_list("@as []").is_empty());
        let list = enabled_list("['a@b', 'c@d']\n");
        assert_eq!(list, vec!["a@b", "c@d"]);
        assert_eq!(
            with_enabled(&list, true),
            format!("['a@b', 'c@d', '{UUID}']")
        );
        let on = enabled_list(&with_enabled(&list, true));
        assert_eq!(with_enabled(&on, true), with_enabled(&list, true));
        assert_eq!(with_enabled(&on, false), "['a@b', 'c@d']");
        assert_eq!(with_enabled(&[], false), "[]");
    }

    #[test]
    fn reads_the_metadata_version() {
        assert_eq!(metadata_version(r#"{"version": 3}"#), Some(3));
        assert_eq!(metadata_version(r#"{"name": "x"}"#), None);
        assert_eq!(metadata_version("nope"), None);
    }
}
