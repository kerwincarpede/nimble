use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};

use super::config::{self, ConfigStore, FILES};

pub const DEBOUNCE: Duration = Duration::from_millis(250);

pub struct ConfigWatch {
    _debouncer: Option<Debouncer<RecommendedWatcher>>,
    stop: Option<mpsc::Sender<Option<DebounceEventResult>>>,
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
    })
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    debouncer
        .watcher()
        .watch(&folder, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;
    Ok(ConfigWatch {
        _debouncer: Some(debouncer),
        stop: None,
    })
}

fn watch_parents(
    debouncer: &mut Debouncer<RecommendedWatcher>,
    watched: &mut BTreeSet<PathBuf>,
    paths: &BTreeSet<PathBuf>,
) {
    let wanted = paths
        .iter()
        .filter_map(|file| {
            file.ancestors()
                .skip(1)
                .find(|path| path.is_dir())
                .map(|parent| {
                    std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf())
                })
        })
        .collect::<BTreeSet<_>>();
    for path in wanted.difference(watched).cloned().collect::<Vec<_>>() {
        if debouncer
            .watcher()
            .watch(&path, RecursiveMode::NonRecursive)
            .is_ok()
        {
            watched.insert(path);
        }
    }
    for path in watched.difference(&wanted).cloned().collect::<Vec<_>>() {
        let _ = debouncer.watcher().unwatch(&path);
        watched.remove(&path);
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
    let mut parents = BTreeSet::new();
    watch_parents(&mut debouncer, &mut parents, &paths);
    std::thread::Builder::new()
        .name("nimble-config-watch".into())
        .spawn(move || {
            while let Ok(Some(result)) = receiver.recv() {
                let affected = match result {
                    Ok(DebouncedEventBatch::Events(events)) => events
                        .iter()
                        .any(|event| paths.iter().any(|path| path.starts_with(&event.path))),
                    _ => true,
                };
                if !affected {
                    continue;
                }
                let (next, revision, valid) = store.include_watch_state();
                if valid {
                    paths = next;
                } else {
                    paths.extend(next);
                }
                watch_parents(&mut debouncer, &mut parents, &paths);
                if last != revision {
                    let settings_changed = config::revision_part(&last, "settings")
                        != config::revision_part(&revision, "settings");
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
        store
            .save_namespace("leader", json!({"a": 1}), "none")
            .unwrap();
        let file = store.file("leaders");
        let good = std::fs::read(&file).unwrap();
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
    fn a_store_save_is_filtered_but_an_outside_write_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        store
            .save_namespace("leader", json!({"a": 1}), "none")
            .unwrap();
        let file = store.file("leaders");
        let rev = store.file_revision("leaders").unwrap();
        assert_eq!(config::last_written(&file), Some(rev.clone()));
        let seen = |store: &ConfigStore| {
            outside_revision(
                store.file_revision("leaders").unwrap(),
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
        let store = ConfigStore::new(&config);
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

    #[test]
    fn nimble_s_own_saves_are_not_announced() {
        assert_eq!(outside_revision("abc".into(), Some("abc")), None);
        assert_eq!(
            outside_revision("abc".into(), Some("xyz")),
            Some("abc".into())
        );
        assert_eq!(outside_revision("abc".into(), None), Some("abc".into()));
    }
}
