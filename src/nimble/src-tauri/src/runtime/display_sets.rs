//! Remembered sets of displays: for each set of connected displays, which
//! display each Workspace uses, what each display last showed, which display
//! had focus, an optional name and a Bench to run when the set connects.
//!
//! A set's name, Bench and Workspace displays live in `settings.toml` on this
//! computer only, next to `workspaceDisplays`, most recently connected first.
//! What each display showed and the focused Workspace change with every
//! switch, so they live in [`SELECTIONS_FILE`] in the local data folder,
//! beside the saved tiling layout, written on a thread of their own.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::config::{ConfigError, ConfigStore};
use super::known_displays::display_label;
use super::settings::SETTINGS;

pub const DISPLAY_SETS: &str = "displaySets";

/// How many sets Nimble keeps; the least recently connected goes first.
pub const MAX_SETS: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Member {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySet {
    /// Stays the same when a display in the set comes back with a new ID.
    pub id: String,
    pub displays: Vec<Member>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The Bench to run when the set connects while Nimble runs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bench: String,
    /// Workspace ID to the display it uses with this set.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub workspaces: BTreeMap<String, String>,
    /// Display ID to the ID of the Workspace it showed last, read from
    /// [`Selections`], never from settings.
    #[serde(skip)]
    pub shown: BTreeMap<String, String>,
    /// The ID of the Workspace that had focus last, read from [`Selections`].
    #[serde(skip)]
    pub focused: String,
}

/// The set the connected displays make, kept so a Workspace edit can save
/// for it without the caller knowing which displays are connected.
static CONNECTED: Mutex<Option<String>> = Mutex::new(None);

pub fn connected_set() -> Option<String> {
    CONNECTED.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

fn set_connected(id: Option<String>) {
    *CONNECTED.lock().unwrap_or_else(|p| p.into_inner()) = id;
}

pub fn read(settings: Option<&Value>) -> Vec<DisplaySet> {
    settings
        .and_then(|settings| settings.get(DISPLAY_SETS))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|set| serde_json::from_value(set.clone()).ok())
        .collect()
}

fn write_into(settings: &mut Map<String, Value>, sets: &[DisplaySet]) {
    if sets.is_empty() {
        settings.remove(DISPLAY_SETS);
    } else {
        settings.insert(DISPLAY_SETS.into(), json!(sets));
    }
}

fn key(live: &[(String, String)]) -> String {
    let mut ids: Vec<&str> = live.iter().map(|(id, _)| id.as_str()).collect();
    ids.sort_unstable();
    ids.join("+")
}

/// The connected displays `set` matches, by ID or else by a name only one
/// connected display has, or `None` when it is a different set.
fn matching(set: &DisplaySet, live: &[(String, String)]) -> Option<Vec<Member>> {
    if set.displays.len() != live.len() {
        return None;
    }
    let mut used: Vec<&str> = Vec::new();
    let mut members = Vec::new();
    for member in &set.displays {
        let found = live
            .iter()
            .find(|(id, _)| id == &member.id)
            .or_else(|| {
                let label = display_label(&member.name);
                let mut named = live.iter().filter(|(_, name)| display_label(name) == label);
                let first = named.next()?;
                named.next().is_none().then_some(first)
            })
            .filter(|(id, _)| !used.contains(&id.as_str()))?;
        used.push(&found.0);
        members.push(Member {
            id: found.0.clone(),
            name: found.1.clone(),
        });
    }
    Some(members)
}

fn find(sets: &[DisplaySet], live: &[(String, String)]) -> Option<(usize, Vec<Member>)> {
    let exact = sets.iter().position(|set| {
        set.displays.len() == live.len()
            && set
                .displays
                .iter()
                .all(|member| live.iter().any(|(id, _)| id == &member.id))
    });
    exact
        .and_then(|index| Some((index, matching(&sets[index], live)?)))
        .or_else(|| {
            sets.iter()
                .enumerate()
                .find_map(|(index, set)| Some((index, matching(set, live)?)))
        })
}

/// A set that has just connected; `known` when Nimble remembered it, and
/// `left` the set connected before it, `None` at startup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub set: DisplaySet,
    pub known: bool,
    pub left: Option<String>,
}

