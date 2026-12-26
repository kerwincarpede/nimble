use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::runtime::{
    action::{Action, CommandSpec, Target},
    config::{ConfigError, ConfigStore},
};

use crate::tiling::tree::Mode;

use super::layout::{self, Rect, SavedLayout, same_display_areas};

const NAMESPACE: &str = "workspace";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub items: Vec<Action>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<SavedLayout>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "waylandCommand"
    )]
    pub wayland_command: Option<CommandSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "landingDesk",
        alias = "landingWorkspace"
    )]
    #[schemars(rename = "landingWorkspace")]
    pub landing_desk: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "workspaceLayout"
    )]
    #[schemars(with = "Option<crate::tiling::tree::Mode>")]
    pub workspace_layout: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        rename = "workspaceLayouts"
    )]
    #[schemars(with = "BTreeMap<String, WorkspaceLayoutChoice>")]
    pub workspace_layouts: BTreeMap<String, String>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        rename = "rerunOnSwitch"
    )]
    pub rerun_on_switch: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        rename = "disabledItems"
    )]
    pub disabled_items: Vec<String>,
}

#[allow(dead_code)]
#[derive(schemars::JsonSchema)]
#[schemars(rename_all = "kebab-case")]
enum WorkspaceLayoutChoice {
    Tiles,
    Split,
    MainAndStack,
    Accordion,
    Scrolling,
    Zones,
    Float,
    Unchanged,
}

fn layout_mode(name: &str) -> Option<Mode> {
    match name {
        "tiles" => Some(Mode::Tiles),
        "split" => Some(Mode::Split),
        "main-and-stack" => Some(Mode::MainAndStack),
        "accordion" => Some(Mode::Accordion),
        "scrolling" => Some(Mode::Scrolling),
        "zones" => Some(Mode::Zones),
        "float" => Some(Mode::Float),
        _ => None,
    }
}

pub const GLYPHS: &[&str] = &["ring", "square", "tri", "diamond", "bars", "cross"];

#[derive(Debug, Default, Deserialize, Serialize, schemars::JsonSchema)]
pub struct WorkspaceConfig {
    #[serde(default)]
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WorkspaceSnapshot {
    pub(super) folder: String,
    pub(super) revision: String,
    pub(super) recovered_from: Option<String>,
    pub(super) config: WorkspaceConfig,
    pub(super) profile_errors: BTreeMap<String, String>,
}

impl WorkspaceConfig {
    fn validate_structure(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for profile in &self.profiles {
            let name = profile.name.trim();
            if name.is_empty() {
                return Err("Give the Bench a name.".into());
            }
            if !names.insert(name.to_lowercase()) {
                return Err(format!("A Bench named {name} already exists."));
            }
            if profile.id.trim().is_empty() || !ids.insert(&profile.id) {
                return Err("Each Bench needs a unique ID.".into());
            }
        }
        Ok(())
    }
}

impl Profile {
    pub(super) fn enabled(mut self) -> Result<Self, String> {
        if self.disabled_items.is_empty() {
            return Ok(self);
        }
        let disabled: HashSet<String> = self.disabled_items.drain(..).collect();
        self.items.retain(|item| !disabled.contains(&item.id));
        self.rerun_on_switch.retain(|id| !disabled.contains(id));
        for layout in &mut self.layouts {
            layout
                .placements
                .retain(|placement| !disabled.contains(&placement.item_id));
        }
        if self.items.is_empty() {
            return Err("Every item in this Bench is off. Turn one on first.".into());
        }
        Ok(self)
    }

    pub(super) fn workspace_mode(&self) -> Option<Mode> {
        self.workspace_layout.as_deref().and_then(layout_mode)
    }

    pub(super) fn workspace_mode_for(
        &self,
        desk: &str,
        id_of: impl Fn(&str) -> String,
    ) -> Option<Mode> {
        let saved = self.workspace_layouts.get(desk).or_else(|| {
            let mut layouts = self.workspace_layouts.iter();
            layouts.find_map(|(key, layout)| (id_of(key) == desk).then_some(layout))
        });
        match saved {
            Some(choice) => layout_mode(choice),
            None => self.workspace_mode(),
        }
    }

