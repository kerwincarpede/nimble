//! Reopen memory: the Workspace each app's closed windows were on, so a reopened
//! app's new window goes back there. Titles are kept only as hashes, and the
//! memory holds at most [`MAX_APPS`] apps for [`MAX_AGE`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::tiling::rules::AppRef;
use crate::tiling::{Observed, Shape, TilingConfig, WindowId};

pub(super) const MAX_APPS: usize = 500;
pub(super) const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Closed windows remembered for each app: enough for a few titled windows.
const PER_APP: usize = 8;
const VERSION: u32 = 1;
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// One closed window: the Workspace it was on, a hash of its title, and when
/// it closed, in seconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Closed {
    pub workspace: String,
    pub title: u64,
    pub at: u64,
    #[serde(default, skip_serializing_if = "crate::tiling::Shape::is_empty")]
    pub shape: crate::tiling::Shape,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    version: u32,
    apps: BTreeMap<String, Vec<Closed>>,
}

#[derive(Default, Clone)]
pub(super) struct Memory {
    path: Option<PathBuf>,
    apps: BTreeMap<String, Vec<Closed>>,
}

/// A stable FNV-1a hash of a title, so the memory never holds the title itself.
pub(super) fn title_hash(title: &str) -> u64 {
    title.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What identifies an app across launches: its bundle ID, else its first app
/// ID, else its name.
pub(super) fn app_key(app: AppRef<'_>) -> String {
    if let Some(bundle) = app.bundle_id.filter(|id| !id.is_empty()) {
        return format!("bundle:{bundle}");
    }
    if let Some(id) = app.app_ids.first()
        && let Ok(text) = serde_json::to_string(id)
    {
        return text;
    }
    format!("name:{}", app.name)
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

impl Memory {
    /// Reads the memory saved at `path`; a missing or unreadable file starts
    /// it empty.
    pub fn open(path: PathBuf) -> Self {
        let apps = read(&path).unwrap_or_default();
        let mut memory = Self {
            path: Some(path),
            apps,
        };
        memory.expire(now());
        memory
    }

    /// Notes that an app's window closed on `workspace`.
    #[cfg(test)]
    pub fn remember(&mut self, app: String, workspace: String, title: u64, at: u64) {
        self.remember_shaped(app, workspace, title, at, crate::tiling::Shape::default());
    }

    /// Notes that an app's window closed on `workspace` with this zone, column
    /// width and floating frame.
    pub fn remember_shaped(
        &mut self,
        app: String,
        workspace: String,
        title: u64,
        at: u64,
        shape: crate::tiling::Shape,
    ) {
        let closed = self.apps.entry(app).or_default();
        closed.retain(|entry| entry.title != title);
        closed.push(Closed {
            workspace,
            title,
            at,
            shape,
        });
        if closed.len() > PER_APP {
            closed.remove(0);
        }
        self.expire(at);
        self.save();
    }

    /// Where an app's new window goes: where its closed window with the same
    /// title was, else where its most recent one was.
    #[cfg(test)]
    pub fn recall(&self, app: &str, title: u64, at: u64) -> Option<&str> {
        self.recall_closed(app, title, at)
            .map(|entry| entry.workspace.as_str())
    }

    /// The closed window [`recall`](Self::recall) picks.
    pub fn recall_closed(&self, app: &str, title: u64, at: u64) -> Option<&Closed> {
        let closed = self.apps.get(app)?;
        let live = |entry: &&Closed| at.saturating_sub(entry.at) < MAX_AGE.as_secs();
        closed
            .iter()
            .rev()
            .filter(live)
            .find(|entry| entry.title == title)
            .or_else(|| closed.iter().rev().find(live))
    }

    /// Forgets windows on Workspaces that no longer exist.
    pub fn forget_missing(&mut self, exists: impl Fn(&str) -> bool) {
        let before: usize = self.apps.values().map(Vec::len).sum();
        for closed in self.apps.values_mut() {
            closed.retain(|entry| exists(&entry.workspace));
        }
        self.apps.retain(|_, closed| !closed.is_empty());
        let after: usize = self.apps.values().map(Vec::len).sum();
        if after != before {
            self.save();
        }
    }

    /// Drops windows older than [`MAX_AGE`] and, past [`MAX_APPS`] apps, the
    /// apps whose last window closed longest ago.
    fn expire(&mut self, at: u64) {
        for closed in self.apps.values_mut() {
            closed.retain(|entry| at.saturating_sub(entry.at) < MAX_AGE.as_secs());
        }
        self.apps.retain(|_, closed| !closed.is_empty());
        while self.apps.len() > MAX_APPS {
            let Some(oldest) = self
                .apps
                .iter()
                .min_by_key(|(_, closed)| closed.iter().map(|entry| entry.at).max())
                .map(|(app, _)| app.clone())
            else {
                break;
            };
            self.apps.remove(&oldest);
        }
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let saved = Saved {
            version: VERSION,
            apps: self.apps.clone(),
        };
        let result = serde_json::to_vec(&saved)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                if let Some(folder) = path.parent() {
                    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
                }
                let temporary = path.with_extension("json.tmp");
                std::fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
                std::fs::rename(&temporary, path).map_err(|error| error.to_string())
            });
        if let Err(error) = result {
            eprintln!("Could not save where reopened apps go: {error}");
        }
    }

    #[cfg(test)]
    pub fn apps(&self) -> usize {
        self.apps.len()
    }
}

