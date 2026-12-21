use std::{env, path::PathBuf, sync::OnceLock};

use gio::glib::{KeyFile, KeyFileFlags};

use super::{found_icon, icon_file};

pub(super) fn icon(id: &str) -> Option<String> {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    if id.is_empty() || id.contains('/') || id.contains('\0') {
        return None;
    }
    found_icon(id, || {
        let entry = KeyFile::new();
        [id.to_owned(), id.replacen('-', "/", 1)]
            .into_iter()
            .find(|path| {
                entry
                    .load_from_data_dirs(format!("applications/{path}.desktop"), KeyFileFlags::NONE)
                    .is_ok()
            })?;
        let name = entry.string("Desktop Entry", "Icon").ok()?;
        icon_file(&name, data_folders())
    })
}

fn data_folders() -> &'static [PathBuf] {
    static FOLDERS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    FOLDERS.get_or_init(|| {
        let home = env::var_os("HOME").map(PathBuf::from);
        let own = env::var_os("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|home| home.join(".local/share")));
        let shared = env::var_os("XDG_DATA_DIRS")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        own.into_iter()
            .chain(home.map(|home| home.join(".local/share/flatpak/exports/share")))
            .chain(env::split_paths(&shared))
            .chain(["/var/lib/flatpak/exports/share".into(), "/usr/share".into()])
            .collect()
    })
}