    fn validate_items(&self) -> Result<(), String> {
        if self.color.is_some_and(|color| !(1..=6).contains(&color)) {
            return Err("Choose one of the six colours.".into());
        }
        if self
            .glyph
            .as_deref()
            .is_some_and(|glyph| !GLYPHS.contains(&glyph))
        {
            return Err("Choose one of the glyph shapes.".into());
        }
        if self.workspace_layout.is_some() && self.workspace_mode().is_none() {
            return Err("Choose tiles, split, main-and-stack, accordion, scrolling, zones or float for workspaceLayout.".into());
        }
        if self.workspace_layouts.iter().any(|(name, choice)| {
            name.is_empty()
                || name.trim() != name
                || (choice != "unchanged" && layout_mode(choice).is_none())
        }) {
            return Err("Give each workspaceLayouts entry a Workspace name and choose tiles, split, main-and-stack, accordion, scrolling, zones, float or unchanged.".into());
        }
        if self
            .landing_desk
            .as_deref()
            .is_some_and(|desk| desk.trim().is_empty())
        {
            return Err("Choose a landing Workspace, or leave it unset.".into());
        }
        let mut rerun = HashSet::new();
        for id in &self.rerun_on_switch {
            if !rerun.insert(id) {
                return Err("List each rerun item at most once.".into());
            }
            let Some(item) = self.items.iter().find(|item| &item.id == id) else {
                return Err("Each rerun item must belong to this Bench.".into());
            };
            let has_non_app = [
                &item.targets.windows,
                &item.targets.macos,
                &item.targets.linux,
            ]
            .into_iter()
            .any(|target| {
                matches!(
                    target,
                    Target::Folder { .. }
                        | Target::Url { .. }
                        | Target::Urls { .. }
                        | Target::Command { .. }
                )
            });
            if !has_non_app {
                return Err("Only folders, websites and commands can rerun on switch.".into());
            }
        }
        let mut disabled = HashSet::new();
        for id in &self.disabled_items {
            if !disabled.insert(id) {
                return Err("List each disabled item at most once.".into());
            }
            if !self.items.iter().any(|item| &item.id == id) {
                return Err("Each disabled item must belong to this Bench.".into());
            }
        }
        let mut ids = HashSet::new();
        for item in &self.items {
            if !ids.insert(&item.id) {
                return Err(format!("Each item in {} needs a unique ID.", self.name));
            }
            item.validate().map_err(|error| error.to_string())?;
        }
        layout::validate(self)
    }
}

impl WorkspaceConfig {
    fn profile_errors(&self) -> BTreeMap<String, String> {
        self.profiles
            .iter()
            .filter_map(|profile| {
                profile
                    .validate_items()
                    .err()
                    .map(|error| (profile.id.clone(), error))
            })
            .collect()
    }
}

pub(super) fn check_namespace(value: &serde_json::Value) -> Result<(), String> {
    serde_json::from_value::<WorkspaceConfig>(value.clone())
        .map_err(|error| format!("Benches could not be read. {error}"))?
        .validate_structure()
}

pub(super) fn load(store: &ConfigStore) -> Result<WorkspaceSnapshot, String> {
    let snapshot = store.load().map_err(|error| error.to_string())?;
    if let Some(error) = snapshot.bench_error {
        return Err(error);
    }
    let config = snapshot
        .document
        .namespaces
        .get(NAMESPACE)
        .cloned()
        .map(serde_json::from_value::<WorkspaceConfig>)
        .transpose()
        .map_err(|error| format!("Benches could not be read. {error}"))?
        .unwrap_or_default();
    config.validate_structure()?;
    let profile_errors = config.profile_errors();
    Ok(WorkspaceSnapshot {
        folder: snapshot.folder,
        revision: snapshot.revision,
        recovered_from: snapshot.recovered_from,
        config,
        profile_errors,
    })
}

fn renamed(before: &[Profile], after: &[Profile]) -> Vec<(String, String)> {
    before
        .iter()
        .filter_map(|old| {
            let new = after.iter().find(|new| new.id == old.id)?;
            (new.name != old.name).then(|| (old.name.trim().to_lowercase(), new.name.clone()))
        })
        .collect()
}

fn follow_renames(namespaces: &mut BTreeMap<String, Value>, renamed: &[(String, String)]) {
    let Some(workspaces) = namespaces
        .get_mut("desks")
        .and_then(|desks| desks.get_mut("named"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for workspace in workspaces {
        for list in ["enter", "leave"] {
            let actions = workspace.get_mut(list).and_then(Value::as_array_mut);
            for bench in actions
                .into_iter()
                .flatten()
                .filter_map(|action| action.get_mut("bench"))
            {
                let now = bench.as_str().map(|name| name.trim().to_lowercase());
                if let Some((_, new)) = renamed.iter().find(|(old, _)| Some(old) == now.as_ref()) {
                    *bench = Value::String(new.clone());
                }
            }
        }
    }
}

pub(super) fn save(
    store: &ConfigStore,
    config: WorkspaceConfig,
    folder: String,
    based_on: &str,
) -> Result<WorkspaceSnapshot, String> {
    if store.folder().to_string_lossy() != folder {
        return Err("The configuration folder changed. Reload Benches before saving.".into());
    }
    config.validate_structure()?;
    let profile_errors = config.profile_errors();
    let previous = load(store).map(|snapshot| snapshot.config);
    let renamed = previous
        .as_ref()
        .map(|previous| renamed(&previous.profiles, &config.profiles))
        .unwrap_or_default();
    if !profile_errors.is_empty() {
        let previous = previous?;
        for profile in &config.profiles {
            if let Some(error) = profile_errors.get(&profile.id)
                && !previous.profiles.contains(profile)
            {
                return Err(error.clone());
            }
        }
    }
    let value = serde_json::to_value(&config).map_err(|error| error.to_string())?;
    let write = |renamed: &[(String, String)]| {
        store.update_namespace_and(
            NAMESPACE,
            based_on,
            |raw| preserve_unknown(raw, value.clone()),
            |namespaces| follow_renames(namespaces, renamed),
        )
    };
    let revision = match write(&renamed) {
        Err(ConfigError::Io(_) | ConfigError::ReadOnly(_)) if !renamed.is_empty() => write(&[]),
        written => written,
    }
    .map_err(|error| error.to_string())?;
    Ok(WorkspaceSnapshot {
        folder,
        revision,
        recovered_from: None,
        config,
        profile_errors,
    })
}

fn preserve_unknown(
    raw: Option<serde_json::Value>,
    edited: serde_json::Value,
) -> Result<serde_json::Value, ConfigError> {
    let Some(raw) = raw else { return Ok(edited) };
    let project = || {
        let typed = serde_json::from_value::<WorkspaceConfig>(raw.clone())?;
        serde_json::to_value(typed)
    };
    let previous = project().map_err(|error| ConfigError::Invalid(error.to_string()))?;
    Ok(apply_edits(&raw, &previous, edited))
}

fn apply_edits(
    raw: &serde_json::Value,
    previous: &serde_json::Value,
    edited: serde_json::Value,
) -> serde_json::Value {
    use serde_json::Value;
    if *previous == edited {
        return raw.clone();
    }
    match (raw, previous, edited) {
        (Value::Object(raw), Value::Object(previous), Value::Object(edited)) => {
            let mut result = raw.clone();
            for key in previous.keys().filter(|key| !edited.contains_key(*key)) {
                result.remove(key);
            }
            for (key, value) in edited {
                let old = previous.get(&key);
                if old != Some(&value) {
                    let value = match (raw.get(&key), old) {
                        (Some(raw), Some(old)) => apply_edits(raw, old, value),
                        _ => value,
                    };
                    result.insert(key, value);
                }
            }
            Value::Object(result)
        }
        (Value::Array(raw), Value::Array(previous), Value::Array(edited)) => Value::Array(
            edited
                .into_iter()
                .map(|entry| {
                    let old = previous.iter().position(|old| same_entry(&entry, old));
                    match old.and_then(|i| raw.get(i).zip(previous.get(i))) {
                        Some((raw, previous)) => apply_edits(raw, previous, entry),
                        None => entry,
                    }
                })
                .collect(),
        ),
        (_, _, edited) => edited,
    }
}

fn same_entry(entry: &serde_json::Value, old: &serde_json::Value) -> bool {
    if let Some(id) = entry.get("id") {
        return old.get("id") == Some(id);
    }
    fn topology(value: &serde_json::Value) -> Option<std::collections::BTreeSet<&str>> {
        value
            .get("displays")?
            .as_array()?
            .iter()
            .map(serde_json::Value::as_str)
            .collect()
    }
    let areas = |value: &serde_json::Value| {
        value.get("displayWorkAreas").map_or_else(
            || Some(BTreeMap::new()),
            |value| serde_json::from_value::<BTreeMap<String, Rect>>(value.clone()).ok(),
        )
    };
    entry
        .get("platform")
        .is_some_and(|platform| old.get("platform") == Some(platform))
        && topology(entry).is_some_and(|displays| topology(old).as_ref() == Some(&displays))
        && areas(entry)
            .zip(areas(old))
            .is_some_and(|(left, right)| same_display_areas(&left, &right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::action::{PlatformTargets, Target};
    use serde_json::json;

    #[test]
    fn editing_a_bench_keeps_existing_targets_spelling_comments_and_unknown_fields() {
        let legacy = include_str!("../../tests/fixtures/workspace-names/v1/workspaces.toml");
        let canonical = legacy
            .replace("landingDesk", "landingWorkspace")
            .replace("desk =", "workspace =");
        for (file, text, landing, slot) in [
            ("workspaces.toml", legacy, "landingDesk", "desk"),
            (
                "benches.toml",
                canonical.as_str(),
                "landingWorkspace",
                "workspace",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(file);
            std::fs::write(&path, text).unwrap();
            let store = ConfigStore::new(dir.path()).upgraded();
            let mut before = load(&store).unwrap();
            assert!(
                before.profile_errors.is_empty(),
                "{:?}",
                before.profile_errors
            );
            let profile = &mut before.config.profiles[0];
            assert_eq!(profile.landing_desk.as_deref(), Some("Code"));
            assert_eq!(
                profile.layouts[0].placements[0].desk.as_deref(),
                Some("Code")
            );
            profile.name = "Edited".into();
            profile.layouts[0].placements[0].desk = Some("Review".into());
            let saved = save(&store, before.config, before.folder, &before.revision).unwrap();
            let again = load(&store).unwrap();
            assert_eq!(again.config.profiles, saved.config.profiles);
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("{landing} = \"Code\" # Keep this landing target.")),
                "{text}"
            );
            assert!(
                text.contains(&format!("{slot} = \"Review\" # Keep this slot target.")),
                "{text}"
            );
            assert!(text.contains("futureSlot = true"), "{text}");
            assert!(text.contains("futureSetting = \"keep me\""), "{text}");
            assert!(text.contains("itemId = \"editor\""), "{text}");
            assert!(text.contains("id = \"bench-code\""), "{text}");

            let mut cleared = again.config;
            cleared.profiles[0].landing_desk = None;
            save(&store, cleared, again.folder, &again.revision).unwrap();
            assert!(!std::fs::read_to_string(&path).unwrap().contains(landing));
        }
    }

    #[test]
    fn a_workspace_action_follows_its_bench_to_a_new_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.toml"),
            "version = 2\n\n[[tiling.workspaces.named]]\nid = \"code\"\nname = \"Code\"\nenter = [{ bench = \"writing\" }, { command = \"true\" }]\nleave = [{ bench = \"Other\" }]\n\n[[benches.profiles]]\nid = \"w\"\nname = \"Writing\"\nitems = []\n",
        )
        .unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut before = load(&store).unwrap();
        before.config.profiles[0].name = "Drafting".into();
        save(&store, before.config, before.folder, &before.revision).unwrap();
        let workspaces = store.read_namespace("desks").unwrap().unwrap();
        assert_eq!(
            workspaces["named"][0]["enter"],
            json!([{"bench": "Drafting"}, {"command": "true"}])
        );
        assert_eq!(workspaces["named"][0]["leave"], json!([{"bench": "Other"}]));
    }

    #[cfg(unix)]
    #[test]
    fn a_bench_is_renamed_when_the_workspace_settings_are_read_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::write(
            locked.join("spaces.toml"),
            "[[tiling.workspaces.named]]\nid = \"code\"\nname = \"Code\"\nenter = [{ bench = \"Writing\" }]\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("settings.toml"),
            "version = 2\ninclude = [\"locked/spaces.toml\"]\n\n[[benches.profiles]]\nid = \"w\"\nname = \"Writing\"\nitems = []\n",
        )
        .unwrap();
        let allow = |mode| {
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let store = ConfigStore::new(dir.path()).with_local(local.path());
        let mut before = load(&store).unwrap();
        before.config.profiles[0].name = "Drafting".into();
        allow(0o555);
        let saved = save(&store, before.config, before.folder, &before.revision);
        allow(0o755);
        saved.unwrap();
        assert_eq!(load(&store).unwrap().config.profiles[0].name, "Drafting");
    }

    #[test]
    fn legacy_display_ids_and_ordered_name_preferences_round_trip_in_toml() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let fixture = include_str!("../../tests/fixtures/workspace-names/v1/workspaces.toml");
        let path = dir.path().join("benches.toml");
        std::fs::write(&path, fixture).unwrap();
        store.upgrade_configuration().unwrap();
        let mut before = load(&store).unwrap();
        let profile = &mut before.config.profiles[0];
        assert_eq!(profile.layouts[0].placements[0].display_id, "main");
        assert!(
            profile.layouts[0].placements[0]
                .preferred_displays
                .is_empty()
        );
        profile.name = "Renamed bench".into();
        save(&store, before.config, before.folder, &before.revision).unwrap();
        let unchanged = std::fs::read_to_string(&path).unwrap();
        assert!(unchanged.contains("displayId = \"main\""));
        assert!(!unchanged.contains("preferredDisplays"));

        let preferences = "preferredDisplays = [{ name = 'HISENSE' }, { id = 'DP-1' }, { id = 'old', name = 'Studio Display' }]";
        std::fs::write(&path, fixture.replace("displayId = \"main\"", preferences)).unwrap();
        let mut named = load(&store).unwrap();
        assert!(
            named.profile_errors.is_empty(),
            "{:?}",
            named.profile_errors
        );
        let slot = &mut named.config.profiles[0].layouts[0].placements[0];
        assert!(slot.display_id.is_empty());
        assert_eq!(
            serde_json::to_value(&slot.preferred_displays).unwrap(),
            serde_json::json!([{ "name": "HISENSE" }, { "id": "DP-1" }, { "name": "Studio Display", "id": "old" }])
        );
        slot.preferred_displays.rotate_left(1);
        let saved = save(&store, named.config, named.folder, &named.revision).unwrap();
        let reread = load(&store).unwrap();
        assert_eq!(reread.config.profiles, saved.config.profiles);
        assert_eq!(
            reread.config.profiles[0].layouts[0].placements[0].preferred_displays[0]
                .id
                .as_deref(),
            Some("DP-1")
        );
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("displayId")
        );
    }

