use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::config::{ConfigError, ConfigStore};
use super::settings::SETTINGS;

pub const KNOWN_DISPLAYS: &str = "knownDisplays";
const IDENTICAL_DISPLAYS: &str = "identicalDisplays";

const MAX_TEXT: usize = 512;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownDisplay {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_ids: Vec<String>,
}

impl KnownDisplay {
    pub fn has_id(&self, id: &str) -> bool {
        self.id == id || self.other_ids.iter().any(|other| other == id)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplaySettings {
    pub known: Vec<KnownDisplay>,
    pub workspace_displays: SavedDisplays,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedDisplays {
    pub displays: Option<Value>,
    only_when_connected: Vec<String>,
}

impl SavedDisplays {
    pub fn of(settings: Option<&Value>) -> Self {
        Self {
            displays: workspace_displays(settings),
            only_when_connected: settings
                .and_then(|settings| settings.get(crate::manager::ONLY_WHEN_CONNECTED))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|workspace| workspace.as_str().map(str::to_owned))
                .collect(),
        }
    }

    pub fn only_when_connected(&self, id: &str, name: &str) -> bool {
        self.only_when_connected
            .iter()
            .any(|workspace| workspace == id || workspace == name)
    }
}

impl DisplaySettings {
    pub fn read(store: &ConfigStore) -> Self {
        let settings = store.reread_namespace(SETTINGS).ok().flatten();
        Self {
            known: monitors(&Remembered::of(settings.as_ref())),
            workspace_displays: SavedDisplays::of(settings.as_ref()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Remembered {
    names: BTreeMap<String, String>,
    identical: BTreeSet<String>,
}

impl Remembered {
    fn of(settings: Option<&Value>) -> Self {
        Self {
            names: names_in(settings),
            identical: settings
                .and_then(|settings| settings.get(IDENTICAL_DISPLAYS))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(model_label)
                .collect(),
        }
    }

    fn one_monitor(&self, name: &str) -> bool {
        let label = model_label(name);
        !label.is_empty() && !self.identical.contains(&label)
    }

    fn forget(&mut self, id: &str) {
        let Some(name) = self.names.remove(id) else {
            return;
        };
        let label = model_label(&name);
        if self.one_monitor(&name) {
            self.names.retain(|_, other| model_label(other) != label);
        } else if self
            .names
            .values()
            .filter(|other| model_label(other) == label)
            .count()
            < 2
        {
            self.identical.remove(&label);
        }
    }
}

fn shared_labels(connected: &[(String, String)]) -> BTreeSet<String> {
    let mut seen = BTreeMap::new();
    for (_, name) in connected {
        *seen.entry(model_label(name)).or_insert(0) += 1;
    }
    seen.into_iter()
        .filter_map(|(label, count)| (count > 1).then_some(label))
        .collect()
}

fn workspace_displays(settings: Option<&Value>) -> Option<Value> {
    let mut saved = settings?.get(crate::manager::DESK_DISPLAYS)?.clone();
    let remembered = Remembered::of(settings);
    for preference in preferences(&mut saved) {
        if let Some(name) = preference
            .as_str()
            .and_then(|id| remembered.names.get(id))
            .filter(|name| remembered.one_monitor(name))
        {
            *preference = Value::String(name.clone());
        }
    }
    Some(saved)
}

fn preferences(workspaces: &mut Value) -> impl Iterator<Item = &mut Value> {
    workspaces
        .as_object_mut()
        .into_iter()
        .flat_map(Map::values_mut)
        .flat_map(displays_in)
}

fn displays_in(workspace: &mut Value) -> impl Iterator<Item = &mut Value> {
    match workspace {
        Value::Array(displays) => displays.iter_mut(),
        display => std::slice::from_mut(display).iter_mut(),
    }
}

pub fn connected_first(mut known: Vec<KnownDisplay>, displays: &mut Value) -> Vec<KnownDisplay> {
    for live in displays.as_array_mut().into_iter().flatten() {
        let Some(id) = live["id"].as_str().map(str::to_owned) else {
            continue;
        };
        let Some(display) = known.iter_mut().find(|display| display.has_id(&id)) else {
            continue;
        };
        if let Some(other) = display.other_ids.iter_mut().find(|other| **other == id) {
            *other = std::mem::replace(&mut display.id, id);
        }
        if !display.other_ids.is_empty() {
            live["otherIds"] = json!(display.other_ids);
        }
    }
    known
}

fn monitors(remembered: &Remembered) -> Vec<KnownDisplay> {
    let mut known: Vec<KnownDisplay> = Vec::new();
    for (id, name) in &remembered.names {
        let label = model_label(name);
        if remembered.one_monitor(name)
            && let Some(same) = known
                .iter_mut()
                .find(|display| model_label(&display.name) == label)
        {
            same.other_ids.push(id.clone());
        } else {
            known.push(KnownDisplay {
                id: id.clone(),
                name: name.clone(),
                ..Default::default()
            });
        }
    }
    known.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    known
}

#[derive(Default)]
pub struct Noted {
    folder: Option<PathBuf>,
    remembered: Remembered,
    last_connected: Vec<(String, String)>,
}

fn usable(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= MAX_TEXT && !text.chars().any(char::is_control))
        .then_some(text)
}

fn connected(displays: &Value) -> Vec<(String, String)> {
    displays
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|display| {
            let id = usable(display["id"].as_str()?)?;
            let name = usable(display["name"].as_str()?)?;
            Some((id.to_owned(), name.to_owned()))
        })
        .collect()
}

fn names_in(settings: Option<&Value>) -> BTreeMap<String, String> {
    settings
        .and_then(|settings| settings.get(KNOWN_DISPLAYS))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(id, name)| Some((id.clone(), name.as_str()?.to_owned())))
        .collect()
}

fn saved(store: &ConfigStore) -> Result<Remembered, ConfigError> {
    Ok(Remembered::of(store.read_namespace(SETTINGS)?.as_ref()))
}

fn missing(remembered: &Remembered, wanted: &[(String, String)], replace: bool) -> bool {
    wanted
        .iter()
        .any(|(id, name)| match remembered.names.get(id) {
            Some(old) => replace && old != name,
            None => true,
        })
        || replace && !shared_labels(wanted).is_subset(&remembered.identical)
}

fn write(
    store: &ConfigStore,
    change: impl FnOnce(&mut Remembered),
) -> Result<Remembered, ConfigError> {
    let mut result = Remembered::default();
    store.modify_namespace(SETTINGS, |current| {
        let mut settings = match current.take() {
            Some(Value::Object(fields)) => fields,
            _ => Map::new(),
        };
        let mut remembered = Remembered::of(Some(&Value::Object(settings.clone())));
        change(&mut remembered);
        if remembered.names.is_empty() {
            settings.remove(KNOWN_DISPLAYS);
        } else {
            settings.insert(KNOWN_DISPLAYS.into(), json!(remembered.names));
        }
        if remembered.identical.is_empty() {
            settings.remove(IDENTICAL_DISPLAYS);
        } else {
            settings.insert(IDENTICAL_DISPLAYS.into(), json!(remembered.identical));
        }
        result = remembered;
        *current = Some(Value::Object(settings));
    })?;
    Ok(result)
}

pub(crate) fn display_label(name: &str) -> String {
    name.trim().to_lowercase()
}

const NUMBERS_TWINS: bool = cfg!(target_os = "macos");

fn model_label(name: &str) -> String {
    let label = display_label(name);
    let model = label
        .strip_suffix(')')
        .filter(|_| NUMBERS_TWINS)
        .and_then(|label| label.rsplit_once(" ("))
        .filter(|(_, number)| {
            !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
        })
        .map(|(model, _)| model.trim_end().to_owned());
    model.filter(|model| !model.is_empty()).unwrap_or(label)
}

const RETIRED_DISPLAY_SETS: &str = "displaySets";

fn upgrade_settings(
    settings: &mut Value,
    connected: &[(String, String)],
    previous: &[(String, String)],
) -> bool {
    let retired = settings
        .as_object_mut()
        .is_some_and(|settings| settings.remove(RETIRED_DISPLAY_SETS).is_some());
    let named = tell_twins_apart(settings, connected, previous);
    upgrade_assignments(settings, connected) || named || retired
}

fn tell_twins_apart(
    settings: &mut Value,
    connected: &[(String, String)],
    previous: &[(String, String)],
) -> bool {
    let mut remembered = Remembered::of(Some(settings));
    let known_twins = remembered.identical.clone();
    remembered.identical.extend(shared_labels(connected));
    let Some(workspaces) = settings.get_mut(crate::manager::DESK_DISPLAYS) else {
        return false;
    };
    let mut changed = false;
    let present = if previous.is_empty() {
        connected
    } else {
        previous
    };
    for workspace in workspaces
        .as_object_mut()
        .into_iter()
        .flat_map(Map::values_mut)
    {
        let chosen: Vec<String> = displays_in(workspace)
            .filter_map(|display| display.as_str().map(str::to_owned))
            .collect();
        for preference in displays_in(workspace) {
            let Some(wanted) = preference.as_str() else {
                continue;
            };
            if remembered.one_monitor(wanted) || remembered.names.contains_key(wanted) {
                continue;
            }
            let label = display_label(wanted);
            let any_number = model_label(wanted) == label;
            let mut twins: Vec<&String> = remembered
                .names
                .iter()
                .filter(|(_, name)| {
                    display_label(name) == label || any_number && model_label(name) == label
                })
                .map(|(id, _)| id)
                .collect();
            if twins.len() > 1 {
                if !previous.is_empty() && known_twins.contains(&model_label(wanted))
                    || twins.iter().any(|id| chosen.contains(id))
                {
                    continue;
                }
                twins.retain(|id| present.iter().any(|(live, _)| live == *id));
            }
            if let [id] = twins[..] {
                *preference = Value::String(id.clone());
                changed = true;
            }
        }
    }
    changed
}

fn upgrade_assignments(settings: &mut Value, connected: &[(String, String)]) -> bool {
    let known = names_in(Some(settings));
    let Some(workspaces) = settings.get_mut(crate::manager::DESK_DISPLAYS) else {
        return false;
    };
    let mut changed = false;
    for preference in preferences(workspaces) {
        let Some(id) = preference.as_str() else {
            continue;
        };
        let name = connected
            .iter()
            .find_map(|(live, name)| (live == id).then_some(name))
            .or_else(|| known.get(id));
        let Some(name) = name else {
            continue;
        };
        let label = model_label(name);
        if name != id
            && known
                .values()
                .filter(|other| model_label(other) == label)
                .count()
                <= 1
            && connected
                .iter()
                .filter(|(_, live)| model_label(live) == label)
                .count()
                == 1
        {
            *preference = Value::String(name.clone());
            changed = true;
        }
    }
    changed
}

impl Noted {
    fn fresh(&self, store: &ConfigStore) -> bool {
        self.folder.as_deref() == Some(store.folder())
    }

    fn keep(&mut self, store: &ConfigStore, remembered: Remembered) {
        self.folder = Some(store.folder().to_path_buf());
        self.remembered = remembered;
    }

    fn merge(
        &mut self,
        store: &ConfigStore,
        wanted: Vec<(String, String)>,
        replace: bool,
    ) -> Result<bool, ConfigError> {
        if wanted.is_empty() || (self.fresh(store) && !missing(&self.remembered, &wanted, replace))
        {
            return Ok(false);
        }
        let remembered = saved(store)?;
        if !missing(&remembered, &wanted, replace) {
            self.keep(store, remembered);
            return Ok(false);
        }
        let remembered = write(store, |remembered| {
            if replace {
                remembered.identical.extend(shared_labels(&wanted));
            }
            for (id, name) in wanted {
                if replace || !remembered.names.contains_key(&id) {
                    remembered.names.insert(id, name);
                }
            }
        })?;
        self.keep(store, remembered);
        Ok(true)
    }

    pub fn note(&mut self, store: &ConfigStore, displays: &Value) -> Result<bool, ConfigError> {
        let live = connected(displays);
        if live.is_empty()
            || self.fresh(store)
                && self.last_connected == live
                && !missing(&self.remembered, &live, true)
        {
            return Ok(false);
        }
        let mut migrated = false;
        if let Some(mut settings) = store.read_namespace(SETTINGS)?
            && upgrade_settings(&mut settings, &live, &self.last_connected)
        {
            store.modify_namespace(SETTINGS, |current| {
                if let Some(settings) = current {
                    migrated = upgrade_settings(settings, &live, &self.last_connected);
                }
            })?;
        }
        let changed = self.merge(store, live.clone(), true)?;
        self.last_connected = live;
        Ok(changed || migrated)
    }

    pub fn adopt(
        &mut self,
        store: &ConfigStore,
        earlier: &[KnownDisplay],
    ) -> Result<bool, ConfigError> {
        let wanted = earlier
            .iter()
            .filter_map(|display| {
                Some((
                    usable(&display.id)?.to_owned(),
                    usable(&display.name)?.to_owned(),
                ))
            })
            .collect();
        self.merge(store, wanted, false)
    }

    pub fn forget(&mut self, store: &ConfigStore, id: &str) -> Result<bool, ConfigError> {
        let remembered = saved(store)?;
        if !remembered.names.contains_key(id) {
            self.keep(store, remembered);
            return Ok(false);
        }
        let remembered = write(store, |remembered| remembered.forget(id))?;
        self.keep(store, remembered);
        Ok(true)
    }

    pub fn list(store: &ConfigStore) -> Vec<KnownDisplay> {
        monitors(&saved(store).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn displays(pairs: &[(&str, &str)]) -> Value {
        json!(
            pairs
                .iter()
                .map(|(id, name)| json!({"id": id, "name": name}))
                .collect::<Vec<_>>()
        )
    }

    fn file(store: &ConfigStore) -> String {
        std::fs::read_to_string(store.folder().join("settings.toml")).unwrap_or_default()
    }

    #[test]
    fn connected_names_are_saved_by_id_only_when_new_or_changed() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        super::super::settings::save(&store, "textScale", json!(110)).unwrap();
        let mut noted = Noted::default();
        assert!(
            noted
                .note(&store, &displays(&[("1", "Built-in"), ("H1", "HISENSE")]))
                .unwrap()
        );
        let first = file(&store);
        assert!(first.contains("textScale = 110"), "{first}");
        assert!(first.contains("HISENSE"), "{first}");
        assert!(
            !noted
                .note(&store, &displays(&[("H1", "HISENSE"), ("1", "Built-in")]))
                .unwrap()
        );
        assert!(!noted.note(&store, &displays(&[("H1", "HISENSE")])).unwrap());
        assert!(
            !noted
                .note(&store, &json!([{"id": "", "name": "x"}]))
                .unwrap()
        );
        assert!(!noted.note(&store, &json!(null)).unwrap());
        assert!(
            noted
                .note(&store, &displays(&[("H1", "HISENSE 55")]))
                .unwrap()
        );
        assert_eq!(
            Noted::list(&store),
            [
                KnownDisplay {
                    id: "1".into(),
                    name: "Built-in".into(),
                    ..Default::default()
                },
                KnownDisplay {
                    id: "H1".into(),
                    name: "HISENSE 55".into(),
                    ..Default::default()
                },
            ]
        );
        assert_eq!(
            super::super::settings::resolve(&store, "textScale"),
            Some(json!(110))
        );
    }

    #[test]
    fn local_workspace_preferences_survive_a_new_id_without_guessing_at_twin_monitors() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut noted = Noted::default();
        noted.note(&store, &displays(&[("old", "Studio")])).unwrap();
        super::super::settings::save(
            &store,
            crate::manager::DESK_DISPLAYS,
            json!({"Code": "old", "Mail": "a", "Docs": ["a", "old"]}),
        )
        .unwrap();
        noted
            .note(
                &store,
                &displays(&[("new", "Studio"), ("a", "Panel"), ("b", "Panel")]),
            )
            .unwrap();
        noted.note(&store, &displays(&[("a", "Panel")])).unwrap();
        assert_eq!(
            super::super::settings::resolve(&store, crate::manager::DESK_DISPLAYS),
            Some(json!({"Code": "Studio", "Mail": "a", "Docs": ["a", "Studio"]}))
        );
    }

    #[test]
    fn a_second_monitor_of_the_same_model_leaves_the_first_one_s_workspaces_there() {
        let numbered = [["DELL", "DELL"], ["DELL (1)", "DELL (2)"]];
        for [first, second] in &numbered[..if NUMBERS_TWINS { 2 } else { 1 }] {
            let dir = tempfile::tempdir().unwrap();
            let store = ConfigStore::new(dir.path()).upgraded();
            let mut noted = Noted::default();
            let laptop = ("laptop", "Built-in");
            noted
                .note(&store, &displays(&[laptop, ("one", "DELL")]))
                .unwrap();
            super::super::settings::save(
                &store,
                crate::manager::DESK_DISPLAYS,
                json!({"Code": "DELL", "Mail": ["LG", "dell"], "Docs": "Built-in"}),
            )
            .unwrap();
            let saved =
                || super::super::settings::resolve(&store, crate::manager::DESK_DISPLAYS).unwrap();
            let both = displays(&[laptop, ("two", second), ("one", first)]);
            assert!(noted.note(&store, &both).unwrap());
            let expected = json!({"Code": "one", "Mail": ["LG", "one"], "Docs": "Built-in"});
            assert_eq!(saved(), expected);
            assert_eq!(
                DisplaySettings::read(&store).workspace_displays.displays,
                Some(expected.clone())
            );
            assert!(!noted.note(&store, &both).unwrap());
            for only in ["two", "one"] {
                noted
                    .note(&store, &displays(&[laptop, (only, "DELL")]))
                    .unwrap();
                assert_eq!(saved(), expected);
            }
            noted.note(&store, &both).unwrap();
            assert_eq!(saved(), expected);
        }
    }

    #[test]
    fn a_name_twins_share_goes_to_the_only_one_connected_at_start() {
        let numbered = [["DELL", "DELL"], ["DELL (1)", "DELL (2)"]];
        for names in &numbered[..if NUMBERS_TWINS { 2 } else { 1 }] {
            let dir = tempfile::tempdir().unwrap();
            let store = ConfigStore::new(dir.path()).upgraded();
            let laptop = ("laptop", "Built-in");
            let both = displays(&[laptop, ("one", names[0]), ("two", names[1])]);
            Noted::default().note(&store, &both).unwrap();
            super::super::settings::save(
                &store,
                crate::manager::DESK_DISPLAYS,
                json!({"Code": "DELL"}),
            )
            .unwrap();
            let saved =
                || super::super::settings::resolve(&store, crate::manager::DESK_DISPLAYS).unwrap();

            let mut noted = Noted::default();
            noted.note(&store, &both).unwrap();
            assert_eq!(saved(), json!({"Code": "DELL"}));
            for only in ["two", "one"] {
                noted
                    .note(&store, &displays(&[laptop, (only, "DELL")]))
                    .unwrap();
                assert_eq!(saved(), json!({"Code": "DELL"}), "{only} left connected");
                noted.note(&store, &both).unwrap();
                assert_eq!(saved(), json!({"Code": "DELL"}), "{only} joined");
            }
            noted.note(&store, &displays(&[laptop])).unwrap();
            noted
                .note(&store, &displays(&[laptop, ("two", "DELL")]))
                .unwrap();
            assert_eq!(saved(), json!({"Code": "DELL"}));

            Noted::default()
                .note(&store, &displays(&[laptop, ("one", "DELL")]))
                .unwrap();
            assert_eq!(saved(), json!({"Code": "one"}));
        }
    }

    #[test]
    fn a_number_in_a_model_s_name_keeps_it_apart_except_on_macos() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let both = displays(&[("small", "Studio (27)"), ("large", "Studio (32)")]);
        Noted::default().note(&store, &both).unwrap();
        assert_eq!(
            file(&store).contains(IDENTICAL_DISPLAYS),
            cfg!(target_os = "macos")
        );
        assert_eq!(Noted::list(&store).len(), 2);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_numbered_name_saved_beside_its_twin_stays_with_its_monitor() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut noted = Noted::default();
        let both = displays(&[("one", "DELL (1)"), ("two", "DELL (2)")]);
        noted.note(&store, &both).unwrap();
        super::super::settings::save(
            &store,
            crate::manager::DESK_DISPLAYS,
            json!({"Code": "DELL (2)"}),
        )
        .unwrap();
        noted.note(&store, &displays(&[("two", "DELL")])).unwrap();
        assert_eq!(
            super::super::settings::resolve(&store, crate::manager::DESK_DISPLAYS),
            Some(json!({"Code": "two"}))
        );
    }

    #[test]
    fn remembered_sets_of_displays_leave_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let sets = json!([{"id": "1", "displays": [{"id": "1", "name": "Built-in"}]}]);
        super::super::settings::save(&store, RETIRED_DISPLAY_SETS, sets).unwrap();
        super::super::settings::save(&store, "textScale", json!(110)).unwrap();
        assert!(
            Noted::default()
                .note(&store, &displays(&[("1", "Built-in")]))
                .unwrap()
        );
        assert!(!file(&store).contains(RETIRED_DISPLAY_SETS));
        assert!(file(&store).contains("textScale = 110"));
    }

    #[test]
    fn one_read_gives_the_known_displays_and_each_workspace_s_display() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        assert_eq!(DisplaySettings::read(&store), DisplaySettings::default());
        let mut noted = Noted::default();
        noted
            .note(&store, &displays(&[("H1", "HISENSE"), ("1", "Built-in")]))
            .unwrap();
        super::super::settings::save(
            &store,
            crate::manager::DESK_DISPLAYS,
            json!({"Code": "HISENSE"}),
        )
        .unwrap();

        let settings = DisplaySettings::read(&store);

        assert_eq!(settings.known, Noted::list(&store));
        assert_eq!(settings.known.len(), 2);
        assert_eq!(
            settings.workspace_displays.displays,
            super::super::settings::resolve(&store, crate::manager::DESK_DISPLAYS)
        );
        assert_eq!(
            settings.workspace_displays.displays,
            Some(json!({"Code": "HISENSE"}))
        );

        let file = dir.path().join("settings.toml");
        let by_hand = std::fs::read_to_string(&file)
            .unwrap()
            .replace("HISENSE", "Lounge");
        std::fs::write(&file, by_hand).unwrap();

        let edited = DisplaySettings::read(&store);

        assert_eq!(edited.known, Noted::list(&store));
        assert!(edited.known.iter().any(|display| display.name == "Lounge"));
        assert_eq!(
            edited.workspace_displays.displays,
            Some(json!({"Code": "Lounge"}))
        );
    }