fn modify<T>(
    store: &ConfigStore,
    change: impl FnOnce(&mut Vec<DisplaySet>) -> T,
) -> Result<T, ConfigError> {
    let mut result = None;
    store.modify_namespace(SETTINGS, |current| {
        let mut settings = match current.take() {
            Some(Value::Object(fields)) => fields,
            _ => Map::new(),
        };
        let mut sets = read(Some(&Value::Object(settings.clone())));
        result = Some(change(&mut sets));
        write_into(&mut settings, &sets);
        *current = Some(Value::Object(settings));
    })?;
    Ok(result.expect("the change ran"))
}

/// Notes that `live` displays are connected: finds or adds their set, makes
/// it the most recent and keeps the [`MAX_SETS`] most recent.
pub fn connect(store: &ConfigStore, live: &[(String, String)]) -> Result<Arrival, ConfigError> {
    let arrival = modify(store, |sets| {
        let (set, known) = match find(sets, live) {
            Some((index, members)) => {
                let mut set = sets.remove(index);
                set.displays = members;
                (set, true)
            }
            None => (
                DisplaySet {
                    id: key(live),
                    displays: live
                        .iter()
                        .map(|(id, name)| Member {
                            id: id.clone(),
                            name: name.clone(),
                        })
                        .collect(),
                    ..DisplaySet::default()
                },
                false,
            ),
        };
        sets.insert(0, set.clone());
        sets.truncate(MAX_SETS);
        Arrival {
            set,
            known,
            left: connected_set(),
        }
    })?;
    set_connected(Some(arrival.set.id.clone()));
    Ok(arrival)
}

/// Each Workspace's display with the connected set: its memory for that set,
/// else **Preferred display**. A Workspace with neither waits on the main display.
pub fn resolve(settings: Option<&Value>, set: Option<&str>) -> Option<Value> {
    let preferences = settings.and_then(|settings| settings.get(crate::manager::DESK_DISPLAYS));
    let Some(set) = set.and_then(|id| read(settings).into_iter().find(|s| s.id == id)) else {
        return preferences.cloned();
    };
    if set.workspaces.is_empty() {
        return preferences.cloned();
    }
    let mut displays = preferences
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (workspace, display) in set.workspaces {
        displays.insert(workspace, Value::String(display));
    }
    Some(Value::Object(displays))
}

/// Saves `display` for the Workspace `id` with the connected set inside a
/// settings value being edited, or forgets it when `display` is empty.
pub fn remember_workspace(settings: &mut Value, id: &str, display: &str) {
    let Some(connected) = connected_set() else {
        return;
    };
    let Some(fields) = settings.as_object_mut() else {
        return;
    };
    let mut sets = read(Some(&Value::Object(fields.clone())));
    let Some(set) = sets.iter_mut().find(|set| set.id == connected) else {
        return;
    };
    if display.is_empty() {
        set.workspaces.remove(id);
    } else {
        set.workspaces.insert(id.to_owned(), display.to_owned());
    }
    write_into(fields, &sets);
}

/// Forgets every set that includes the display `id`.
pub fn forget_display(store: &ConfigStore, id: &str) -> Result<bool, ConfigError> {
    let settings = store.read_namespace(SETTINGS)?;
    if !read(settings.as_ref())
        .iter()
        .any(|set| set.displays.iter().any(|member| member.id == id))
    {
        return Ok(false);
    }
    modify(store, |sets| {
        sets.retain(|set| !set.displays.iter().any(|member| member.id == id));
    })?;
    Ok(true)
}

/// Names a set, or clears its name when `name` is empty.
pub fn rename(store: &ConfigStore, set: &str, name: &str) -> Result<bool, ConfigError> {
    edit(store, set, |found| found.name = name.trim().to_owned())
}

/// Chooses the Bench to run when a set connects, or none when `bench` is empty.
pub fn choose_bench(store: &ConfigStore, set: &str, bench: &str) -> Result<bool, ConfigError> {
    edit(store, set, |found| found.bench = bench.trim().to_owned())
}