    #[test]
    fn reordering_same_id_setups_keeps_each_geometrys_aliases_comments_and_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let path = dir.path().join("benches.toml");
        let source = include_str!("../../tests/fixtures/workspace-names/v1/workspaces.toml").replace(
            "displays = [\"main\"]",
            "displays = [\"main\"]\ndisplayWorkAreas = { main = { x = 0, y = 0, width = 1440, height = 900 } }",
        );
        let landscape = r#"
# Wider setup
[[profiles.layouts]]
platform = "macos"
displays = ["main"]

[profiles.layouts.displayWorkAreas]
main = { x = 80, y = -30, width = 2560, height = 1440 } # Keep the wider area.

[[profiles.layouts.placements]]
id = "slot-editor"
itemId = "editor"
title = "Editor"
displayId = "main"
rect = { x = 0, y = 0, width = 50, height = 100 }
workspace = "External" # Keep the wider target.
futureSlot = false
"#;
        std::fs::write(&path, source + landscape).unwrap();
        store.upgrade_configuration().unwrap();
        let mut snapshot = load(&store).unwrap();
        assert!(
            snapshot.profile_errors.is_empty(),
            "{:?}",
            snapshot.profile_errors
        );
        let layouts = &mut snapshot.config.profiles[0].layouts;
        layouts.swap(0, 1);
        layouts[0].placements[0].desk = Some("Review".into());
        save(&store, snapshot.config, snapshot.folder, &snapshot.revision).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        let wider = text.find("# Wider setup").unwrap();
        let laptop = text.find("width = 1440").unwrap();
        assert!(wider < laptop, "{text}");
        assert!(
            text[wider..laptop].contains("# Keep the wider area."),
            "{text}"
        );
        assert!(
            text[wider..laptop].contains("workspace = \"Review\" # Keep the wider target."),
            "{text}"
        );
        assert!(text[wider..laptop].contains("futureSlot = false"), "{text}");
        assert!(
            text[laptop..].contains("desk = \"Code\" # Keep this slot target."),
            "{text}"
        );
        assert!(text[laptop..].contains("futureSlot = true"), "{text}");
    }

    #[test]
    fn reordering_same_platform_layouts_keeps_each_slots_spelling_and_comments() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path());
        let path = dir.path().join("benches.toml");
        let fixture = include_str!("../../tests/fixtures/workspace-names/v1/workspaces.toml");
        let mut source = fixture.to_owned();
        source.push_str(
            r#"

# External layout
[[profiles.layouts]]
platform = "macos"
displays = ["external"]

[[profiles.layouts.placements]]
id = "slot-editor"
itemId = "editor"
title = "Editor"
displayId = "external"
rect = { x = 0, y = 0, width = 50, height = 100 }
workspace = "External" # External comment
futureSlot = false
"#,
        );
        std::fs::write(&path, source).unwrap();
        store.upgrade_configuration().unwrap();
        let mut snapshot = load(&store).unwrap();
        let layouts = &mut snapshot.config.profiles[0].layouts;
        layouts.swap(0, 1);
        layouts[0].placements[0].desk = Some("Review".into());
        save(&store, snapshot.config, snapshot.folder, &snapshot.revision).unwrap();
        let written = std::fs::read_to_string(path).unwrap();
        let external = written.find("# External layout").unwrap();
        let original = written.find("displays = [\"main\"]").unwrap();
        assert!(external < original, "{written}");
        assert!(written[external..original].contains("workspace = \"Review\" # External comment"));
        assert!(written[external..original].contains("futureSlot = false"));
        assert!(written[original..].contains("desk = \"Code\" # Keep this slot target."));
        assert!(written[original..].contains("futureSlot = true"));
    }

    #[test]
    fn new_benches_in_an_upgraded_folder_use_the_current_target_fields() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let mut bench = config();
        bench.profiles[0].landing_desk = Some("Code".into());
        let revision = store.current_revision().unwrap();
        save(&store, bench, dir.path().display().to_string(), &revision).unwrap();
        assert!(!dir.path().join("workspaces.toml").exists());
        let root = std::fs::read_to_string(dir.path().join("settings.toml")).unwrap();
        assert!(root.contains("[[benches.profiles]]"), "{root}");
        assert!(root.contains("landingWorkspace"), "{root}");
    }

    fn config() -> WorkspaceConfig {
        WorkspaceConfig {
            profiles: vec![Profile {
                id: "work".into(),
                name: "Work".into(),
                layouts: Vec::new(),
                wayland_command: None,
                color: None,
                glyph: None,
                workspace_layout: None,
                workspace_layouts: Default::default(),
                landing_desk: None,
                rerun_on_switch: Vec::new(),
                disabled_items: Vec::new(),
                items: vec![Action {
                    id: "site".into(),
                    label: "Docs".into(),
                    targets: PlatformTargets {
                        linux: Target::Url {
                            url: "https://example.com".into(),
                        },
                        ..PlatformTargets::default()
                    },
                }],
            }],
        }
    }

    #[test]
    fn profiles_round_trip_alongside_other_namespaces() {
        let home = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(home.path()).upgraded();
        let empty = load(&store).unwrap();
        assert!(empty.config.profiles.is_empty());
        let revision = store
            .save_namespace("leader", json!({ "leaders": [] }), &empty.revision)
            .unwrap();
        let leader = store
            .load()
            .unwrap()
            .document
            .namespaces
            .get("leader")
            .cloned();
        let saved = save(&store, config(), empty.folder, &revision).unwrap();
        let reloaded = load(&store).unwrap();
        assert_eq!(saved.revision, reloaded.revision);
        assert_eq!(reloaded.config.profiles[0].name, "Work");
        assert_eq!(
            reloaded.config.profiles[0].items[0].targets,
            config().profiles[0].items[0].targets
        );
        assert_eq!(
            store.load().unwrap().document.namespaces.get("leader"),
            leader.as_ref()
        );
    }

    #[test]
    fn stale_revisions_and_folder_changes_refuse_to_overwrite() {
        let home = tempfile::tempdir().unwrap();
        let relocated = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(home.path()).upgraded();
        let empty = load(&store).unwrap();
        save(&store, config(), empty.folder.clone(), &empty.revision).unwrap();
        assert!(
            save(
                &store,
                WorkspaceConfig::default(),
                empty.folder.clone(),
                &empty.revision
            )
            .is_err()
        );
        assert!(
            save(
                &ConfigStore::new(relocated.path()).upgraded(),
                config(),
                empty.folder,
                &empty.revision
            )
            .is_err()
        );
        assert_eq!(load(&store).unwrap().config.profiles[0].name, "Work");
    }

    #[test]
    fn invalid_items_can_be_repaired_without_hiding_other_profiles() {
        let home = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(home.path()).upgraded();
        let mut imported = config();
        let mut broken = imported.profiles[0].clone();
        broken.id = "broken".into();
        broken.name = "Broken".into();
        broken.items[0].targets.linux = Target::Url {
            url: "example.com".into(),
        };
        imported.profiles.push(broken);
        store
            .save_namespace(
                NAMESPACE,
                serde_json::to_value(imported).unwrap(),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let mut loaded = load(&store).unwrap();
        assert!(!loaded.profile_errors.contains_key("work"));
        assert!(loaded.profile_errors.contains_key("broken"));
        loaded.config.profiles[0].name = "Renamed".into();
        let mut saved = save(&store, loaded.config, loaded.folder, &loaded.revision).unwrap();
        assert!(saved.profile_errors.contains_key("broken"));
        saved.config.profiles[1].items[0].targets.linux = Target::Url {
            url: "https://example.com".into(),
        };
        let repaired = save(&store, saved.config, saved.folder, &saved.revision).unwrap();
        assert!(repaired.profile_errors.is_empty());
    }

    #[test]
    fn bench_problems_name_benches_and_workspaces_as_the_app_does() {
        let value = serde_json::json!({ "profiles": [
            { "id": "a", "name": "A", "items": [], "landingDesk": " " },
            { "id": "b", "name": "B", "items": [], "disabledItems": ["gone"] },
            { "id": "c", "name": "C", "items": [], "rerunOnSwitch": ["gone"] },
            { "id": "d", "name": "D", "items": [], "workspaceLayouts": { " Work": "tiles" } }
        ]});
        let config: WorkspaceConfig = serde_json::from_value(value).unwrap();
        let errors = config.profile_errors();
        assert_eq!(
            errors["a"],
            "Choose a landing Workspace, or leave it unset."
        );
        assert_eq!(errors["b"], "Each disabled item must belong to this Bench.");
        assert_eq!(errors["c"], "Each rerun item must belong to this Bench.");
        assert!(errors["d"].contains("a Workspace name"), "{}", errors["d"]);
        let mut named = config;
        named.profiles[0].name = " ".into();
        assert_eq!(
            named.validate_structure().unwrap_err(),
            "Give the Bench a name."
        );
        named.profiles[0].name = "b".into();
        assert_eq!(
            named.validate_structure().unwrap_err(),
            "A Bench named B already exists."
        );
    }

    #[test]
    fn profile_names_and_ids_are_unique_and_items_are_valid() {
        let mut next = config();
        let mut duplicate = next.profiles[0].clone();
        duplicate.id = "elsewhere".into();
        duplicate.name = " work ".into();
        next.profiles.push(duplicate);
        assert!(
            next.validate_structure()
                .unwrap_err()
                .contains("already exists")
        );
        next.profiles[1].name = "Personal".into();
        next.profiles[1].id = "work".into();
        assert!(next.validate_structure().unwrap_err().contains("unique ID"));
        next.profiles.pop();
        next.profiles[0].items[0].targets.linux = Target::Url {
            url: "example.com".into(),
        };
        assert!(next.profiles[0].validate_items().is_err());
    }

    #[test]
    fn workspace_layout_folders_arguments_and_disabled_items_round_trip_and_fail_per_profile() {
        let app = |extra: serde_json::Value| {
            let mut target = serde_json::json!({
                "type": "app", "app": { "kind": "bundleId", "id": "com.microsoft.VSCode" }
            });
            target
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            serde_json::json!([{ "id": "code", "label": "Code", "targets": {
                "macos": target, "windows": { "type": "unavailable" }, "linux": { "type": "unavailable" }
            }}])
        };
        let plain = app(serde_json::json!({}));
        let full =
            app(serde_json::json!({ "folder": "/dev/nimble", "args": ["--profile", "Work"] }));
        let value = serde_json::json!({ "profiles": [
            { "id": "a", "name": "A", "items": full, "workspaceLayout": "zones", "workspaceLayouts": { "Work": "accordion", "Mail": "unchanged", "Notes": "float", "Code": "split", "Chat": "main-and-stack" }, "disabledItems": ["code"] },
            { "id": "b", "name": "B", "items": plain },
            { "id": "c", "name": "C", "items": [], "workspaceLayout": "spiral" },
            { "id": "d", "name": "D", "items": [], "disabledItems": ["gone"] },
            { "id": "e", "name": "E", "items": app(serde_json::json!({ "folder": " " })) },
            { "id": "f", "name": "F", "items": [], "workspaceLayouts": { "Work": "spiral" } }
        ]});
        let config: WorkspaceConfig = serde_json::from_value(value.clone()).unwrap();
        let errors = config.profile_errors();
        assert_eq!(errors.keys().collect::<Vec<_>>(), ["c", "d", "e", "f"]);
        assert_eq!(
            config.profiles[0].workspace_mode(),
            Some(crate::tiling::tree::Mode::Zones)
        );
        let profile = &config.profiles[0];
        let mode = |name: &str| profile.workspace_mode_for(name, str::to_owned);
        assert_eq!(mode("Work"), Some(Mode::Accordion));
        assert_eq!(mode("Home"), Some(Mode::Zones));
        assert_eq!(mode("Mail"), None);
        assert_eq!(mode("Notes"), Some(Mode::Float));
        assert_eq!(mode("Code"), Some(Mode::Split));
        assert_eq!(mode("Chat"), Some(Mode::MainAndStack));
        assert_eq!(serde_json::to_value(&config).unwrap(), value);
    }

    #[test]
    fn a_saved_layout_applies_only_to_the_workspace_its_key_names_now() {
        let profile: Profile = serde_json::from_value(serde_json::json!({
            "id": "a", "name": "A", "items": [],
            "workspaceLayouts": { "mail": "accordion", "Deep work": "zones" }
        }))
        .unwrap();
        let id_of = |reference: &str| match reference {
            "mail" | "Post" => "mail".to_owned(),
            "deep-work" | "Deep work" => "deep-work".to_owned(),
            other => other.to_owned(),
        };
        let mode = |desk: &str| profile.workspace_mode_for(desk, id_of);
        assert_eq!(mode("mail"), Some(Mode::Accordion));
        assert_eq!(mode("mail-2"), None);
        assert_eq!(mode("deep-work"), Some(Mode::Zones));
    }

    #[test]
    fn colours_and_glyphs_are_optional_and_checked_per_profile() {
        let home = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(home.path()).upgraded();
        store
            .save_namespace(
                NAMESPACE,
                json!({
                    "profiles": [
                        { "id": "a", "name": "A", "items": [], "color": 3, "glyph": "diamond" },
                        { "id": "b", "name": "B", "items": [], "color": 7 },
                        { "id": "c", "name": "C", "items": [], "glyph": "star" },
                        { "id": "d", "name": "D", "items": [], "color": null, "glyph": null }
                    ]
                }),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let loaded = load(&store).unwrap();
        assert_eq!(loaded.config.profiles[0].color, Some(3));
        assert_eq!(loaded.config.profiles[0].glyph.as_deref(), Some("diamond"));
        assert!(!loaded.profile_errors.contains_key("a"));
        assert_eq!(loaded.profile_errors["b"], "Choose one of the six colours.");
        assert_eq!(
            loaded.profile_errors["c"],
            "Choose one of the glyph shapes."
        );
        assert!(!loaded.profile_errors.contains_key("d"));
        let saved = serde_json::to_value(&loaded.config.profiles[3]).unwrap();
        assert!(saved.get("color").is_none() && saved.get("glyph").is_none());
        let mut next = config();
        next.profiles[0].color = Some(0);
        assert!(save(&store, next, loaded.folder, &loaded.revision).is_err());
    }

    #[test]
    fn layouts_and_wayland_command_round_trip_and_default_when_omitted() {
        let home = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(home.path()).upgraded();
        store
            .save_namespace(
                NAMESPACE,
                json!({
                    "profiles": [{
                        "id": "legacy",
                        "name": "Legacy",
                        "items": []
                    }]
                }),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        let loaded = load(&store).unwrap();
        assert!(loaded.config.profiles[0].layouts.is_empty());
        assert!(loaded.config.profiles[0].wayland_command.is_none());
        assert!(loaded.config.profiles[0].landing_desk.is_none());
        assert!(loaded.config.profiles[0].rerun_on_switch.is_empty());
    }

    #[test]
    fn landing_desk_and_rerun_on_switch_are_validated_and_round_tripped() {
        let mut bad_desk = config();
        bad_desk.profiles[0].landing_desk = Some("   ".into());
        assert!(bad_desk.profiles[0].validate_items().is_err());

        let mut dup_rerun = config();
        dup_rerun.profiles[0].rerun_on_switch = vec!["site".into(), "site".into()];
        assert!(dup_rerun.profiles[0].validate_items().is_err());

        let mut unknown_rerun = config();
        unknown_rerun.profiles[0].rerun_on_switch = vec!["missing".into()];
        assert!(unknown_rerun.profiles[0].validate_items().is_err());

        let mut app_rerun = config();
        app_rerun.profiles[0].items.push(Action {
            id: "editor".into(),
            label: "Editor".into(),
            targets: PlatformTargets {
                linux: Target::App {
                    app: crate::runtime::action::AppId::DesktopId {
                        id: "org.example.Editor".into(),
                    },
                    folder: None,
                    args: Vec::new(),
                },
                ..PlatformTargets::default()
            },
        });
        app_rerun.profiles[0].rerun_on_switch = vec!["editor".into()];
        assert!(app_rerun.profiles[0].validate_items().is_err());

        let home = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(home.path()).upgraded();
        let empty = load(&store).unwrap();
        let mut valid = config();
        valid.profiles[0].landing_desk = Some("dev".into());
        valid.profiles[0].rerun_on_switch = vec!["site".into()];
        let saved = save(&store, valid, empty.folder, &empty.revision).unwrap();
        assert_eq!(
            saved.config.profiles[0].landing_desk.as_deref(),
            Some("dev")
        );
        assert_eq!(saved.config.profiles[0].rerun_on_switch, ["site"]);
        let raw = serde_json::to_value(&saved.config.profiles[0]).unwrap();
        assert_eq!(raw["landingDesk"], "dev");
        assert_eq!(raw["rerunOnSwitch"], json!(["site"]));
    }
}