    #[test]
    fn earlier_names_fill_gaps_without_replacing_saved_ones() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut noted = Noted::default();
        noted.note(&store, &displays(&[("H1", "HISENSE")])).unwrap();
        let earlier = [
            KnownDisplay {
                id: "H1".into(),
                name: "Old name".into(),
                ..Default::default()
            },
            KnownDisplay {
                id: "LG".into(),
                name: "LG UltraFine".into(),
                ..Default::default()
            },
            KnownDisplay {
                id: "bad".into(),
                name: "line\nbreak".into(),
                ..Default::default()
            },
        ];
        assert!(noted.adopt(&store, &earlier).unwrap());
        assert!(!noted.adopt(&store, &earlier).unwrap());
        assert_eq!(
            Noted::list(&store)
                .into_iter()
                .map(|d| (d.id, d.name))
                .collect::<Vec<_>>(),
            [
                ("H1".to_owned(), "HISENSE".to_owned()),
                ("LG".to_owned(), "LG UltraFine".to_owned())
            ]
        );
    }

    #[test]
    fn forgetting_removes_one_name_and_the_key_once_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut noted = Noted::default();
        noted
            .note(&store, &displays(&[("1", "Built-in"), ("H1", "HISENSE")]))
            .unwrap();
        assert!(noted.forget(&store, "H1").unwrap());
        assert!(!noted.forget(&store, "H1").unwrap());
        assert_eq!(Noted::list(&store).len(), 1);
        assert!(
            noted.note(&store, &displays(&[("H1", "HISENSE")])).unwrap(),
            "a forgotten display that connects again is saved again"
        );
        noted.forget(&store, "H1").unwrap();
        noted.forget(&store, "1").unwrap();
        assert!(!file(&store).contains(KNOWN_DISPLAYS), "{}", file(&store));
        assert!(Noted::list(&store).is_empty());
    }

    #[test]
    fn a_new_configuration_folder_saves_the_names_again() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let mut noted = Noted::default();
        let one = ConfigStore::new(first.path()).upgraded();
        noted.note(&one, &displays(&[("H1", "HISENSE")])).unwrap();
        let two = ConfigStore::new(second.path()).upgraded();
        assert!(noted.note(&two, &displays(&[("H1", "HISENSE")])).unwrap());
        assert_eq!(Noted::list(&two).len(), 1);
    }

    fn ids(known: &[KnownDisplay]) -> Vec<(&str, Vec<&str>)> {
        known
            .iter()
            .map(|display| {
                (
                    display.id.as_str(),
                    display.other_ids.iter().map(String::as_str).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_monitor_that_returns_with_another_id_is_listed_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut noted = Noted::default();
        noted.note(&store, &displays(&[("H1", "HISENSE")])).unwrap();
        noted.note(&store, &displays(&[("1", "Built-in")])).unwrap();
        noted.note(&store, &displays(&[("H2", "HISENSE")])).unwrap();
        super::super::settings::save(
            &store,
            crate::manager::DESK_DISPLAYS,
            json!({"Code": ["H1", "built-in"], "Mail": "H2"}),
        )
        .unwrap();

        let settings = DisplaySettings::read(&store);

        assert_eq!(ids(&settings.known), [("1", vec![]), ("H1", vec!["H2"])]);
        assert_eq!(
            settings.workspace_displays.displays,
            Some(json!({"Code": ["HISENSE", "built-in"], "Mail": "HISENSE"}))
        );
        let mut live = displays(&[("H2", "HISENSE")]);
        assert_eq!(
            ids(&connected_first(settings.known, &mut live)),
            [("1", vec![]), ("H2", vec!["H1"])]
        );
        assert_eq!(live[0]["otherIds"], json!(["H1"]));

        assert!(noted.forget(&store, "H1").unwrap());
        assert_eq!(ids(&Noted::list(&store)), [("1", vec![])]);
    }

    #[test]
    fn identical_monitors_seen_together_stay_apart_after_they_are_unplugged() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut noted = Noted::default();
        noted.note(&store, &displays(&[("L", "DELL")])).unwrap();
        noted.note(&store, &displays(&[("R", "DELL")])).unwrap();
        assert_eq!(ids(&Noted::list(&store)), [("L", vec!["R"])]);

        let pair = displays(&[("L", "DELL"), ("R", "Dell")]);
        assert!(noted.note(&store, &pair).unwrap());
        assert!(!noted.note(&store, &pair).unwrap());
        super::super::settings::save(
            &store,
            crate::manager::DESK_DISPLAYS,
            json!({"Code": "L", "Mail": "R"}),
        )
        .unwrap();
        let mut restarted = Noted::default();
        restarted.note(&store, &displays(&[("R", "Dell")])).unwrap();

        let settings = DisplaySettings::read(&store);
        assert_eq!(ids(&settings.known), [("L", vec![]), ("R", vec![])]);
        assert_eq!(
            settings.workspace_displays.displays,
            Some(json!({"Code": "L", "Mail": "R"}))
        );

        assert!(restarted.forget(&store, "L").unwrap());
        assert_eq!(ids(&Noted::list(&store)), [("R", vec![])]);
        assert!(!file(&store).contains(IDENTICAL_DISPLAYS));
    }
}