/// Forgets one set.
pub fn forget(store: &ConfigStore, set: &str) -> Result<bool, ConfigError> {
    modify(store, |sets| {
        let before = sets.len();
        sets.retain(|found| found.id != set);
        before != sets.len()
    })
}

fn edit(
    store: &ConfigStore,
    set: &str,
    change: impl FnOnce(&mut DisplaySet),
) -> Result<bool, ConfigError> {
    modify(store, |sets| {
        match sets.iter_mut().find(|found| found.id == set) {
            Some(found) => {
                change(found);
                true
            }
            None => false,
        }
    })
}

/// The remembered sets, most recently connected first.
pub fn list(store: &ConfigStore) -> Vec<DisplaySet> {
    read(store.read_namespace(SETTINGS).ok().flatten().as_ref())
}

/// The local file that keeps what each set's displays showed.
pub const SELECTIONS_FILE: &str = "display-sets.json";

const SELECTIONS_VERSION: u32 = 1;
const MAX_SELECTION_BYTES: u64 = 1024 * 1024;

/// What a set's displays showed, by display ID, and the focused Workspace,
/// each by Workspace ID.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Selection {
    #[serde(default)]
    pub shown: BTreeMap<String, String>,
    #[serde(default)]
    pub focused: String,
}

#[derive(Deserialize, Serialize)]
struct SavedSelections {
    version: u32,
    sets: BTreeMap<String, Selection>,
}

enum Write {
    Bytes(Vec<u8>),
    #[cfg(test)]
    Flush(Sender<()>),
}

/// Each set's [`Selection`], kept in memory and written to [`SELECTIONS_FILE`]
/// by a writer thread, so a Workspace switch never waits on the disk and
/// never touches `settings.toml`.
#[derive(Default)]
pub struct Selections {
    path: Option<PathBuf>,
    sets: Mutex<BTreeMap<String, Selection>>,
    writer: Mutex<Option<Sender<Write>>>,
}

fn read_selections(path: &std::path::Path) -> Option<BTreeMap<String, Selection>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_SELECTION_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_SELECTION_BYTES {
        return None;
    }
    let saved: SavedSelections = serde_json::from_slice(&bytes).ok()?;
    (saved.version == SELECTIONS_VERSION).then_some(saved.sets)
}

fn write_selections(path: &std::path::Path, bytes: &[u8]) {
    if let Err(error) = super::config::write_atomic(path, bytes) {
        eprintln!("Nimble could not save what these displays showed: {error}");
    }
}

impl Selections {
    /// Reads the selections saved at `path`; a missing or unreadable file
    /// starts empty.
    pub fn open(path: PathBuf) -> Self {
        Self {
            sets: Mutex::new(read_selections(&path).unwrap_or_default()),
            path: Some(path),
            writer: Mutex::new(None),
        }
    }

    /// What the set `id` last showed.
    pub fn get(&self, id: &str) -> Selection {
        self.sets
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .cloned()
            .unwrap_or_default()
    }

    /// Saves what the displays of the set `id` show and the focused
    /// Workspace, returning whether they changed.
    pub fn remember(&self, id: &str, shown: &BTreeMap<String, String>, focused: &str) -> bool {
        let selection = Selection {
            shown: shown.clone(),
            focused: focused.to_owned(),
        };
        self.change(|sets| {
            if sets.get(id) == Some(&selection) {
                return false;
            }
            sets.insert(id.to_owned(), selection);
            true
        })
    }

    /// Keeps only the selections of the sets `keep` names.
    pub fn retain(&self, keep: &[&str]) -> bool {
        self.change(|sets| {
            let before = sets.len();
            sets.retain(|id, _| keep.contains(&id.as_str()));
            before != sets.len()
        })
    }

    fn change(&self, change: impl FnOnce(&mut BTreeMap<String, Selection>) -> bool) -> bool {
        let bytes = {
            let mut sets = self.sets.lock().unwrap_or_else(|p| p.into_inner());
            if !change(&mut sets) {
                return false;
            }
            serde_json::to_vec(&SavedSelections {
                version: SELECTIONS_VERSION,
                sets: sets.clone(),
            })
        };
        match bytes {
            Ok(bytes) => self.send(Write::Bytes(bytes)),
            Err(error) => eprintln!("Nimble could not save what these displays showed: {error}"),
        }
        true
    }

