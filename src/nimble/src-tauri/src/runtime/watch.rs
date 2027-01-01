use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};

use super::config::{self, ConfigStore, FILES};
use crate::bar::bar_presets;

pub const DEBOUNCE: Duration = Duration::from_millis(250);
const RETURN_CHECK: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });

fn next_batch(
    store: &ConfigStore,
    receiver: &mpsc::Receiver<Option<DebounceEventResult>>,
    missing: bool,
) -> Option<Option<DebounceEventResult>> {
    if !missing {
        return receiver.recv().ok()?.map(Some);
    }
    loop {
        match receiver.recv_timeout(RETURN_CHECK) {
            Ok(batch) => return batch.map(Some),
            Err(mpsc::RecvTimeoutError::Timeout) if store.deleted() => {}
            Err(mpsc::RecvTimeoutError::Timeout) => return Some(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

pub struct ConfigWatch {
    _debouncer: Option<Debouncer<RecommendedWatcher>>,
    stop: Option<mpsc::Sender<Option<DebounceEventResult>>>,
}

impl ConfigWatch {
    pub fn follows_includes(&self) -> bool {
        self.stop.is_some()
    }
}

impl Drop for ConfigWatch {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            let _ = stop.send(None);
        }
    }
}

pub fn touched_files(batch: &DebouncedEventBatch, folder: &Path) -> Vec<&'static str> {
    let resolved = std::fs::canonicalize(folder).ok();
    FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| match batch {
            DebouncedEventBatch::Events(events) => {
                let file = config::file_name(name);
                let given = folder.join(&file);
                let resolved = resolved.as_ref().map(|f| f.join(&file));
                events
                    .iter()
                    .any(|e| e.path == given || resolved.as_ref() == Some(&e.path))
            }
            _ => true,
        })
        .collect()
}

/// The paths a batch reports, or `None` when the watcher lost track and every
/// file should be read again.
fn event_paths(batch: &DebouncedEventBatch) -> Option<Vec<PathBuf>> {
    match batch {
        DebouncedEventBatch::Events(events) => {
            Some(events.iter().map(|e| e.path.clone()).collect())
        }
        _ => None,
    }
}

/// Whether a batch touched a bar preset file in the presets folder.
pub fn touches_presets(batch: &DebouncedEventBatch, folder: &Path) -> bool {
    event_paths(batch).is_none_or(|paths| bar_presets::touches_presets(&paths, folder))
}

/// Reads the presets folder again and reports it as the `presets` file.
fn reload_presets(
    store: &ConfigStore,
    changed: &impl Fn(Option<&str>, String),
) -> std::sync::Arc<bar_presets::Catalogue> {
    let catalogue = bar_presets::reload(store.folder());
    if let Ok(revision) = store.current_revision() {
        changed(Some(bar_presets::FOLDER), revision);
    }
    catalogue
}

/// Watches the presets folder. `start` creates it before watching anything, so
/// presets added later are seen and creating it is not reported as a change.
fn watch_presets(debouncer: &mut Debouncer<RecommendedWatcher>, folder: &Path) {
    let _ = debouncer
        .watcher()
        .watch(&bar_presets::folder(folder), RecursiveMode::NonRecursive);
}

pub fn touches_config(batch: &DebouncedEventBatch, folder: &Path) -> bool {
    !touched_files(batch, folder).is_empty()
}

pub fn outside_revision(on_disk: String, written: Option<&str>) -> Option<String> {
    (written != Some(on_disk.as_str())).then_some(on_disk)
}

pub fn outside_change(store: &ConfigStore, name: &str) -> Option<String> {
    let file = store.file(name);
    let on_disk = store.file_revision(name).ok()?;
    let seen = outside_revision(on_disk, config::last_written(&file).as_deref())?;
    config::note_seen(&file, &seen);
    store.current_revision().ok()
}

