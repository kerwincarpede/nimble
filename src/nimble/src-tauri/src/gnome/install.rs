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

const ENABLED: &str = "enabled-extensions";
const DISABLED: &str = "disabled-extensions";

/// Reads the list `gsettings get` prints for either key.
pub fn listed(text: &str) -> Vec<String> {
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

/// The GVariant text for a list with the extension added or removed.
pub fn with_extension(list: &[String], added: bool) -> String {
    let mut items: Vec<&str> = list
        .iter()
        .map(String::as_str)
        .filter(|item| *item != UUID)
        .collect();
    if added {
        items.push(UUID);
    }
    let quoted: Vec<String> = items.iter().map(|item| format!("'{item}'")).collect();
    format!("[{}]", quoted.join(", "))
}

fn holds(list: &[String]) -> bool {
    list.iter().any(|item| item == UUID)
}

/// GNOME loads an extension at sign-in when it is in the enabled list and not
/// in the disabled one.
pub fn turned_on(read: impl Fn(&str) -> Option<Vec<String>>) -> bool {
    read(ENABLED).is_some_and(|list| holds(&list))
        && !read(DISABLED).is_some_and(|list| holds(&list))
}

pub fn switch(
    on: bool,
    read: impl Fn(&str) -> Option<Vec<String>>,
    mut write: impl FnMut(&str, &str) -> bool,
) -> bool {
    if on
        && let Some(disabled) = read(DISABLED).filter(|list| holds(list))
        && !write(DISABLED, &with_extension(&disabled, false))
    {
        return false;
    }
    write(
        ENABLED,
        &with_extension(&read(ENABLED).unwrap_or_default(), on),
    )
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

    fn read(key: &str) -> Option<Vec<String>> {
        output("gsettings", &["get", "org.gnome.shell", key]).map(|text| listed(&text))
    }

    pub fn enabled() -> bool {
        turned_on(read)
    }

    /// GNOME refuses `gnome-extensions enable` for an extension it has not
    /// loaded yet, so write the settings it reads at the next sign-in.
    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let verb = if enabled { "enable" } else { "disable" };
        if output("gnome-extensions", &[verb, UUID]).is_some() {
            return Ok(());
        }
        let write = |key: &str, value: &str| {
            output("gsettings", &["set", "org.gnome.shell", key, value]).is_some()
        };
        if switch(enabled, read, write) {
            Ok(())
        } else {
            Err(format!("Could not {verb} Nimble's GNOME extension."))
        }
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
    fn edits_an_extension_list() {
        assert!(listed("@as []").is_empty());
        let list = listed("['a@b', 'c@d']\n");
        assert_eq!(list, vec!["a@b", "c@d"]);
        assert_eq!(
            with_extension(&list, true),
            format!("['a@b', 'c@d', '{UUID}']")
        );
        let on = listed(&with_extension(&list, true));
        assert_eq!(with_extension(&on, true), with_extension(&list, true));
        assert_eq!(with_extension(&on, false), "['a@b', 'c@d']");
        assert_eq!(with_extension(&[], false), "[]");
    }

    #[test]
    fn installing_after_a_removal_runs_the_extension_at_the_next_sign_in() {
        use std::{cell::RefCell, collections::BTreeMap};

        // What GNOME's own "disable" leaves once Remove has run.
        let settings = RefCell::new(BTreeMap::from([
            (ENABLED.to_string(), "['a@b']".to_string()),
            (DISABLED.to_string(), format!("['c@d', '{UUID}']")),
        ]));
        let read = |key: &str| settings.borrow().get(key).map(|text| listed(text));
        let write = |key: &str, value: &str| {
            settings.borrow_mut().insert(key.into(), value.into());
            true
        };
        assert!(switch(true, read, write));
        assert!(turned_on(read));
        assert_eq!(settings.borrow()[DISABLED], "['c@d']");
        assert_eq!(settings.borrow()[ENABLED], format!("['a@b', '{UUID}']"));

        assert!(switch(false, read, write));
        assert!(!turned_on(read));
        assert_eq!(settings.borrow()[DISABLED], "['c@d']");
    }

    #[test]
    fn an_extension_in_both_lists_is_off() {
        let both = |_: &str| Some(vec![UUID.to_string()]);
        assert!(!turned_on(both));
        let without_the_disabled_key = |key: &str| (key == ENABLED).then(|| vec![UUID.into()]);
        assert!(turned_on(without_the_disabled_key));
    }

    #[test]
    fn reads_the_metadata_version() {
        assert_eq!(metadata_version(r#"{"version": 3}"#), Some(3));
        assert_eq!(metadata_version(r#"{"name": "x"}"#), None);
        assert_eq!(metadata_version("nope"), None);
    }
}