    fn send(&self, write: Write) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let mut writer = self.writer.lock().unwrap_or_else(|p| p.into_inner());
        let sender = writer.get_or_insert_with(|| {
            let (sender, receiver) = channel::<Write>();
            let spawned = std::thread::Builder::new()
                .name("nimble-display-sets".into())
                .spawn(move || {
                    while let Ok(write) = receiver.recv() {
                        let mut latest = None;
                        #[cfg(test)]
                        let mut flushed = Vec::new();
                        for write in std::iter::once(write).chain(receiver.try_iter()) {
                            match write {
                                Write::Bytes(bytes) => latest = Some(bytes),
                                #[cfg(test)]
                                Write::Flush(done) => flushed.push(done),
                            }
                        }
                        if let Some(bytes) = latest {
                            write_selections(&path, &bytes);
                        }
                        #[cfg(test)]
                        for done in flushed {
                            let _ = done.send(());
                        }
                    }
                });
            if let Err(error) = spawned {
                eprintln!("Nimble could not start saving what these displays showed: {error}");
            }
            sender
        });
        let _ = sender.send(write);
    }

    /// Waits until every change so far is on disk.
    #[cfg(test)]
    pub fn flush(&self) {
        let (done, wait) = channel();
        self.send(Write::Flush(done));
        let _ = wait.recv_timeout(std::time::Duration::from_secs(10));
    }
}