pub fn start(
    store: ConfigStore,
    changed: impl Fn(Option<&str>, String) + Send + 'static,
) -> Result<ConfigWatch, String> {
    if !store.deleted() {
        let _ = std::fs::create_dir_all(bar_presets::folder(store.folder()));
    }
    bar_presets::reload(store.folder());
    if store.uses_includes() {
        return start_includes(store, changed);
    }
    let folder = store.folder().to_path_buf();
    let watched = folder.clone();
    let mut debouncer = new_debouncer(DEBOUNCE, move |result: DebounceEventResult| {
        let Ok(batch) = result else { return };
        for name in touched_files(&batch, &watched) {
            if let Some(revision) = outside_change(&store, name) {
                changed(Some(name), revision);
            }
        }
        if touches_presets(&batch, &watched) {
            reload_presets(&store, &changed);
        }
    })
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    debouncer
        .watcher()
        .watch(&folder, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;
    watch_presets(&mut debouncer, &folder);
    Ok(ConfigWatch {
        _debouncer: Some(debouncer),
        stop: None,
    })
}

fn parents(paths: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    paths
        .iter()
        .filter_map(|file| {
            file.ancestors()
                .skip(1)
                .find(|path| path.is_dir())
                .map(|parent| {
                    std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf())
                })
        })
        .collect()
}

/// Watches exactly the wanted folders, and says whether that changed anything.
/// Old folders go first and the wanted ones are all watched again: a folder
/// that became a link would take the watch on its target with it.
fn watch_folders(
    debouncer: &mut Debouncer<RecommendedWatcher>,
    watched: &mut BTreeSet<PathBuf>,
    wanted: &BTreeSet<PathBuf>,
) -> bool {
    if watched == wanted {
        return false;
    }
    for path in watched.difference(wanted) {
        let _ = debouncer.watcher().unwatch(path);
    }
    let now = wanted
        .iter()
        .filter(|path| {
            debouncer
                .watcher()
                .watch(path, RecursiveMode::NonRecursive)
                .is_ok()
        })
        .cloned()
        .collect();
    let earlier = std::mem::replace(watched, now);
    earlier != *watched
}

#[derive(PartialEq, Eq)]
struct ThemeFiles {
    folder: Option<PathBuf>,
    paths: BTreeSet<PathBuf>,
}

impl ThemeFiles {
    fn find(folder: &Path) -> Self {
        let presets = bar_presets::folder(folder);
        let mut paths = BTreeSet::from([presets.clone()]);
        for file in bar_presets::files(folder) {
            paths.extend(std::fs::canonicalize(&file));
            paths.insert(file);
        }
        Self {
            folder: std::fs::canonicalize(presets).ok(),
            paths: config::watched_paths(paths),
        }
    }

    fn folders(&self) -> BTreeSet<PathBuf> {
        let mut folders = parents(&self.paths);
        folders.extend(self.folder.clone());
        folders
    }

    fn touched(&self, batch: &DebouncedEventBatch, folder: &Path) -> bool {
        touches_presets(batch, folder)
            || event_paths(batch).is_some_and(|paths| {
                paths
                    .iter()
                    .any(|path| self.paths.contains(path) && !path.is_dir())
            })
    }
}