/// Reopen memory for the engine: the zone, column width and floating frame
/// of the closed window a new window goes back to, on the Workspaces in `ids`.
pub(super) struct Recall {
    pub memory: Arc<Memory>,
    pub ids: Vec<String>,
    /// The app of each window known at the last look, minimised ones included.
    pub apps: Arc<BTreeMap<WindowId, String>>,
}

impl crate::tiling::Recall for Recall {
    fn shape(
        &self,
        window: &Observed,
        others: &[&Observed],
        members: &BTreeMap<WindowId, String>,
        config: &TilingConfig,
    ) -> Option<Shape> {
        if !config.return_reopened_apps {
            return None;
        }
        let ids: Vec<&str> = self.ids.iter().map(String::as_str).collect();
        if config.placement_for(window.app(), &ids).workspace.is_some() {
            return None;
        }
        let app = app_key(window.app());
        if others.iter().any(|other| {
            other.id != window.id && members.contains_key(&other.id) && app_key(other.app()) == app
        }) || members
            .keys()
            .any(|id| *id != window.id && self.apps.get(id) == Some(&app))
        {
            return None;
        }
        let closed = self
            .memory
            .recall_closed(&app, title_hash(&window.traits.title), now())?;
        (ids.contains(&closed.workspace.as_str()) && !closed.shape.is_empty())
            .then(|| closed.shape.clone())
    }
}

fn read(path: &std::path::Path) -> Option<BTreeMap<String, Vec<Closed>>> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let saved: Saved = serde_json::from_slice(&bytes).ok()?;
    (saved.version == VERSION).then_some(saved.apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_with_the_same_title_wins_over_the_most_recent_one() {
        let mut memory = Memory::default();
        memory.remember("app".into(), "2".into(), title_hash("Inbox"), 100);
        memory.remember("app".into(), "3".into(), title_hash("Calendar"), 200);
        assert_eq!(memory.recall("app", title_hash("Inbox"), 300), Some("2"));
        assert_eq!(memory.recall("app", title_hash("Other"), 300), Some("3"));
        assert_eq!(memory.recall("other", title_hash("Inbox"), 300), None);
    }

    #[test]
    fn windows_older_than_thirty_days_are_forgotten() {
        let mut memory = Memory::default();
        memory.remember("app".into(), "2".into(), 1, 100);
        let later = 100 + MAX_AGE.as_secs();
        assert_eq!(memory.recall("app", 1, later - 1), Some("2"));
        assert_eq!(memory.recall("app", 1, later), None);
    }

    #[test]
    fn the_memory_keeps_the_most_recent_five_hundred_apps() {
        let mut memory = Memory::default();
        for app in 0..=MAX_APPS as u64 {
            memory.remember(format!("app-{app}"), "2".into(), 1, 1000 + app);
        }
        assert_eq!(memory.apps(), MAX_APPS);
        assert_eq!(memory.recall("app-0", 1, 2000), None);
        assert_eq!(
            memory.recall(&format!("app-{MAX_APPS}"), 1, 2000),
            Some("2")
        );
    }

    #[test]
    fn a_closed_window_s_zone_width_and_frame_come_back_with_it() {
        let mut memory = Memory::default();
        let shape = crate::tiling::Shape {
            zone: Some("halves-2".into()),
            column: Some(0.6),
            frame: Some([0.1, 0.2, 0.5, 0.5]),
        };
        memory.remember_shaped("app".into(), "2".into(), 1, 100, shape.clone());
        assert_eq!(memory.recall_closed("app", 1, 200).unwrap().shape, shape);
    }

    #[test]
    fn deleted_workspaces_are_forgotten() {
        let mut memory = Memory::default();
        memory.remember("app".into(), "2".into(), 1, 100);
        memory.remember("app".into(), "gone".into(), 2, 200);
        memory.forget_missing(|workspace| workspace != "gone");
        assert_eq!(memory.recall("app", 2, 300), Some("2"));
    }

    #[test]
    fn the_memory_survives_a_restart_without_holding_titles() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reopen-memory.json");
        let mut memory = Memory::open(path.clone());
        memory.remember("app".into(), "2".into(), title_hash("Secret plan"), now());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("Secret plan"));
        let reopened = Memory::open(path);
        assert_eq!(
            reopened.recall("app", title_hash("Secret plan"), now()),
            Some("2")
        );
    }
}