/// Tests that use the connected set, which the process shares, run one at a time.
#[cfg(test)]
pub(crate) static TEST_SERIAL: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn reset_connected() {
    set_connected(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
            .collect()
    }

    fn store() -> (tempfile::TempDir, ConfigStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        (dir, store)
    }

    fn settings(store: &ConfigStore) -> Option<Value> {
        store.read_namespace(SETTINGS).unwrap()
    }

    fn move_workspace(store: &ConfigStore, id: &str, display: &str) {
        store
            .modify_namespace(SETTINGS, |current| {
                let settings = current.get_or_insert_with(|| json!({}));
                remember_workspace(settings, id, display);
            })
            .unwrap();
    }

    use super::TEST_SERIAL as SERIAL;

    #[test]
    fn two_sets_keep_their_own_workspace_displays_and_preferred_display_fills_the_rest() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (_dir, store) = store();
        super::super::settings::save(
            &store,
            crate::manager::DESK_DISPLAYS,
            json!({"code": "Studio", "mail": "Built-in"}),
        )
        .unwrap();
        let office = live(&[("1", "Built-in"), ("S", "Studio")]);
        let home = live(&[("1", "Built-in"), ("L", "LG")]);

        assert!(!connect(&store, &office).unwrap().known);
        move_workspace(&store, "code", "S");
        assert!(!connect(&store, &home).unwrap().known);
        move_workspace(&store, "code", "L");

        let office_again = connect(&store, &office).unwrap();
        assert!(office_again.known);
        let resolved = resolve(settings(&store).as_ref(), connected_set().as_deref());
        assert_eq!(resolved, Some(json!({"code": "S", "mail": "Built-in"})));
        connect(&store, &home).unwrap();
        let resolved = resolve(settings(&store).as_ref(), connected_set().as_deref());
        assert_eq!(resolved, Some(json!({"code": "L", "mail": "Built-in"})));
        assert_eq!(
            super::super::settings::resolve(&store, crate::manager::DESK_DISPLAYS),
            Some(json!({"code": "Studio", "mail": "Built-in"})),
            "Preferred display is never rewritten"
        );
        reset_connected();
    }

    #[test]
    fn a_laptop_alone_and_a_closed_lid_are_sets_of_their_own() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (_dir, store) = store();
        connect(&store, &live(&[("1", "Built-in"), ("S", "Studio")])).unwrap();
        assert!(!connect(&store, &live(&[("1", "Built-in")])).unwrap().known);
        assert!(!connect(&store, &live(&[("S", "Studio")])).unwrap().known);
        assert_eq!(list(&store).len(), 3);
        assert_eq!(list(&store)[0].id, "S");
        reset_connected();
    }

    #[test]
    fn a_display_with_a_new_id_is_matched_by_a_name_only_it_has() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (_dir, store) = store();
        connect(&store, &live(&[("1", "Built-in"), ("S", "Studio")])).unwrap();
        move_workspace(&store, "code", "S2");
        let back = connect(&store, &live(&[("1", "Built-in"), ("S2", "Studio")])).unwrap();
        assert!(back.known);
        assert_eq!(back.set.id, "1+S");
        assert_eq!(back.set.displays[1].id, "S2");
        assert_eq!(list(&store).len(), 1);

        let twins = live(&[("1", "Built-in"), ("A", "Panel"), ("B", "Panel")]);
        connect(&store, &twins).unwrap();
        let swapped = live(&[("1", "Built-in"), ("C", "Panel"), ("D", "Panel")]);
        assert!(
            !connect(&store, &swapped).unwrap().known,
            "two displays with one name are not guessed at"
        );
        reset_connected();
    }

    #[test]
    fn only_the_twenty_most_recent_sets_are_kept() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (_dir, store) = store();
        for index in 0..=MAX_SETS {
            let id = format!("D{index}");
            connect(&store, &live(&[(&id, &id)])).unwrap();
        }
        let sets = list(&store);
        assert_eq!(sets.len(), MAX_SETS);
        assert_eq!(sets[0].id, format!("D{MAX_SETS}"));
        assert!(sets.iter().all(|set| set.id != "D0"));
        reset_connected();
    }

    #[test]
    fn forgetting_a_display_forgets_every_set_that_includes_it() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (_dir, store) = store();
        connect(&store, &live(&[("1", "Built-in"), ("S", "Studio")])).unwrap();
        connect(&store, &live(&[("S", "Studio")])).unwrap();
        connect(&store, &live(&[("1", "Built-in")])).unwrap();
        assert!(forget_display(&store, "S").unwrap());
        assert!(!forget_display(&store, "S").unwrap());
        assert_eq!(
            list(&store)
                .iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>(),
            ["1"]
        );
        assert!(forget(&store, "1").unwrap());
        assert!(settings(&store).is_none_or(|settings| settings.get(DISPLAY_SETS).is_none()));
        reset_connected();
    }

    #[test]
    fn a_set_keeps_its_name_bench_and_what_each_display_showed() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (_dir, store) = store();
        let office = live(&[("1", "Built-in"), ("S", "Studio")]);
        let id = connect(&store, &office).unwrap().set.id;
        assert!(rename(&store, &id, " Office ").unwrap());
        assert!(choose_bench(&store, &id, "Desk").unwrap());
        assert!(!rename(&store, "missing", "Home").unwrap());

        let laptop = connect(&store, &live(&[("1", "Built-in")])).unwrap();
        assert_eq!(laptop.left.as_deref(), Some(id.as_str()));
        let back = connect(&store, &office).unwrap();
        assert_eq!(back.set.name, "Office");
        assert_eq!(back.set.bench, "Desk");
        reset_connected();
    }

    #[test]
    fn what_each_display_showed_is_kept_in_the_local_file_and_not_in_settings() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let (dir, store) = store();
        let id = connect(&store, &live(&[("1", "Built-in"), ("S", "Studio")]))
            .unwrap()
            .set
            .id;
        let before = std::fs::read(store.folder().join("settings.toml")).ok();
        let path = dir.path().join("local").join(SELECTIONS_FILE);
        let selections = Selections::open(path.clone());
        let shown = BTreeMap::from([("S".to_owned(), "code".to_owned())]);
        assert!(selections.remember(&id, &shown, "code"));
        assert!(!selections.remember(&id, &shown, "code"));
        assert!(selections.remember("old", &shown, "mail"));
        selections.flush();
        assert_eq!(
            std::fs::read(store.folder().join("settings.toml")).ok(),
            before,
            "a switch never rewrites settings.toml"
        );

        let restarted = Selections::open(path.clone());
        assert_eq!(restarted.get(&id).shown, shown);
        assert_eq!(restarted.get(&id).focused, "code");
        assert!(restarted.retain(&[id.as_str()]));
        restarted.flush();
        assert_eq!(Selections::open(path).get("old"), Selection::default());
        reset_connected();
    }
}