fn start_includes(
    store: ConfigStore,
    changed: impl Fn(Option<&str>, String) + Send + 'static,
) -> Result<ConfigWatch, String> {
    let (sender, receiver) = mpsc::channel();
    let events = sender.clone();
    let mut debouncer = new_debouncer(DEBOUNCE, move |result| {
        let _ = events.send(Some(result));
    })
    .map_err(|e| e.to_string())?;
    let (mut paths, mut last, _) = store.include_watch_state();
    let folder = store.folder().to_path_buf();
    let mut themes = ThemeFiles::find(&folder);
    let mut watched = BTreeSet::new();
    let wanted = |paths: &BTreeSet<PathBuf>, themes: &ThemeFiles| {
        let mut folders = parents(paths);
        folders.extend(themes.folders());
        folders
    };
    watch_folders(&mut debouncer, &mut watched, &wanted(&paths, &themes));
    let mut missing = store.deleted() || config::held_upgrade(&folder).is_some();
    std::thread::Builder::new()
        .name("nimble-config-watch".into())
        .spawn(move || {
            while let Some(result) = next_batch(&store, &receiver, missing) {
                missing = store.deleted();
                let returned = result.is_none();
                let mut themes_moved = false;
                // A folder can change between being found and being watched, so
                // look again after each new watch.
                loop {
                    let found = ThemeFiles::find(&folder);
                    if found == themes {
                        break;
                    }
                    themes = found;
                    themes_moved = true;
                    watch_folders(&mut debouncer, &mut watched, &wanted(&paths, &themes));
                }
                if themes_moved
                    || result
                        .as_ref()
                        .and_then(|result| result.as_ref().ok())
                        .is_some_and(|batch| themes.touched(batch, &folder))
                {
                    reload_presets(&store, &changed);
                }
                let affected = match result {
                    Some(Ok(DebouncedEventBatch::Events(events))) => events
                        .iter()
                        .any(|event| paths.iter().any(|path| path.starts_with(&event.path))),
                    _ => true,
                };
                if !affected {
                    continue;
                }
                let revision = loop {
                    let (next, revision, valid) = store.include_watch_state();
                    if valid {
                        paths = next;
                    } else {
                        paths.extend(next);
                    }
                    if !watch_folders(&mut debouncer, &mut watched, &wanted(&paths, &themes)) {
                        break revision;
                    }
                };
                if last != revision || returned {
                    let settings_changed = config::revision_part(&last, "settings")
                        != config::revision_part(&revision, "settings")
                        || returned;
                    last = revision.clone();
                    changed(
                        Some(if settings_changed {
                            "settings"
                        } else {
                            "configuration"
                        }),
                        revision,
                    );
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(ConfigWatch {
        _debouncer: None,
        stop: Some(sender),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify_debouncer_mini::{DebouncedEvent, DebouncedEventKind};
    use serde_json::json;

    fn batch(path: PathBuf) -> DebouncedEventBatch {
        DebouncedEventBatch::Events(vec![DebouncedEvent::new(path, DebouncedEventKind::Any)])
    }

    #[test]
    fn only_the_configuration_files_count() {
        let folder = Path::new("/c");
        assert_eq!(
            touched_files(&batch(folder.join("tiling.toml")), folder),
            ["tiling"]
        );
        assert!(!touches_config(
            &batch(folder.join("tiling.last-good.toml")),
            folder
        ));
        assert!(!touches_config(&batch(folder.join("nimble.json")), folder));
    }

    #[test]
    fn preset_files_are_watched_apart_from_the_configuration_files() {
        let folder = Path::new("/c");
        let preset = batch(folder.join("presets").join("studio.toml"));
        assert!(touches_presets(&preset, folder));
        assert!(!touches_config(&preset, folder));
        assert!(!touches_presets(&batch(folder.join("tiling.toml")), folder));
    }

    #[test]
    fn a_new_preset_file_reloads_the_catalogue_and_is_announced() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let presets = bar_presets::folder(dir.path());
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join("watched.toml"), "type = \"bar\"\n").unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        let catalogue = reload_presets(&store, &|file: Option<&str>, _| {
            seen.lock().unwrap().push(file.map(str::to_string));
        });
        assert_eq!(*seen.lock().unwrap(), [Some("presets".to_string())]);
        assert!(catalogue.get("watched").is_some());
    }

    #[test]
    fn watches_both_bench_filenames() {
        let folder = Path::new("/c");
        for (file, stem) in [
            ("benches.toml", "benches"),
            ("workspaces.toml", "workspaces"),
        ] {
            assert_eq!(touched_files(&batch(folder.join(file)), folder), [stem]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_folder_matches_as_given_or_resolved_paths() {
        let real = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let linked = home.path().join("nimble");
        std::os::unix::fs::symlink(real.path(), &linked).unwrap();
        let resolved = std::fs::canonicalize(real.path()).unwrap();
        assert!(touches_config(&batch(linked.join("leaders.toml")), &linked));
        assert!(touches_config(
            &batch(resolved.join("leaders.toml")),
            &linked
        ));
        assert!(!touches_config(
            &batch(resolved.join("other.json")),
            &linked
        ));
    }

    #[test]
    fn a_broken_file_repaired_to_what_nimble_wrote_is_announced() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let file = store.file("leaders");
        let good = b"version = 1\n".to_vec();
        std::fs::write(&file, &good).unwrap();
        config::note_seen(&file, &config::revision(Some(&good)));
        assert_eq!(outside_change(&store, "leaders"), None);
        let mut broken = good.clone();
        broken.extend_from_slice(b"broken = = \n");
        std::fs::write(&file, &broken).unwrap();
        let first = outside_change(&store, "leaders");
        assert!(first.is_some());
        assert_eq!(outside_change(&store, "leaders"), None);
        std::fs::write(&file, &good).unwrap();
        let repaired = outside_change(&store, "leaders");
        assert!(repaired.is_some());
        assert_ne!(repaired, first);
        assert!(store.load().unwrap().recovered_from.is_none());
    }

    #[test]
    fn a_seeding_write_is_filtered_but_an_outside_write_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).with_local(local.path());
        let file = store.file("tiling");
        std::fs::write(&file, "version = 1\n").unwrap();
        store
            .seed_earlier_workspaces(local.path(), |namespaces| {
                namespaces.insert("desks".into(), json!({"named": [{"name": "1"}]}));
                Ok(())
            })
            .unwrap();
        let rev = store.file_revision("tiling").unwrap();
        assert_eq!(config::last_written(&file), Some(rev.clone()));
        let seen = |store: &ConfigStore| {
            outside_revision(
                store.file_revision("tiling").unwrap(),
                config::last_written(&file).as_deref(),
            )
        };
        assert_eq!(seen(&store), None);
        std::fs::write(&file, "version = 1\n").unwrap();
        let outside = seen(&store);
        assert!(outside.is_some());
        assert_ne!(outside, Some(rev));
    }

    #[test]
    fn reloads_a_nested_file_and_a_new_include_without_restarting_the_watcher() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        let parts = root.path().join("custom");
        std::fs::create_dir(&config).unwrap();
        std::fs::create_dir(&parts).unwrap();
        let settings = config.join("settings.toml");
        let theme = parts.join("theme.toml");
        let appearance = parts.join("appearance.toml");
        std::fs::write(&theme, "[settings]\ntheme = \"light\"\n").unwrap();
        std::fs::write(
            &settings,
            "version = 2\ninclude = [\"../custom/theme.toml\"]\n",
        )
        .unwrap();
        let store = ConfigStore::new(&config).upgraded();
        let (events, recorded) = mpsc::channel();
        let _watch = start(store.clone(), move |file, _| {
            events.send(file.map(str::to_owned)).unwrap();
        })
        .unwrap();
        std::fs::write(&theme, "[settings]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(
            recorded
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
                .as_deref(),
            Some("settings")
        );
        assert_eq!(
            store.peek().unwrap().namespaces["settings"]["theme"],
            "dark"
        );
        std::fs::write(
            &settings,
            "version = 2\ninclude = [\"../custom/appearance.toml\"]\n",
        )
        .unwrap();
        recorded.recv_timeout(Duration::from_secs(5)).unwrap();
        let resolved = std::fs::canonicalize(&parts)
            .unwrap()
            .join("appearance.toml");
        assert!(store.include_watch_state().0.contains(&resolved));
        std::fs::write(&appearance, "[settings]\ntheme = \"light\"\n").unwrap();
        recorded.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            store.peek().unwrap().namespaces["settings"]["theme"],
            "light"
        );
    }

    #[cfg(unix)]
    fn announced(events: &mpsc::Receiver<Option<String>>, file: &str) {
        loop {
            let heard = events
                .recv_timeout(Duration::from_secs(5))
                .unwrap_or_else(|_| panic!("{file} was not announced"));
            if heard.as_deref() == Some(file) {
                return;
            }
        }
    }

    #[cfg(unix)]
    fn watched_folder(folder: &Path) -> (ConfigWatch, mpsc::Receiver<Option<String>>) {
        let store = ConfigStore::new(folder).upgraded();
        let (events, recorded) = mpsc::channel();
        let watch = start(store, move |file, _| {
            let _ = events.send(file.map(str::to_owned));
        })
        .unwrap();
        (watch, recorded)
    }

    #[cfg(unix)]
    #[test]
    fn pointing_a_folder_link_at_another_theme_reloads_the_included_file() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        let current = root.path().join("state").join("current");
        for folder in ["config", "state", "themes/a", "themes/b"] {
            std::fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        for (theme, look) in [("a", "light"), ("b", "dark")] {
            std::fs::write(
                root.path().join("themes").join(theme).join("nimble.toml"),
                format!("[settings]\ntheme = \"{look}\"\n"),
            )
            .unwrap();
        }
        std::os::unix::fs::symlink("../themes/a", &current).unwrap();
        std::fs::write(
            config.join("settings.toml"),
            "version = 2\ninclude = [\"../state/current/nimble.toml\"]\n",
        )
        .unwrap();
        let (_watch, events) = watched_folder(&config);
        std::fs::remove_file(&current).unwrap();
        std::os::unix::fs::symlink("../themes/b", &current).unwrap();
        announced(&events, "settings");
        let theme = ConfigStore::new(&config)
            .peek_namespace("settings")
            .unwrap()
            .unwrap();
        assert_eq!(theme["theme"], "dark");
    }

    #[cfg(unix)]
    #[test]
    fn editing_the_file_a_theme_links_to_reloads_the_themes() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        let dotfiles = root.path().join("dotfiles");
        std::fs::create_dir_all(config.join("presets")).unwrap();
        std::fs::create_dir(&dotfiles).unwrap();
        let studio = dotfiles.join("studio.toml");
        std::fs::write(&studio, "type = \"bar\"\n").unwrap();
        std::os::unix::fs::symlink(&studio, config.join("presets/studio.toml")).unwrap();
        let (_watch, events) = watched_folder(&config);
        std::fs::write(&studio, "type = \"bar\"\nname = \"Studio\"\n").unwrap();
        announced(&events, "presets");
        std::fs::write(&studio, "type = \"bar\"\nname = \"Again\"\n").unwrap();
        announced(&events, "presets");
    }

    #[cfg(unix)]
    #[test]
    fn themes_still_reload_after_the_configuration_folder_becomes_a_link() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        let moved = root.path().join("dotfiles");
        std::fs::create_dir_all(config.join("presets")).unwrap();
        let (_watch, events) = watched_folder(&config);
        std::fs::rename(&config, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &config).unwrap();
        announced(&events, "presets");
        std::fs::write(moved.join("presets/new.toml"), "type = \"bar\"\n").unwrap();
        announced(&events, "presets");
    }

    #[cfg(unix)]
    #[test]
    fn a_save_seen_through_a_linked_folder_is_still_nimble_s_own() {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("dotfiles");
        let linked = root.path().join("config");
        std::fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &linked).unwrap();
        for exists in [false, true] {
            if exists {
                std::fs::write(real.join("tiling.toml"), "inner = 1\n").unwrap();
            }
            let saved = format!("saved, {exists}");
            config::note_seen(&real.join("tiling.toml"), &saved);
            assert_eq!(
                config::last_written(&linked.join("tiling.toml")),
                Some(saved)
            );
        }
    }

    #[test]
    fn nimble_s_own_saves_are_not_announced() {
        assert_eq!(outside_revision("abc".into(), Some("abc")), None);
        assert_eq!(
            outside_revision("abc".into(), Some("xyz")),
            Some("abc".into())
        );
        assert_eq!(outside_revision("abc".into(), None), Some("abc".into()));
    }

    #[test]
    fn a_missing_folder_that_returns_without_a_file_event_is_noticed() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("drive");
        std::fs::create_dir(&folder).unwrap();
        let root = folder.join("settings.toml");
        let settings = "version = 2\n[settings]\ntheme = \"dark\"\n";
        std::fs::write(&root, settings).unwrap();
        let store = ConfigStore::new(&folder).with_local(home.path().join("local"));
        store.load().unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(store.deleted());
        let (_events, receiver) = mpsc::channel();
        let (done, noticed) = mpsc::channel();
        std::thread::spawn(move || {
            let _ =
                done.send(next_batch(&store, &receiver, true).is_some_and(|batch| batch.is_none()));
        });
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(&root, settings).unwrap();
        assert!(noticed.recv_timeout(Duration::from_secs(10)).unwrap());
    }
}
