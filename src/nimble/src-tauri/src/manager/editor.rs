use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager as _};

use super::desk_config::{
    ActionTrigger, Config, MAX_ACTIONS, Named, WorkspaceAction, is_hex_color, unique_workspace_id,
    valid_label,
};
use super::preferred::PreferredDisplays;
use crate::{
    runtime::{
        RuntimeState, announce_change,
        config::{
            ConfigError, ConfigStore, held_upgrade, restored_notice, workspace_edit_notice,
            write_atomic,
        },
        known_displays::{KnownDisplay, SavedDisplays, connected_first},
    },
    tiling::{actions::DeskCommand, tree::Mode},
};

const MIGRATION: &str = "named-workspaces-v1.json";

#[derive(Default, Serialize, Deserialize)]
struct Migration {
    #[serde(default)]
    fresh: BTreeSet<String>,
    #[serde(default)]
    seeded: BTreeSet<String>,
}

fn folder_key(store: &ConfigStore) -> String {
    store.folder().display().to_string()
}

fn migration(data: &Path) -> Migration {
    std::fs::read(data.join(MIGRATION))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn remember(data: &Path, update: impl FnOnce(&mut Migration) -> bool) -> Result<(), ConfigError> {
    let mut record = migration(data);
    if !update(&mut record) {
        return Ok(());
    }
    write_atomic(
        &data.join(MIGRATION),
        &serde_json::to_vec(&record).expect("the record serialises"),
    )
}

fn brand_new(store: &ConfigStore, data: &Path) -> bool {
    store.is_new()
        && !store.folder().join("tiling.schema.json").exists()
        && !data.join("desk-recovery.json").exists()
}

fn implied(store: &ConfigStore, data: &Path, desks: Option<&Value>) -> bool {
    !store.uses_includes()
        && desks.is_none_or(|desks| desks.get("named").is_none())
        && !migration(data).fresh.contains(&folder_key(store))
        && !brand_new(store, data)
}

fn seed_rows(desks: &mut Value) -> Result<(), ConfigError> {
    let desks = object(desks)?;
    let legacy = Config::legacy();
    if !desks.contains_key("named") {
        desks.insert("named".into(), json!(legacy.named));
    }
    desks
        .entry("overlay")
        .or_insert_with(|| json!(legacy.overlay));
    Ok(())
}

pub(crate) fn with_implied(
    store: &ConfigStore,
    data: &Path,
    desks: Option<Value>,
) -> Option<Value> {
    if !implied(store, data, desks.as_ref()) {
        return desks;
    }
    let mut seeded = desks.clone().unwrap_or_else(|| json!({}));
    seed_rows(&mut seeded).map_or(desks, |()| Some(seeded))
}

pub(crate) fn seed(store: &ConfigStore, data: &Path) -> Result<(), ConfigError> {
    let key = folder_key(store);
    if brand_new(store, data) {
        return remember(data, |record| record.fresh.insert(key));
    }
    let desks = store.read_namespace("desks")?;
    if !implied(store, data, desks.as_ref()) {
        return Ok(());
    }
    store.seed_earlier_workspaces(data, |namespaces| {
        seed_rows(
            namespaces
                .entry("desks".into())
                .or_insert_with(|| json!({})),
        )
    })?;
    remember(data, |record| record.seeded.insert(key))
}

pub(crate) fn relocated(from: &ConfigStore, to: &ConfigStore, data: &Path, copied_tiling: bool) {
    if copied_tiling && migration(data).fresh.contains(&folder_key(from)) {
        let _ = remember(data, |record| record.fresh.insert(folder_key(to)));
    }
}

/// Writes an `id` on each Workspace in tiling.toml that lacks one and rewrites references by name
/// in tiling, Bench and settings files to IDs, keeping comments, so a later rename keeps them.
/// Runs once: when every Workspace has an ID, nothing changes.
pub(crate) fn stamp_workspace_ids(store: &ConfigStore, data: &Path) -> Result<(), ConfigError> {
    let Some(desks) = store.read_namespace("desks")? else {
        return Ok(());
    };
    let missing = desks
        .get("named")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter().any(|row| {
                row.get("id")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
            })
        });
    if !missing {
        return Ok(());
    }
    store.edit_workspaces(
        &store.current_revision()?,
        &["desks", "workspace", "settings", "leader"],
        data,
        |namespaces| {
            migrate_to_ids(namespaces);
            Ok(())
        },
        || Ok(None),
    )?;
    Ok(())
}

/// Gives each Workspace an ID and points references by name in shortcuts, Benches and
/// display overrides at that ID instead.
fn migrate_to_ids(namespaces: &mut BTreeMap<String, Value>) {
    let Some(rows) = namespaces
        .get_mut("desks")
        .and_then(|desks| desks.get_mut("named"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    stamp_ids(rows);
    let pairs: Vec<(String, String)> = rows
        .iter()
        .filter_map(|row| {
            Some((
                row["name"].as_str()?.to_owned(),
                row["id"].as_str()?.to_owned(),
            ))
        })
        .filter(|(name, id)| name != id)
        .collect();
    // Move every name to a placeholder first, then every placeholder to its ID, so a value
    // rewritten for one Workspace is never rewritten again for another.
    let placeholder = |index: usize| format!("\u{1}nimble-workspace-{index}");
    let mut moved = Vec::new();
    for (index, (name, id)) in pairs.iter().enumerate() {
        match retarget(namespaces, name, Some(&placeholder(index)), false) {
            Ok(()) => moved.push((index, name, id)),
            Err(error) => {
                eprintln!("Nimble kept references to the Workspace \"{name}\" by name: {error}");
            }
        }
    }
    for (index, name, id) in moved {
        if let Err(error) = retarget(namespaces, &placeholder(index), Some(id), false) {
            eprintln!("Nimble kept references to the Workspace \"{name}\" by name: {error}");
            let _ = retarget(namespaces, &placeholder(index), Some(name), false);
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Edit {
    Create {
        name: String,
        #[serde(default)]
        label: Option<String>,
        color: Option<String>,
        displays: PreferredDisplays,
        position: usize,
    },
    Rename {
        name: String,
        target: String,
    },
    Remove {
        name: String,
        target: Option<String>,
    },
    Reorder {
        name: String,
        position: usize,
    },
    Color {
        name: String,
        color: Option<String>,
    },
    Label {
        name: String,
        label: Option<String>,
    },
    OnlyWhenConnected {
        name: String,
        on: bool,
    },
    Zones {
        update: super::zone_edit::ZoneCommit,
    },
    Layout {
        name: String,
        layout: Option<Mode>,
    },
    Displays {
        name: String,
        displays: PreferredDisplays,
    },
    AddAction {
        name: String,
        trigger: ActionTrigger,
        action: WorkspaceAction,
    },
    ReorderAction {
        name: String,
        trigger: ActionTrigger,
        from: usize,
        to: usize,
    },
    RemoveAction {
        name: String,
        trigger: ActionTrigger,
        index: usize,
    },
    Overlay {
        app: String,
    },
}

impl Edit {
    fn files(&self) -> &[&str] {
        match self {
            Self::Rename { .. } => &["desks", "workspace", "settings"],
            Self::Remove { .. } => &["desks", "workspace", "settings", "leader"],
            Self::Displays { .. } | Self::OnlyWhenConnected { .. } | Self::Create { .. } => {
                &["desks", "settings"]
            }
            _ => &["desks"],
        }
    }

    fn name(&self) -> Option<&str> {
        match self {
            Self::Create { .. } | Self::Overlay { .. } | Self::Zones { .. } => None,
            Self::Rename { name, .. }
            | Self::Remove { name, .. }
            | Self::Reorder { name, .. }
            | Self::Color { name, .. }
            | Self::Label { name, .. }
            | Self::OnlyWhenConnected { name, .. }
            | Self::Layout { name, .. }
            | Self::Displays { name, .. }
            | Self::AddAction { name, .. }
            | Self::ReorderAction { name, .. }
            | Self::RemoveAction { name, .. } => Some(name),
        }
    }

    fn rename(&self) -> Option<(&str, &str)> {
        match self {
            Self::Rename { name, target } => Some((name, target.trim())),
            _ => None,
        }
    }
}

fn object(value: &mut Value) -> Result<&mut serde_json::Map<String, Value>, ConfigError> {
    value
        .as_object_mut()
        .ok_or_else(|| ConfigError::Invalid("Expected a TOML table.".into()))
}

fn checked_name(
    name: &str,
    rows: &[Value],
    ids: &[String],
    except: Option<usize>,
) -> Result<String, ConfigError> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err(ConfigError::Invalid(
            "Enter a Workspace name without control characters.".into(),
        ));
    }
    if rows.iter().enumerate().any(|(index, row)| {
        Some(index) != except
            && row["name"]
                .as_str()
                .is_some_and(|old| old.trim().to_lowercase() == name.to_lowercase())
    }) {
        return Err(ConfigError::Invalid(
            "That Workspace name is already used. Names ignore case.".into(),
        ));
    }
    if ids
        .iter()
        .enumerate()
        .any(|(index, id)| Some(index) != except && id == name)
    {
        return Err(ConfigError::Invalid(
            "Another Workspace uses that as its ID. Choose a different name.".into(),
        ));
    }
    Ok(name.into())
}

/// Writes an `id` on every Workspace row without one, so a later rename keeps it.
fn stamp_ids(rows: &mut [Value]) {
    let mut taken: Vec<String> = rows
        .iter()
        .filter_map(|row| row.get("id").and_then(Value::as_str))
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    let names: Vec<String> = rows
        .iter()
        .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    for (index, row) in rows.iter_mut().enumerate() {
        if row
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty())
        {
            continue;
        }
        // An ID never matches another Workspace's name, so a reference can't mean both.
        let others = names
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, name)| name.as_str());
        let id = unique_workspace_id(
            &names[index],
            taken.iter().map(String::as_str).chain(others),
        );
        taken.push(id.clone());
        row["id"] = json!(id);
    }
}

fn checked_color(color: &Option<String>) -> Result<Value, ConfigError> {
    match color {
        Some(color) if is_hex_color(color) => Ok(json!(color.to_ascii_lowercase())),
        Some(_) => Err(ConfigError::Invalid("Choose a colour as #rrggbb.".into())),
        None => Ok(Value::Null),
    }
}

fn checked_label(label: &str) -> Result<Value, ConfigError> {
    valid_label(label)
        .map(Value::String)
        .ok_or_else(|| ConfigError::Invalid("Enter one letter or digit as the label.".into()))
}

fn edit_file(namespaces: &mut BTreeMap<String, Value>, edit: &Edit) -> Result<Config, ConfigError> {
    if let Edit::Zones { update } = edit {
        update.apply(namespaces)?;
        return Config::parse(namespaces.get("desks")).map_err(ConfigError::Invalid);
    }
    let desks = namespaces
        .entry("desks".into())
        .or_insert_with(|| json!({}));
    // Workspaces without a stored `id` read as the slug of their name.
    let before = Config::parse(Some(desks)).map_err(ConfigError::Invalid)?;
    let ids: Vec<String> = before.named.iter().map(|desk| desk.id.clone()).collect();
    let rows = object(desks)?
        .entry("named")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .expect("the configuration was validated");
    let index = edit
        .name()
        .map(|name| {
            rows.iter()
                .position(|row| row["name"] == name)
                .ok_or_else(|| ConfigError::Invalid("This Workspace no longer exists.".into()))
        })
        .transpose()?;
    let id_of = |name: &str| {
        before
            .named
            .iter()
            .find(|desk| desk.name == name)
            .map(|desk| desk.id.clone())
    };
    let removed_ids = match edit {
        Edit::Remove { name, target } => {
            id_of(name).map(|id| (id, target.as_deref().and_then(id_of)))
        }
        _ => None,
    };
    if let Edit::Create {
        name,
        label,
        color,
        position,
        ..
    } = edit
    {
        let name = checked_name(name, rows, &ids, None)?;
        let id = unique_workspace_id(
            &name,
            before
                .named
                .iter()
                .flat_map(|desk| [desk.id.as_str(), desk.name.as_str()]),
        );
        let mut row = json!({"id": id, "name": name});
        if let Some(label) = label {
            row["label"] = checked_label(label)?;
        }
        if color.is_some() {
            row["color"] = checked_color(color)?;
        }
        rows.insert((*position).min(rows.len()), row);
    }
    // A Workspace's display is saved on this computer only; drop any left in tiling.toml.
    for row in rows.iter_mut() {
        if let Some(row) = row.as_object_mut() {
            row.remove("display");
        }
    }
    if let Some(index) = index {
        match edit {
            Edit::Rename { target, .. } => {
                let name = checked_name(target, rows, &ids, Some(index))?;
                // Save the ID the Workspace had before the rename, so references to it still work.
                if rows[index]
                    .get("id")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    rows[index]["id"] = json!(ids[index]);
                }
                rows[index]["name"] = json!(name);
            }
            Edit::Remove { target, .. } => {
                if (rows.len() == 1 && target.is_some())
                    || (rows.len() > 1
                        && !target.as_deref().is_some_and(|target| {
                            rows.iter()
                                .enumerate()
                                .any(|(i, row)| i != index && row["name"] == target)
                        }))
                {
                    return Err(ConfigError::Invalid(
                        "Choose another Workspace for its windows and Bench targets.".into(),
                    ));
                }
                rows.remove(index);
            }
            Edit::Reorder { position, .. } => {
                let row = rows.remove(index);
                rows.insert((*position).min(rows.len()), row);
            }
            Edit::Color { color, .. } => {
                if color.is_some() {
                    rows[index]["color"] = checked_color(color)?;
                } else {
                    object(&mut rows[index])?.remove("color");
                }
            }
            Edit::Label { label, .. } => {
                if let Some(label) = label {
                    rows[index]["label"] = checked_label(label)?;
                } else {
                    object(&mut rows[index])?.remove("label");
                }
            }
            Edit::Layout { layout, .. } => {
                if let Some(layout) = layout {
                    rows[index]["layout"] = json!(layout);
                } else {
                    object(&mut rows[index])?.remove("layout");
                }
            }
            Edit::AddAction {
                trigger, action, ..
            } => {
                let action = action.normalised();
                action.validate().map_err(ConfigError::Invalid)?;
                let field = trigger.field();
                let list = object(&mut rows[index])?
                    .entry(field)
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .ok_or_else(|| ConfigError::Invalid("Expected a list of actions.".into()))?;
                if list.len() >= MAX_ACTIONS {
                    return Err(ConfigError::Invalid(format!(
                        "A Workspace can have at most {MAX_ACTIONS} {field} actions."
                    )));
                }
                list.push(json!(action));
            }
            Edit::ReorderAction {
                trigger, from, to, ..
            } => {
                let field = trigger.field();
                let list = object(&mut rows[index])?
                    .get_mut(field)
                    .and_then(Value::as_array_mut)
                    .ok_or_else(|| ConfigError::Invalid("That action no longer exists.".into()))?;
                if *from >= list.len() || *to >= list.len() {
                    return Err(ConfigError::Invalid("That action no longer exists.".into()));
                }
                let item = list.remove(*from);
                list.insert(*to, item);
            }
            Edit::RemoveAction {
                trigger,
                index: pos,
                ..
            } => {
                let field = trigger.field();
                let row = object(&mut rows[index])?;
                let list = row
                    .get_mut(field)
                    .and_then(Value::as_array_mut)
                    .ok_or_else(|| ConfigError::Invalid("That action no longer exists.".into()))?;
                if *pos >= list.len() {
                    return Err(ConfigError::Invalid("That action no longer exists.".into()));
                }
                list.remove(*pos);
                if list.is_empty() {
                    row.remove(field);
                }
            }
            Edit::Displays { .. }
            | Edit::OnlyWhenConnected { .. }
            | Edit::Create { .. }
            | Edit::Overlay { .. }
            | Edit::Zones { .. } => {}
        }
    }
    if let Edit::Overlay { app } = edit {
        let app = app.trim();
        if app.chars().count() > 512 || app.chars().any(char::is_control) {
            return Err(ConfigError::Invalid(
                "Enter the overlay app's name or bundle ID without control characters.".into(),
            ));
        }
        let desks = object(desks)?;
        if app.is_empty() {
            desks.remove("overlay");
        } else {
            desks.insert("overlay".into(), json!(app));
        }
    }
    let config = Config::parse(Some(desks)).map_err(ConfigError::Invalid)?;
    match edit {
        Edit::Rename { name, target } => retarget(namespaces, name, Some(target.trim()), false)?,
        Edit::Remove { name, target } => {
            retarget(namespaces, name, target.as_deref(), true)?;
            if let Some((id, target_id)) = &removed_ids {
                if id != name {
                    retarget(namespaces, id, target_id.as_deref(), true)?;
                }
                if let Some(leader) = namespaces.get_mut("leader") {
                    retarget_opens_on(leader, id, target_id.as_deref());
                }
                if let Some(tiling) = namespaces.get_mut("tiling") {
                    retarget_rules(tiling, id, target_id.as_deref());
                }
            }
        }
        Edit::Displays { name, displays } => {
            let id = config
                .find(name)
                .map_or(name.as_str(), |desk| desk.id.as_str());
            set_displays(namespaces, name, id, displays)?;
        }
        Edit::OnlyWhenConnected { name, on } => {
            let id = config
                .find(name)
                .map_or(name.as_str(), |desk| desk.id.as_str());
            set_only_when_connected(namespaces, name, id, *on)?;
        }
        Edit::Create { name, displays, .. } => {
            let name = name.trim();
            let id = config.find(name).map_or(name, |desk| desk.id.as_str());
            set_displays(namespaces, name, id, displays)?;
        }
        _ => {}
    }
    Ok(config)
}

fn set_displays(
    namespaces: &mut BTreeMap<String, Value>,
    name: &str,
    id: &str,
    preferred: &PreferredDisplays,
) -> Result<(), ConfigError> {
    if let Some(displays) = namespaces
        .get_mut("settings")
        .and_then(|settings| settings.get_mut(super::DESK_DISPLAYS))
        .and_then(Value::as_object_mut)
    {
        displays.remove(name);
        if preferred.is_empty() {
            displays.remove(id);
        }
    }
    if preferred.is_empty() {
        return Ok(());
    }
    let settings = namespaces
        .entry("settings".into())
        .or_insert_with(|| json!({}));
    let displays = object(settings)?
        .entry(super::DESK_DISPLAYS)
        .or_insert_with(|| json!({}));
    object(displays)?.insert(id.into(), json!(preferred));
    Ok(())
}

fn set_only_when_connected(
    namespaces: &mut BTreeMap<String, Value>,
    name: &str,
    id: &str,
    on: bool,
) -> Result<(), ConfigError> {
    let settings = object(
        namespaces
            .entry("settings".into())
            .or_insert_with(|| json!({})),
    )?;
    let saved = settings
        .entry(super::ONLY_WHEN_CONNECTED)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| ConfigError::Invalid("Expected a list of Workspaces.".into()))?;
    saved.retain(|workspace| *workspace != id && *workspace != name);
    if on {
        saved.push(json!(id));
    }
    if saved.is_empty() {
        settings.remove(super::ONLY_WHEN_CONNECTED);
    }
    Ok(())
}

fn each(value: Option<&mut Value>) -> impl Iterator<Item = &mut Value> {
    value.and_then(Value::as_array_mut).into_iter().flatten()
}

fn change_field(row: &mut Value, field: &str, old: &str, target: Option<&str>) {
    if let Some(row) = row.as_object_mut()
        && row.get(field).and_then(Value::as_str) == Some(old)
    {
        if let Some(target) = target {
            row.insert(field.into(), json!(target));
        } else {
            row.remove(field);
        }
    }
}

fn retarget_bindings(keys: Option<&mut Value>, old: &str, target: Option<&str>, removing: bool) {
    let Some(keys) = keys.and_then(Value::as_object_mut) else {
        return;
    };
    keys.retain(|_, value| {
        let Some(binding) = value.as_str() else {
            return true;
        };
        if !points_to(binding, old) {
            return true;
        }
        if removing {
            return false;
        }
        let verb = binding
            .split_whitespace()
            .next()
            .expect("a recognised binding has a verb");
        let flag = match DeskCommand::parse(binding) {
            Some(parsed) if parsed.toggle => "--toggle ",
            Some(parsed) if parsed.command.moves_display() => "here ",
            _ => "",
        };
        *value = json!(format!(
            "{verb} {flag}{}",
            target.expect("a rename has a new name")
        ));
        true
    });
}

fn retarget(
    namespaces: &mut BTreeMap<String, Value>,
    old: &str,
    target: Option<&str>,
    removing: bool,
) -> Result<(), ConfigError> {
    if let Some(tiling) = namespaces.get_mut("tiling") {
        for kind in ["direct", "service"] {
            let keys = tiling
                .get_mut("shortcuts")
                .and_then(|all| all.get_mut(kind));
            retarget_bindings(keys, old, target, removing);
        }
        retarget_bindings(tiling.get_mut("gestures"), old, target, removing);
    }
    if let Some(benches) = namespaces.get_mut("workspace") {
        for profile in each(benches.get_mut("profiles")) {
            change_field(profile, "landingDesk", old, target);
            if let Some(layouts) = profile
                .get_mut("workspaceLayouts")
                .and_then(Value::as_object_mut)
                && let Some(layout) = layouts.remove(old)
                && !removing
                && let Some(new) = target
            {
                layouts.insert(new.into(), layout);
            }
            for layout in each(profile.get_mut("layouts")) {
                for slot in each(layout.get_mut("placements")) {
                    change_field(slot, "desk", old, target);
                }
            }
        }
    }
    if let Some(displays) = namespaces
        .get_mut("settings")
        .and_then(|settings| settings.get_mut(super::DESK_DISPLAYS))
        .and_then(Value::as_object_mut)
    {
        if !removing
            && let Some(target) = target
            && target != old
            && displays.contains_key(old)
            && displays.contains_key(target)
        {
            return Err(ConfigError::Invalid(format!(
                "There is already a display saved for {target}."
            )));
        }
        if let Some(display) = displays.remove(old)
            && !removing
            && let Some(target) = target
        {
            displays.insert(target.into(), display);
        }
    }
    if let Some(settings) = namespaces
        .get_mut("settings")
        .and_then(Value::as_object_mut)
        && let Some(saved) = settings
            .get_mut(super::ONLY_WHEN_CONNECTED)
            .and_then(Value::as_array_mut)
    {
        match target.filter(|_| !removing) {
            Some(target) => {
                for workspace in saved.iter_mut().filter(|workspace| **workspace == old) {
                    *workspace = json!(target);
                }
            }
            None => saved.retain(|workspace| *workspace != old),
        }
        if saved.is_empty() {
            settings.remove(super::ONLY_WHEN_CONNECTED);
        }
    }
    Ok(())
}

/// Moves Open app Leader Cuts that open on a removed Workspace to its target, or back to the focused Workspace.
fn retarget_opens_on(value: &mut Value, old: &str, target: Option<&str>) {
    match value {
        Value::Object(fields) => {
            if fields.get("type").and_then(Value::as_str) == Some("action")
                && fields.get("opensOn").and_then(Value::as_str) == Some(old)
            {
                match target {
                    Some(target) => {
                        fields.insert("opensOn".into(), json!(target));
                    }
                    None => {
                        fields.remove("opensOn");
                    }
                }
            }
            for child in fields.values_mut() {
                retarget_opens_on(child, old, target);
            }
        }
        Value::Array(items) => {
            for item in items {
                retarget_opens_on(item, old, target);
            }
        }
        _ => {}
    }
}

fn retarget_rules(tiling: &mut Value, old: &str, target: Option<&str>) {
    for rule in each(tiling.get_mut("rules")) {
        let Some(rule) = rule.as_object_mut() else {
            continue;
        };
        if rule.get("workspace").and_then(Value::as_str) != Some(old) {
            continue;
        }
        match target {
            Some(target) => {
                rule.insert("workspace".into(), json!(target));
            }
            None => {
                rule.remove("workspace");
                rule.remove("windows");
            }
        }
    }
}

fn points_to(binding: &str, name: &str) -> bool {
    DeskCommand::parse(binding).is_some_and(|parsed| workspace_in(&parsed) == Some(name))
}

/// The Workspace a binding names: `workspace-move-to-display here <name>`
/// names one after `here`.
fn workspace_in(parsed: &DeskCommand) -> Option<&str> {
    let desk = parsed.desk.as_deref()?;
    if parsed.command.moves_display() {
        return desk.strip_prefix("here ");
    }
    Some(desk)
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Request {
    Load,
    Status,
    Edit {
        folder: String,
        based_on: String,
        edit: Edit,
    },
    Manage {
        action: Management,
    },
    RunHook {
        hook: String,
        #[serde(default)]
        saved: bool,
    },
    RecordKeys {
        recording: bool,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Management {
    Enable,
    Disable,
    Pause,
    Resume,
    Recover,
    RetryRelease,
    Restore,
    Switch(String),
    ForgetDisplay(String),
    RememberDisplays(Vec<KnownDisplay>),
}

#[tauri::command]
pub(crate) async fn live_workspace_request(
    app: AppHandle,
    request: Request,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || handle(&app, request))
        .await
        .map_err(|error| error.to_string())?
}

pub(super) fn switch_workspace_on(manager: &super::Manager, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Choose a Workspace to switch to.".into());
    }
    manager.refresh();
    manager
        .desk_command(crate::tiling::actions::DeskVerb::Switch, Some(name), false)
        .map_err(|error| {
            if error == super::Ownership::WorkspaceRecipe.code() {
                super::BENCH_RUNNING.into()
            } else {
                error
            }
        })?;
    super::count_desk(crate::tiling::actions::DeskVerb::Switch);
    Ok(())
}

pub(crate) fn switch_workspace(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Choose a Workspace to switch to.".into());
    }
    let manager = super::MANAGER
        .get()
        .ok_or("Window management is starting.")?;
    manager.pointer_caused();
    let switched = switch_workspace_on(manager, name);
    manager.follow_pointer_after_command();
    switched
}

const START_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

fn wait_for_start<T>(started: &std::sync::OnceLock<T>, limit: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + limit;
    while started.get().is_none() {
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    true
}

fn handle(app: &AppHandle, request: Request) -> Result<Value, String> {
    let runtime = app.state::<RuntimeState>();
    match request {
        Request::Load => {
            wait_for_start(&super::MANAGER, START_WAIT);
            crate::runtime::retry_upgrade(app);
            snapshot(app, &runtime)
        }
        Request::Status => Ok(status(app)),
        Request::Manage {
            action: Management::ForgetDisplay(id),
        } => {
            let id = id.trim();
            if id.is_empty() || id.len() > 512 {
                return Err("Choose a display to forget.".into());
            }
            runtime.forget_display(id)?;
            snapshot(app, &runtime)
        }
        Request::Manage {
            action: Management::RememberDisplays(earlier),
        } => {
            if earlier.len() > 256 {
                return Err("There are too many displays to remember.".into());
            }
            runtime.adopt_displays(&earlier)?;
            snapshot(app, &runtime)
        }
        Request::Manage {
            action: Management::Switch(name),
        } => {
            switch_workspace(&name)?;
            snapshot(app, &runtime)
        }
        Request::Manage { action } => {
            let manager = super::MANAGER
                .get()
                .ok_or("Window management is starting.")?;
            manager.refresh();
            match action {
                Management::Enable => manager.management(true)?,
                Management::Disable => manager.management(false)?,
                Management::Pause => manager.pause(true),
                Management::Resume => manager.pause(false),
                Management::Recover => manager.recover(true)?,
                Management::RetryRelease => manager.retry_exclusion_release()?,
                Management::Restore => manager.recover(false)?,
                Management::Switch(_)
                | Management::ForgetDisplay(_)
                | Management::RememberDisplays(_) => {}
            }
            snapshot(app, &runtime)
        }
        Request::RecordKeys { recording } => {
            if let Some(manager) = super::MANAGER.get() {
                manager.record_keys(recording, crate::main_window::on_screen(app));
            }
            Ok(Value::Null)
        }
        Request::RunHook { hook, saved } => {
            if !crate::tiling::system_support().automation {
                return Err("Events run while Nimble manages windows.".into());
            }
            let tiling = runtime
                .store()
                .read_namespace("tiling")
                .map_err(|error| error.to_string())?;
            let hooks = crate::tiling::TilingConfig::from_namespace(tiling.as_ref())?.hooks;
            let script = if hook == super::hooks::WORKSPACE_HOOK {
                hooks.desk_changed
            } else {
                hooks.focus_changed
            };
            let result = super::hooks::run_now(&hook, script.as_deref(), saved)?;
            serde_json::to_value(result).map_err(|error| error.to_string())
        }
        Request::Edit {
            folder,
            based_on,
            edit,
        } => {
            let revision = save(&runtime, &folder, &based_on, &edit)?;
            announce_change(app, &revision);
            snapshot(app, &runtime)
        }
    }
}

fn save(
    runtime: &RuntimeState,
    folder: &str,
    based_on: &str,
    edit: &Edit,
) -> Result<String, String> {
    let manager = super::MANAGER.get().map(|manager| &**manager);
    #[cfg(target_os = "macos")]
    if manager.is_none() {
        return Err("Window management is starting. Try again in a moment.".into());
    }
    commit(manager, runtime, folder, based_on, edit)
}

pub(super) fn commit(
    manager: Option<&super::Manager>,
    runtime: &RuntimeState,
    folder: &str,
    based_on: &str,
    edit: &Edit,
) -> Result<String, String> {
    let _observe = manager.map(|manager| manager.observe.lock().unwrap());
    let mut state = manager.map(|manager| manager.state.lock().unwrap());
    let data = runtime.workspace_data();
    let store = runtime.lock();
    if store.folder().as_os_str() != std::ffi::OsStr::new(folder) {
        return Err("The configuration folder changed. Reload before saving.".into());
    }
    if state.as_ref().is_some_and(|state| state.recipes > 0) {
        return Err("Wait for the running Bench to finish before editing Workspaces.".into());
    }
    let mut config = Config::default();
    let result = store.edit_workspaces(
        based_on,
        edit.files(),
        data,
        |namespaces| {
            let updated = edit_file(namespaces, edit)?;
            config = updated;
            Ok(())
        },
        || {
            if let (Some(manager), Some(state)) = (manager, state.as_mut()) {
                if let Edit::Remove { .. } = edit {
                    let screens = crate::tiling::screens(&state.observation.displays);
                    state.rehide = super::Rehide::Waiting;
                    super::Manager::recover_isolation(
                        state,
                        &mut manager.tiler.lock().unwrap(),
                        &screens,
                    )
                    .map_err(ConfigError::Invalid)?;
                }
                if let Some((old, new)) = edit.rename() {
                    return state
                        .isolation
                        .rename_bytes(old, new)
                        .map_err(ConfigError::Invalid);
                }
            }
            Ok(None)
        },
    );
    let revision = result
        .inspect_err(|_| {
            if let (Some(manager), Some(state)) = (manager, state.as_mut())
                && store.has_workspace_edit()
            {
                state.workspace_edit_pending = true;
                manager.sync_gesture_cache(state);
                state.revision += 1;
                manager.changed.notify_all();
                manager.wake();
            }
        })
        .map_err(|error| error.to_string())?;
    if let (Some(manager), Some(state)) = (manager, state.as_mut()) {
        let screens = crate::tiling::screens(&state.observation.displays);
        state.desks.remember_selection(&screens);
        let mut tiler = manager.tiler.lock().unwrap();
        for (id, name) in tiler.take_reassigned() {
            state.desks.assign(id, &name);
        }
        if let Some((old, new)) = edit.rename() {
            state.isolation.rename(old, new);
            state.desks.retarget(old, Some(new), false);
            state.actions.rename(old, new);
            manager.action_results.rename(old, new);
            if let Some(desk) = state
                .desks
                .config
                .named
                .iter_mut()
                .find(|desk| desk.name == old)
            {
                desk.name = new.into();
            }
            tiler.rename_desk(old, new);
        }
        if let Edit::Remove { name, target } = edit {
            state.desks.retarget(name, target.as_deref(), true);
            manager.action_results.remove_workspace(name);
        }
        if let Edit::ReorderAction {
            name,
            trigger,
            from,
            to,
        } = edit
            && let Some(desk) = config.named.iter().find(|desk| desk.name == *name)
        {
            let len = match trigger {
                ActionTrigger::Enter => desk.enter.len(),
                ActionTrigger::Leave => desk.leave.len(),
            };
            manager
                .action_results
                .reorder_action(name, *trigger, *from, *to, len);
        }
        if let Edit::RemoveAction {
            name,
            trigger,
            index,
        } = edit
        {
            manager.action_results.remove_action(name, *trigger, *index);
        }
        let settings = store.read_namespace("settings").ok().flatten();
        let saved = SavedDisplays::of(settings.as_ref());
        state.reselect_current |= state
            .desks
            .replace_config(config.with_saved(&saved), &screens);
        if matches!(edit, Edit::Remove { .. }) {
            let current = state.desks.focus().0.to_owned();
            if state.tiling() {
                state.actions.rebase(Some(&current));
            } else {
                state.actions.deactivate();
            }
        }
        state.desk_error = None;
        state.workspace_edit_pending = false;
        manager.sync_gesture_cache(state);
        state.revision += 1;
        manager.changed.notify_all();
        manager.wake();
    }
    Ok(revision)
}

const EDITED: [&str; 3] = ["desks", "workspace", "settings"];

fn snapshot(app: &AppHandle, runtime: &RuntimeState) -> Result<Value, String> {
    let store = runtime.store();
    let data = runtime.workspace_data();
    let seed_error = seed(&store, data).err().map(|error| error.to_string());
    let snapshot = store.load().map_err(|error| error.to_string())?;
    let values = &snapshot.document.namespaces;
    let pending = implied(&store, data, values.get("desks"));
    let desks = with_implied(&store, data, values.get("desks").cloned());
    let config = Config::parse(desks.as_ref())?;
    let saved = SavedDisplays::of(values.get("settings"));
    let benches: Vec<String> = values
        .get("workspace")
        .and_then(|value| value["profiles"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|bench| bench["name"].as_str().map(str::to_owned))
        .collect();
    let seeded = migration(data).seeded.contains(&folder_key(&store));
    let (upgraded, upgrade_error) = seed_notice(&store, seed_error, pending, seeded);
    Ok(json!({
        "folder": snapshot.folder,
        "revision": snapshot.revision,
        "problem": store.problem_with(&EDITED).map_err(|error| error.to_string())?,
        "notice": workspace_edit_notice().or_else(|| restored_notice(store.folder())),
        "upgraded": upgraded,
        "benches": benches,
        "upgradeError": upgrade_error,
        "workspaces": config.named.iter().map(|desk| describe(desk, &config.named, values, &saved)).collect::<Vec<_>>(),
        "overlay": config.overlay,
        "tiling": values.get("tiling"),
        "leaderKeys": leader_keys(values.get("leader")),
        "status": status(app),
    }))
}

/// Whether the page may say the earlier built-in Workspaces were saved, and why
/// saving them failed. While an upgrade is held, the editor's `problem` is the
/// one notice: nothing was saved, so neither claim applies.
fn seed_notice(
    store: &ConfigStore,
    seed_error: Option<String>,
    pending: bool,
    seeded: bool,
) -> (bool, Option<String>) {
    if held_upgrade(store.folder()).is_some() {
        return (false, None);
    }
    (pending || seeded, seed_error.filter(|_| pending))
}

fn leader_keys(leader: Option<&Value>) -> Vec<Value> {
    leader
        .and_then(|value| value["leaders"].as_array())
        .into_iter()
        .flatten()
        .filter(|leader| leader["trigger"]["mode"] == "shortcut")
        .filter_map(|leader| {
            let key = leader["trigger"]["key"]
                .as_str()
                .filter(|key| !key.is_empty())?;
            Some(json!({"name": leader["name"], "key": key}))
        })
        .collect()
}

fn status(app: &AppHandle) -> Value {
    let host = super::MANAGER.get().map(|manager| {
        manager.recheck_access();
        let state = manager.state.lock().unwrap();
        let mut status = state.snapshot();
        let screens = crate::tiling::screens(&state.observation.displays);
        let tiler = manager.tiler.lock().unwrap();
        let apps = tiler.window_apps();
        if let Some(rows) = status["workspaces"].as_array_mut() {
            for row in rows {
                let parked = row["name"]
                    .as_str()
                    .map_or(0, |name| state.isolation.count_for(name));
                row["parked"] = json!(parked);
                let centred = row["name"].as_str().and_then(|key| tiler.centred(key));
                state.desks.describe(row, &screens, &apps, centred);
                if let Some(key) = row["name"].as_str() {
                    row["activeLayout"] =
                        json!(tiler.workspace_mode(&screens, &state.tiling_config, key));
                }
                if let Some(windows) = row["name"].as_str().and_then(|key| tiler.zone_windows(key))
                {
                    row["zoneWindows"] = json!(
                        windows
                            .into_iter()
                            .filter_map(|(window, zone)| {
                                let (_, app) = apps.iter().find(|(id, _)| *id == window)?;
                                Some(json!({"zone": zone, "app":app}))
                            })
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
        super::add_steps(&tiler, &mut status);
        status["actionResults"] = manager
            .action_results
            .snapshot_for(&state.desks.config.named);
        status
    });
    let mut status = host.unwrap_or_else(|| json!({"ownership": "unsupported"}));
    status["hooks"] = super::hooks::results();
    if status["ownership"] != "manager" || status["displays"].as_array().is_none_or(Vec::is_empty) {
        status["displays"] = crate::workspace::manager_observation(app, false).displays;
    }
    add_available_areas(&mut status["displays"], crate::bar::available_area);
    let runtime = app.state::<RuntimeState>();
    runtime.note_displays(&status["displays"]);
    status["knownDisplays"] = json!(connected_first(
        runtime.known_displays(),
        &mut status["displays"]
    ));
    status
}

fn add_available_areas(
    displays: &mut Value,
    available: impl Fn(&str, crate::tiling::Rect) -> crate::tiling::Rect,
) {
    for display in displays.as_array_mut().into_iter().flatten() {
        let Some(id) = display["id"].as_str() else {
            continue;
        };
        let Ok(work) = serde_json::from_value(display["workArea"].clone()) else {
            continue;
        };
        let area = available(id, work);
        if area != work {
            display["availableArea"] = json!(area);
        }
    }
}

fn describe(
    desk: &Named,
    all: &[Named],
    values: &BTreeMap<String, Value>,
    saved: &SavedDisplays,
) -> Value {
    let mut keys = Vec::new();
    let mut commands = Vec::new();
    let mut benches = Vec::new();
    if let Some(tiling) = values.get("tiling") {
        for (kind, bindings) in [
            ("direct", &tiling["shortcuts"]["direct"]),
            ("service", &tiling["shortcuts"]["service"]),
            ("gesture", &tiling["gestures"]),
        ] {
            if let Some(bindings) = bindings.as_object() {
                for (chord, binding) in bindings {
                    if binding.as_str().is_some_and(|binding| {
                        points_to(binding, &desk.name)
                            || (!desk.id.is_empty() && points_to(binding, &desk.id))
                    }) {
                        keys.push(json!({"chord": chord, "scope": kind, "command": binding}));
                    } else if binding["run"]
                        .as_str()
                        .is_some_and(|script| mentions(script, &desk.name))
                    {
                        commands.push(format!("Command key {chord}"));
                    }
                }
            }
        }
        if let Some(hooks) = tiling["hooks"].as_object() {
            for (hook, script) in hooks {
                if script
                    .as_str()
                    .is_some_and(|script| mentions(script, &desk.name))
                {
                    commands.push(format!("Hook {hook}"));
                }
            }
        }
    }
    if let Some(profiles) = values
        .get("workspace")
        .and_then(|value| value["profiles"].as_array())
    {
        for bench in profiles {
            let refers =
                |value: &Value| *value == desk.name || (!desk.id.is_empty() && *value == desk.id);
            let landing = refers(&bench["landingDesk"]);
            let placements = bench["layouts"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|layout| layout["placements"].as_array().into_iter().flatten())
                .filter(|slot| refers(&slot["desk"]))
                .count();
            if landing || placements > 0 {
                benches.push(
                    json!({"name": bench["name"], "landing": landing, "placements": placements}),
                );
            }
        }
    }
    if let Some(leaders) = values
        .get("leader")
        .and_then(|value| value["leaders"].as_array())
    {
        for leader in leaders {
            let path = leader["name"].as_str().unwrap_or("Leader Cut");
            command_links(&leader["items"], &desk.name, path, &mut commands);
            opens_on_links(&leader["items"], &desk.id, path, &mut commands);
        }
    }
    for other in all {
        for (kind, actions) in [("enter", &other.enter), ("leave", &other.leave)] {
            if actions.iter().any(|action| {
                action
                    .command_script()
                    .is_some_and(|script| mentions(script, &desk.name))
            }) {
                commands.push(format!("Workspace {} {kind} action", other.name));
            }
        }
    }
    json!({
        "id": desk.id, "name": desk.name, "label": desk.label, "color": desk.color, "layout": desk.layout,
        "zoneLayout": desk.zone_layout, "displayLayouts": desk.display_layouts,
        "displays": PreferredDisplays::saved_for(saved.displays.as_ref(), desk).as_slice(),
        "onlyWhenConnected": saved.only_when_connected(&desk.id, &desk.name),
        "enter": desk.enter, "leave": desk.leave,
        "keys": keys, "benches": benches, "commands": commands,
    })
}

fn opens_on_links(items: &Value, id: &str, path: &str, found: &mut Vec<String>) {
    for item in items.as_array().into_iter().flatten() {
        let path = format!("{path} › {}", item["key"].as_str().unwrap_or_default());
        if !id.is_empty() && item["opensOn"].as_str() == Some(id) {
            found.push(format!("Leader Cut {path} opens on it"));
        }
        opens_on_links(&item["items"], id, &path, found);
    }
}

fn command_links(items: &Value, name: &str, path: &str, found: &mut Vec<String>) {
    for item in items.as_array().into_iter().flatten() {
        let path = format!("{path} › {}", item["key"].as_str().unwrap_or_default());
        if item["action"]["targets"]
            .as_object()
            .is_some_and(|targets| {
                targets.values().any(|target| {
                    let command = &target["command"];
                    command["script"]
                        .as_str()
                        .is_some_and(|script| mentions(script, name))
                        || command["program"]
                            .as_str()
                            .is_some_and(|program| mentions(program, name))
                        || command["args"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|arg| arg.as_str().is_some_and(|arg| mentions(arg, name)))
                })
            })
        {
            found.push(format!("Leader Cut {path}"));
        }
        command_links(&item["items"], name, &path, found);
    }
}

fn mentions(command: &str, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    let separates =
        |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || "'\"`=,;:()[]{}<>|&".contains(c));
    command.match_indices(name).any(|(at, found)| {
        separates(command[..at].chars().next_back())
            && separates(command[at + found.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_first_load_waits_until_window_management_has_started() {
        use std::sync::OnceLock;
        use std::time::Duration;

        static STARTED: OnceLock<()> = OnceLock::new();
        let starting = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            STARTED.set(())
        });
        assert!(wait_for_start(&STARTED, Duration::from_secs(10)));
        starting.join().unwrap().unwrap();
        assert!(!wait_for_start(
            &OnceLock::<()>::new(),
            Duration::from_millis(50)
        ));
    }

    fn initialise(store: &ConfigStore, data: &Path) -> Result<(), ConfigError> {
        store.recover_workspace_edit()?;
        seed(store, data)
    }

    fn apply(store: &ConfigStore, data: &Path, edit: Edit) -> Result<String, ConfigError> {
        store.upgrade_configuration()?;
        store.edit_workspaces(
            &store.current_revision()?,
            edit.files(),
            data,
            |values| {
                edit_file(values, &edit)?;
                Ok(())
            },
            || Ok(None),
        )
    }

    #[test]
    fn spacing_status_keeps_the_system_work_area_and_reports_bar_space_separately() {
        let mut displays = json!([
            {"id": "external", "workArea": {"x": -3200, "y": 0, "width": 3200, "height": 1800}},
            {"id": "built-in", "workArea": {"x": 0, "y": 38, "width": 2056, "height": 1291}}
        ]);
        add_available_areas(&mut displays, |id, mut area| {
            if id == "external" {
                area.y += 32;
                area.height -= 32;
            }
            area
        });
        assert_eq!(displays[0]["workArea"]["height"], 1800);
        assert_eq!(
            displays[0]["availableArea"],
            json!({"x": -3200, "y": 32, "width": 3200, "height": 1768})
        );
        assert!(displays[1].get("availableArea").is_none());
    }

    #[test]
    fn overlay_edits_choose_the_app_or_turn_it_off_and_keep_the_file() {
        let root = tempfile::tempdir().unwrap();
        let local = root.path().join("local");
        let store = ConfigStore::new(root.path().join("folder"));
        fs::create_dir_all(store.folder()).unwrap();
        let text = "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }] # mine\noverlay = 'OpenWhispr'\n";
        fs::write(store.file("tiling"), text).unwrap();
        let edit = |app: &str| Edit::Overlay { app: app.into() };
        apply(&store, &local, edit(" com.example.Whisper ")).unwrap();
        let raw = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(raw.contains("named = [{ name = 'Code' }] # mine"), "{raw}");
        let read = || Config::parse(store.peek_namespace("desks").unwrap().as_ref()).unwrap();
        assert_eq!(read().overlay, "com.example.Whisper");
        apply(&store, &local, edit("")).unwrap();
        assert_eq!(read().overlay, "");
        assert_eq!(read().named.len(), 1);
        assert!(matches!(
            apply(&store, &local, edit("bad\napp")),
            Err(ConfigError::Invalid(message)) if message.contains("control characters")
        ));
    }

    #[test]
    fn display_name_actions_arrive_as_manage_requests() {
        let forget: Request =
            serde_json::from_value(json!({"kind": "manage", "action": {"forgetDisplay": "H1"}}))
                .unwrap();
        assert!(matches!(
            forget,
            Request::Manage { action: Management::ForgetDisplay(id) } if id == "H1"
        ));
        let remember: Request = serde_json::from_value(json!({
            "kind": "manage",
            "action": {"rememberDisplays": [{"id": "H1", "name": "HISENSE"}]}
        }))
        .unwrap();
        assert!(matches!(
            remember,
            Request::Manage { action: Management::RememberDisplays(earlier) }
                if earlier == [KnownDisplay { id: "H1".into(), name: "HISENSE".into(), ..Default::default() }]
        ));
    }

    #[test]
    fn layout_edits_set_or_remove_a_workspace_layout_and_keep_the_file() {
        let root = tempfile::tempdir().unwrap();
        let local = root.path().join("local");
        let store = ConfigStore::new(root.path().join("folder"));
        fs::create_dir_all(store.folder()).unwrap();
        let text = "version = 1\nlayout = 'tiles'\n\n# my desks\n[[workspaces.named]]\nname = 'Code' # main\ncolor = '#112233'\n\n[[workspaces.named]]\nname = 'Mail'\n";
        fs::write(store.file("tiling"), text).unwrap();
        let edit = |value: serde_json::Value| -> Edit {
            serde_json::from_value(json!({"kind": "layout", "name": "Code", "layout": value}))
                .unwrap()
        };
        apply(&store, &local, edit(json!("accordion"))).unwrap();
        let raw = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(raw.contains("# my desks"), "{raw}");
        assert!(raw.contains("name = 'Code' # main"), "{raw}");
        assert!(raw.contains("layout = \"accordion\""), "{raw}");
        let read = || Config::parse(store.peek_namespace("desks").unwrap().as_ref()).unwrap();
        assert_eq!(read().named[0].layout, Some(Mode::Accordion));
        assert_eq!(read().named[0].color.as_deref(), Some("#112233"));
        assert_eq!(read().named[1].layout, None);
        let described = describe(
            &read().named[0],
            &read().named,
            &BTreeMap::new(),
            &SavedDisplays::default(),
        );
        assert_eq!(described["layout"], "accordion");
        apply(&store, &local, edit(json!("float"))).unwrap();
        assert_eq!(read().named[0].layout, Some(Mode::Float));
        apply(&store, &local, edit(json!("tiles"))).unwrap();
        assert_eq!(read().named[0].layout, Some(Mode::Tiles));
        apply(&store, &local, edit(serde_json::Value::Null)).unwrap();
        assert_eq!(read().named[0].layout, None);
        let raw = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(!raw.contains("layout = \"tiles\""), "{raw}");
        assert!(raw.contains("layout = 'tiles'"), "{raw}");
        assert_eq!(
            describe(
                &read().named[1],
                &read().named,
                &BTreeMap::new(),
                &SavedDisplays::default()
            )["layout"],
            serde_json::Value::Null
        );
        assert!(
            serde_json::from_value::<Edit>(
                json!({"kind": "layout", "name": "Code", "layout": "grid"})
            )
            .is_err()
        );
        assert!(Config::parse(Some(&json!({"named": [{"name": "A", "layout": "grid"}]}))).is_err());
    }

    #[test]
    fn fresh_stays_empty_and_upgrade_writes_the_old_defaults_once() {
        let root = tempfile::tempdir().unwrap();
        let fresh = ConfigStore::new(root.path().join("fresh"));
        let local = root.path().join("local");
        initialise(&fresh, &local).unwrap();
        assert!(fresh.is_new(), "a first run does not create a config file");
        fs::create_dir_all(fresh.folder()).unwrap();
        fs::write(fresh.folder().join("tiling.schema.json"), "{}").unwrap();
        fs::write(
            fresh.file("tiling"),
            "# made after the upgrade\ninner = 5\n",
        )
        .unwrap();
        initialise(&fresh, &local).unwrap();
        assert!(fresh.peek_namespace("desks").unwrap().is_none());
        assert_eq!(with_implied(&fresh, &local, None), None);

        let upgraded = ConfigStore::new(root.path().join("upgraded"));
        let local = root.path().join("old-local");
        fs::create_dir_all(upgraded.folder()).unwrap();
        write_atomic(
            &upgraded.file("tiling"),
            b"version = 1\n# my keys\n[shortcuts.direct]\n\"Alt+1\" = 'desk-switch 1'\n",
        )
        .unwrap();
        initialise(&upgraded, &local).unwrap();
        let raw = fs::read_to_string(upgraded.file("tiling")).unwrap();
        assert!(raw.contains("# my keys\n[shortcuts.direct]\n\"Alt+1\" = 'desk-switch 1'"));
        assert_eq!(
            Config::parse(upgraded.peek_namespace("desks").unwrap().as_ref()).unwrap(),
            Config::legacy()
        );
        assert!(migration(&local).seeded.contains(&folder_key(&upgraded)));
        fs::write(
            upgraded.file("tiling"),
            "version = 1\n[workspaces]\nnamed = []\n",
        )
        .unwrap();
        initialise(&upgraded, &local).unwrap();
        assert!(
            crate::manager::desk_names(upgraded.peek_namespace("desks").unwrap().as_ref())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn an_unwritten_seed_keeps_the_old_defaults_in_memory_and_retries() {
        let root = tempfile::tempdir().unwrap();
        let local = root.path().join("local");
        let store = ConfigStore::new(root.path().join("old"));
        fs::create_dir_all(store.folder()).unwrap();
        let keys = "version = 1\n[shortcuts.direct]\n\"Alt+1\" = 'desk-switch 1'\n";
        fs::write(
            store
                .folder()
                .join(crate::runtime::config::last_good_name("tiling")),
            keys,
        )
        .unwrap();
        fs::write(store.file("tiling"), format!("{keys}[hooks\n")).unwrap();
        assert!(matches!(
            initialise(&store, &local),
            Err(ConfigError::Broken(_))
        ));
        let desks = store.read_namespace("desks").unwrap();
        assert_eq!(desks, None);
        let desks = with_implied(&store, &local, desks);
        assert_eq!(Config::parse(desks.as_ref()).unwrap(), Config::legacy());
        assert!(!migration(&local).seeded.contains(&folder_key(&store)));

        fs::write(store.file("tiling"), keys).unwrap();
        seed(&store, &local).unwrap();
        let written = store.read_namespace("desks").unwrap();
        assert_eq!(Config::parse(written.as_ref()).unwrap(), Config::legacy());
        assert_eq!(with_implied(&store, &local, written.clone()), written);
        assert!(migration(&local).seeded.contains(&folder_key(&store)));
    }

    #[test]
    fn a_folder_adopted_later_is_seeded_by_its_contents() {
        let root = tempfile::tempdir().unwrap();
        let local = root.path().join("local");
        let fresh = ConfigStore::new(root.path().join("fresh"));
        initialise(&fresh, &local).unwrap();
        fs::create_dir_all(fresh.folder()).unwrap();
        fs::write(fresh.file("tiling"), "inner = 5\n").unwrap();

        let old = ConfigStore::new(root.path().join("dotfiles"));
        fs::create_dir_all(old.folder()).unwrap();
        fs::write(old.file("leaders"), "version = 1\n").unwrap();
        seed(&old, &local).unwrap();
        assert_eq!(
            crate::manager::desk_names(old.peek_namespace("desks").unwrap().as_ref())
                .unwrap()
                .len(),
            7
        );

        let moved = ConfigStore::new(root.path().join("moved"));
        fs::create_dir_all(moved.folder()).unwrap();
        fs::copy(fresh.file("tiling"), moved.file("tiling")).unwrap();
        relocated(&fresh, &moved, &local, true);
        seed(&moved, &local).unwrap();
        assert!(moved.peek_namespace("desks").unwrap().is_none());
    }

    #[test]
    fn an_edit_after_the_upgrade_keeps_the_seeded_workspaces() {
        let root = tempfile::tempdir().unwrap();
        let local = root.path().join("local");
        let store = ConfigStore::new(root.path().join("old"));
        fs::create_dir_all(store.folder()).unwrap();
        fs::write(store.file("tiling"), "version = 1\n").unwrap();
        let edit = Edit::Create {
            name: "Mail".into(),
            label: None,
            color: None,
            displays: "".into(),
            position: 7,
        };
        seed(&store, &local).unwrap();
        apply(&store, &local, edit).unwrap();
        let names =
            crate::manager::desk_names(store.peek_namespace("desks").unwrap().as_ref()).unwrap();
        assert_eq!(names, ["1", "2", "3", "4", "5", "6", "7", "Mail"]);
    }

    #[test]
    fn a_label_is_saved_with_the_workspace_and_refused_when_another_uses_it() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        fs::write(
            store.file("tiling"),
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }, { name = 'Top' }]\n",
        )
        .unwrap();
        let label = |name: &str, label: Option<&str>| {
            apply(
                &store,
                root.path(),
                Edit::Label {
                    name: name.into(),
                    label: label.map(str::to_owned),
                },
            )
        };
        let saved = || {
            let desks = store.peek_namespace("desks").unwrap();
            Config::parse(desks.as_ref()).unwrap().named[1]
                .label
                .clone()
        };
        label("Top", Some("t")).unwrap();
        assert_eq!(saved().as_deref(), Some("T"));
        assert!(matches!(
            label("Code", Some("T")),
            Err(ConfigError::Invalid(problem)) if problem.contains("can't both use the label T")
        ));
        assert!(matches!(
            label("Code", Some("ab")),
            Err(ConfigError::Invalid(problem)) if problem == "Enter one letter or digit as the label."
        ));
        label("Top", None).unwrap();
        assert_eq!(saved(), None);
        apply(
            &store,
            root.path(),
            Edit::Create {
                name: "Web".into(),
                label: Some("w".into()),
                color: None,
                displays: "".into(),
                position: 1,
            },
        )
        .unwrap();
        assert_eq!(saved().as_deref(), Some("W"));
    }

    #[test]
    fn showing_only_when_connected_is_saved_on_this_computer_and_goes_with_the_workspace() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        fs::write(
            store.file("tiling"),
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }, { name = 'Top' }]\n",
        )
        .unwrap();
        let switch = |on: bool| {
            apply(
                &store,
                root.path(),
                Edit::OnlyWhenConnected {
                    name: "Top".into(),
                    on,
                },
            )
            .unwrap()
        };
        let saved = || {
            let settings = store.read_namespace("settings").unwrap()?;
            settings.get(crate::manager::ONLY_WHEN_CONNECTED).cloned()
        };
        switch(true);
        switch(true);
        assert_eq!(saved(), Some(json!(["top"])));
        let settings = store.read_namespace("settings").unwrap();
        let config = Config::parse(store.peek_namespace("desks").unwrap().as_ref())
            .unwrap()
            .with_saved(&SavedDisplays::of(settings.as_ref()));
        assert_eq!(
            config
                .named
                .iter()
                .map(|desk| desk.only_when_connected)
                .collect::<Vec<_>>(),
            [false, true]
        );
        switch(false);
        assert_eq!(saved(), None);
        switch(true);
        apply(
            &store,
            root.path(),
            Edit::Remove {
                name: "Top".into(),
                target: Some("Code".into()),
            },
        )
        .unwrap();
        assert_eq!(saved(), None);
    }

    #[test]
    fn a_workspace_display_is_saved_on_this_computer_only() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        fs::write(
            store.file("tiling"),
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code', display = 'HISENSE' }]\n",
        )
        .unwrap();
        let displays = |store: &ConfigStore| {
            store
                .load()
                .unwrap()
                .document
                .namespaces
                .get("settings")
                .and_then(|settings| settings.get(crate::manager::DESK_DISPLAYS).cloned())
        };
        apply(
            &store,
            root.path(),
            Edit::Create {
                name: " Mail ".into(),
                label: None,
                color: None,
                displays: "DELL-ID".into(),
                position: 1,
            },
        )
        .unwrap();
        assert_eq!(displays(&store), Some(json!({"mail": "DELL-ID"})));
        let tiling = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(!tiling.contains("display"), "{tiling}");

        apply(
            &store,
            root.path(),
            Edit::Displays {
                name: "Code".into(),
                displays: "built-in".into(),
            },
        )
        .unwrap();
        assert_eq!(
            displays(&store),
            Some(json!({"mail": "DELL-ID", "code": "built-in"}))
        );
        let values = store.load().unwrap().document.namespaces;
        let config = Config::parse(values.get("desks")).unwrap();
        let saved = SavedDisplays::of(values.get("settings"));
        assert_eq!(
            describe(&config.named[0], &config.named, &values, &saved)["displays"],
            json!(["built-in"])
        );

        apply(
            &store,
            root.path(),
            Edit::Displays {
                name: "Code".into(),
                displays: serde_json::from_value(json!(["DELL", "built-in"])).unwrap(),
            },
        )
        .unwrap();
        assert_eq!(
            displays(&store),
            Some(json!({"mail": "DELL-ID", "code": ["DELL", "built-in"]}))
        );

        apply(
            &store,
            root.path(),
            Edit::Displays {
                name: "Mail".into(),
                displays: " ".into(),
            },
        )
        .unwrap();
        assert_eq!(
            displays(&store),
            Some(json!({"code": ["DELL", "built-in"]}))
        );
        apply(
            &store,
            root.path(),
            Edit::Create {
                name: "Notes".into(),
                label: None,
                color: None,
                displays: Default::default(),
                position: 0,
            },
        )
        .unwrap();
        assert_eq!(
            displays(&store),
            Some(json!({"code": ["DELL", "built-in"]}))
        );
    }

    #[test]
    fn names_differing_in_case_still_load_but_new_ones_must_differ() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        fs::write(
            store.file("tiling"),
            "version = 1\n[hooks]\nfocus-changed = 'echo hi'\n[workspaces]\nnamed = [{ name = 'code' }, { name = 'Code' }]\n",
        )
        .unwrap();
        let snapshot = store.load().unwrap();
        assert_eq!(snapshot.recovered_from, None);
        assert_eq!(
            snapshot.document.namespaces["tiling"]["hooks"]["focus-changed"],
            "echo hi"
        );
        assert_eq!(
            crate::manager::desk_names(snapshot.document.namespaces.get("desks")).unwrap(),
            ["code", "Code"]
        );
        fs::write(
            store.file("tiling"),
            "version = 1\n[workspaces]\nnamed = [{ name = 'code' }, { name = 'Code' }]\n",
        )
        .unwrap();
        let create = Edit::Create {
            name: "CODE".into(),
            label: None,
            color: None,
            displays: "".into(),
            position: 0,
        };
        assert!(apply(&store, root.path(), create).is_err());
        let rename = Edit::Rename {
            name: "code".into(),
            target: "CoDe".into(),
        };
        assert!(apply(&store, root.path(), rename).is_err());
        let recolour = Edit::Color {
            name: "Code".into(),
            color: Some("#112233".into()),
        };
        apply(&store, root.path(), recolour).unwrap();
    }

    #[test]
    fn shell_commands_mention_a_workspace_only_as_a_whole_word() {
        for (command, name) in [
            ("nimble desk-switch 1", "1"),
            ("nimble workspace-send '1'", "1"),
            ("open --workspace=1 && echo done", "1"),
            ("nimble desk-switch \"Deep Work\"", "Deep Work"),
        ] {
            assert!(mentions(command, name), "{command}");
        }
        for (command, name) in [
            ("sleep 10", "1"),
            ("open -a App1", "1"),
            ("echo $1", "1"),
            ("cd ~/Code/project", "Code"),
            ("codesign --verify", "code"),
            ("anything", " "),
        ] {
            assert!(!mentions(command, name), "{command}");
        }
        let desk = Named {
            id: String::new(),
            name: "1".into(),
            label: None,
            only_when_connected: false,
            color: None,
            layout: None,
            zone_layout: None,
            display_layouts: BTreeMap::new(),
            displays: Default::default(),
            enter: Vec::new(),
            leave: Vec::new(),
        };
        let values = BTreeMap::from([(
            "tiling".to_owned(),
            json!({
                "shortcuts": {"direct": {
                    "Alt+S": {"run": "sleep 10 && say 11"},
                    "Alt+1": {"run": "nimble desk-switch 1"},
                }},
                "hooks": {"focus-changed": "sketchybar --trigger 10"},
            }),
        )]);
        assert_eq!(
            describe(
                &desk,
                std::slice::from_ref(&desk),
                &values,
                &SavedDisplays::default()
            )["commands"],
            json!(["Command key Alt+1"])
        );
    }

    #[test]
    fn wheel_and_button_bindings_follow_a_workspace() {
        let mut namespaces = BTreeMap::from([
            (
                "desks".to_owned(),
                json!({"named": [{"id": "code", "name": "Code"}, {"id": "mail", "name": "Mail"}]}),
            ),
            (
                "tiling".to_owned(),
                json!({"gestures": {
                    "Alt+Button4": "workspace-switch Code",
                    "Alt+Button5": "next",
                    "Alt+WheelUp": {"run": "true"},
                }}),
            ),
        ]);
        let named: Vec<Named> =
            serde_json::from_value(namespaces["desks"]["named"].clone()).unwrap();
        let described = describe(&named[0], &named, &namespaces, &SavedDisplays::default());
        assert_eq!(
            described["keys"],
            json!([{"chord": "Alt+Button4", "scope": "gesture", "command": "workspace-switch Code"}])
        );
        retarget(&mut namespaces, "Code", Some("Dev"), false).unwrap();
        assert_eq!(
            namespaces["tiling"]["gestures"]["Alt+Button4"],
            "workspace-switch Dev"
        );
        retarget(&mut namespaces, "Dev", None, true).unwrap();
        assert_eq!(
            namespaces["tiling"]["gestures"],
            json!({"Alt+Button5": "next", "Alt+WheelUp": {"run": "true"}})
        );
    }

    #[test]
    fn a_workspace_action_mentions_another_only_as_a_whole_word() {
        let named: Vec<Named> = serde_json::from_value(json!([
            {"id": "one", "name": "1"},
            {"id": "mail", "name": "Mail", "enter": [{"command": "sleep 10"}]},
        ]))
        .unwrap();
        let described = describe(
            &named[0],
            &named,
            &BTreeMap::new(),
            &SavedDisplays::default(),
        );
        assert_eq!(described["commands"], json!([]));
    }

    #[test]
    fn removing_a_workspace_moves_or_clears_opens_on_and_lists_those_leader_cuts() {
        let leader = json!({"leaders": [{"name": "Main", "items": [
            {"type": "action", "key": "t", "opensOn": "term", "action": {"id": "t"}},
            {"type": "submenu", "key": "o", "items": [
                {"type": "action", "key": "g", "opensOn": "term", "action": {"id": "g"}},
                {"type": "action", "key": "m", "opensOn": "mail", "action": {"id": "m"}},
            ]},
        ]}]});
        let desk = Named {
            id: "term".into(),
            name: "Terminal".into(),
            label: None,
            only_when_connected: false,
            color: None,
            layout: None,
            zone_layout: None,
            display_layouts: BTreeMap::new(),
            displays: Default::default(),
            enter: Vec::new(),
            leave: Vec::new(),
        };
        let values = BTreeMap::from([("leader".to_owned(), leader.clone())]);
        let described = describe(
            &desk,
            std::slice::from_ref(&desk),
            &values,
            &SavedDisplays::default(),
        );
        assert_eq!(described["id"], "term");
        assert_eq!(
            described["commands"],
            json!([
                "Leader Cut Main › t opens on it",
                "Leader Cut Main › o › g opens on it"
            ])
        );

        let mut moved = leader.clone();
        retarget_opens_on(&mut moved, "term", Some("code"));
        let items = &moved["leaders"][0]["items"];
        assert_eq!(items[0]["opensOn"], "code");
        assert_eq!(items[1]["items"][0]["opensOn"], "code");
        assert_eq!(items[1]["items"][1]["opensOn"], "mail");

        let mut cleared = leader;
        retarget_opens_on(&mut cleared, "term", None);
        let items = &cleared["leaders"][0]["items"];
        assert!(items[0].get("opensOn").is_none());
        assert!(items[1]["items"][0].get("opensOn").is_none());
        assert_eq!(items[1]["items"][1]["opensOn"], "mail");
    }

    #[test]
    fn removing_a_workspace_moves_or_clears_where_app_rules_send_windows() {
        let mut namespaces = BTreeMap::from([
            (
                "desks".to_owned(),
                json!({"named": [{"id": "mail", "name": "Post"}, {"id": "code", "name": "Code"}]}),
            ),
            (
                "tiling".to_owned(),
                json!({"rules": [
                    {"appName": "Mail", "manage": "tile", "workspace": "mail", "windows": "first", "width": 60},
                    {"appName": "Editor", "manage": "tile", "workspace": "code"},
                ]}),
            ),
        ]);
        let remove =
            |namespaces: &mut BTreeMap<String, Value>, name: &str, target: Option<&str>| {
                let edit = Edit::Remove {
                    name: name.into(),
                    target: target.map(str::to_owned),
                };
                edit_file(namespaces, &edit).unwrap();
                namespaces["tiling"]["rules"].clone()
            };
        assert_eq!(
            remove(&mut namespaces, "Post", Some("Code")),
            json!([
                {"appName": "Mail", "manage": "tile", "workspace": "code", "windows": "first", "width": 60},
                {"appName": "Editor", "manage": "tile", "workspace": "code"},
            ])
        );
        assert_eq!(
            remove(&mut namespaces, "Code", None),
            json!([
                {"appName": "Mail", "manage": "tile", "width": 60},
                {"appName": "Editor", "manage": "tile"},
            ])
        );
    }

    #[test]
    fn migration_points_name_references_at_ids() {
        let mut namespaces = BTreeMap::from([
            (
                "desks".to_owned(),
                json!({"named": [{"name": "Dev tools"}, {"name": "1"}]}),
            ),
            (
                "tiling".to_owned(),
                json!({"shortcuts": {"direct": {
                    "Alt+1": "workspace-switch Dev tools",
                    "Alt+2": "workspace-switch 1",
                    "Alt+3": "workspace-switch --toggle Dev tools",
                    "Alt+4": "workspace-move-to-display here Dev tools",
                    "Alt+5": "workspace-swap-displays left",
                    "Alt+R": {"run": "nimble workspace-switch 'Dev tools'"},
                }}}),
            ),
            (
                "workspace".to_owned(),
                json!({"profiles": [{
                    "landingDesk": "Dev tools",
                    "workspaceLayouts": {"Dev tools": "tiles"},
                    "layouts": [{"placements": [{"desk": "Dev tools"}, {"desk": "1"}]}],
                }]}),
            ),
            (
                "settings".to_owned(),
                json!({"deskDisplays": {"Dev tools": "DELL"}}),
            ),
        ]);
        migrate_to_ids(&mut namespaces);
        assert_eq!(namespaces["desks"]["named"][0]["id"], "dev-tools");
        let keys = &namespaces["tiling"]["shortcuts"]["direct"];
        assert_eq!(keys["Alt+1"], "workspace-switch dev-tools");
        assert_eq!(keys["Alt+2"], "workspace-switch 1");
        assert_eq!(keys["Alt+3"], "workspace-switch --toggle dev-tools");
        assert_eq!(keys["Alt+4"], "workspace-move-to-display here dev-tools");
        assert_eq!(keys["Alt+5"], "workspace-swap-displays left");
        assert_eq!(keys["Alt+R"]["run"], "nimble workspace-switch 'Dev tools'");
        let bench = &namespaces["workspace"]["profiles"][0];
        assert_eq!(bench["landingDesk"], "dev-tools");
        assert_eq!(bench["workspaceLayouts"], json!({"dev-tools": "tiles"}));
        assert_eq!(bench["layouts"][0]["placements"][0]["desk"], "dev-tools");
        assert_eq!(bench["layouts"][0]["placements"][1]["desk"], "1");
        assert_eq!(
            namespaces["settings"]["deskDisplays"],
            json!({"dev-tools": "DELL"})
        );
        let config = Config::parse(namespaces.get("desks"))
            .unwrap()
            .with_displays(namespaces["settings"].get("deskDisplays"));
        assert_eq!(config.named[0].displays, "DELL".into());
        assert_eq!(config.resolve_name("dev-tools"), Some("Dev tools"));
    }

    #[test]
    fn migration_never_rewrites_a_reference_twice() {
        let mut namespaces = BTreeMap::from([
            (
                "desks".to_owned(),
                json!({"named": [{"name": "Dev tools"}, {"name": "dev-tools"}]}),
            ),
            (
                "tiling".to_owned(),
                json!({"shortcuts": {"direct": {
                    "Alt+1": "workspace-switch Dev tools",
                    "Alt+2": "workspace-switch dev-tools",
                }}}),
            ),
        ]);
        migrate_to_ids(&mut namespaces);
        let rows = &namespaces["desks"]["named"];
        assert_eq!(rows[0]["id"], "dev-tools-2");
        assert_eq!(rows[1]["id"], "dev-tools");
        let keys = &namespaces["tiling"]["shortcuts"]["direct"];
        assert_eq!(keys["Alt+1"], "workspace-switch dev-tools-2");
        assert_eq!(keys["Alt+2"], "workspace-switch dev-tools");
        let config = Config::parse(namespaces.get("desks")).unwrap();
        assert_eq!(config.resolve_name("dev-tools-2"), Some("Dev tools"));
        assert_eq!(config.resolve_name("dev-tools"), Some("dev-tools"));
    }

    #[test]
    fn a_name_cannot_take_another_workspaces_id() {
        let mut namespaces = BTreeMap::from([(
            "desks".to_owned(),
            json!({"named": [{"id": "1", "name": "Mail"}, {"id": "2", "name": "2"}]}),
        )]);
        let error = edit_file(
            &mut namespaces,
            &Edit::Rename {
                name: "2".into(),
                target: "1".into(),
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("as its ID"), "{error}");
        assert!(
            edit_file(
                &mut namespaces,
                &Edit::Create {
                    name: "1".into(),
                    label: None,
                    color: None,
                    displays: Default::default(),
                    position: 2,
                },
            )
            .is_err()
        );
        let config = edit_file(
            &mut namespaces,
            &Edit::Create {
                name: "Two".into(),
                label: None,
                color: None,
                displays: Default::default(),
                position: 2,
            },
        )
        .unwrap();
        assert_eq!(config.named[2].id, "two");
    }

    #[test]
    fn ids_are_written_once_on_load_keeping_comments() {
        let source = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(source.path());
        fs::write(
            store.file("tiling"),
            "version = 1\n\n# My Workspaces\n[[workspaces.named]]\nname = \"Dev tools\" # tools\n\n[[workspaces.named]]\nid = \"mail\"\nname = \"Inbox\"\n",
        )
        .unwrap();
        store.upgrade_configuration().unwrap();
        stamp_workspace_ids(&store, local.path()).unwrap();
        let text = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(text.contains("# My Workspaces"), "{text}");
        assert!(text.contains("name = \"Dev tools\" # tools"), "{text}");
        assert!(text.contains("id = \"dev-tools\""), "{text}");
        assert!(text.contains("id = \"mail\""), "{text}");
        let once = fs::read(store.file("tiling")).unwrap();
        stamp_workspace_ids(&store, local.path()).unwrap();
        assert_eq!(fs::read(store.file("tiling")).unwrap(), once);
    }

    #[test]
    fn new_workspaces_get_unique_ids_and_renames_keep_them() {
        let mut rows = vec![
            json!({"name": "Code"}),
            json!({"id": "code", "name": "Other"}),
        ];
        stamp_ids(&mut rows);
        assert_eq!(rows[0]["id"], "code-2");
        assert_eq!(rows[1]["id"], "code");
        let mut namespaces = BTreeMap::from([(
            "desks".to_owned(),
            json!({"named": [{"id": "dev-tools", "name": "Dev tools"}]}),
        )]);
        let config = edit_file(
            &mut namespaces,
            &Edit::Rename {
                name: "Dev tools".into(),
                target: "Tools".into(),
            },
        )
        .unwrap();
        assert_eq!(config.named[0].id, "dev-tools");
        assert_eq!(config.named[0].name, "Tools");
        let config = edit_file(
            &mut namespaces,
            &Edit::Create {
                name: "Dev tools".into(),
                label: None,
                color: None,
                displays: Default::default(),
                position: 1,
            },
        )
        .unwrap();
        assert_eq!(config.named[1].id, "dev-tools-2");
        assert_eq!(namespaces["desks"]["named"][1]["id"], "dev-tools-2");
    }

    #[test]
    fn rename_and_remove_keep_toml_spelling_comments_and_shell_commands() {
        let source = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(source.path());
        for (file, bytes) in [
            (
                "tiling",
                include_str!("../../tests/fixtures/workspace-names/v1/tiling.toml"),
            ),
            (
                "workspaces",
                include_str!("../../tests/fixtures/workspace-names/v1/workspaces.toml"),
            ),
            (
                "settings",
                "version = 1\ndeskDisplays = { Code = \"DELL\" } # Keep this override.\n",
            ),
            (
                "leaders",
                "version = 1\n\n[leaders.main]\nname = \"Main\" # Keep this leader.\n",
            ),
        ] {
            fs::write(store.file(file), bytes).unwrap();
        }
        let tiling = fs::read_to_string(store.file("tiling")).unwrap().replace(
            "[hooks]",
            "\"Alt+C\" = { run  = 'nimble desk-switch Code' } # manual\n\n[shortcuts.service]\nc = 'workspace-send Code' # service\n\n[hooks]",
        );
        fs::write(store.file("tiling"), &tiling).unwrap();
        let path = store.file("workspaces");
        let benches = fs::read_to_string(&path).unwrap().replace(
            "[[profiles.items]]",
            "[profiles.workspaceLayouts] # Keep layouts.\n# Keep the chosen mode.\nCode = 'tiles' # Keep this mode.\nElsewhere = 'zones' # Keep this override.\n\n[[profiles.items]]",
        );
        fs::write(&path, benches).unwrap();
        let leaders = fs::read(store.file("leaders")).unwrap();
        apply(
            &store,
            local.path(),
            Edit::Rename {
                name: "Code".into(),
                target: "Review".into(),
            },
        )
        .unwrap();
        let renamed = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(renamed.contains("[[desks.named]]\nname = \"Review\""));
        assert!(renamed.contains("\"Alt+1\" = \"desk-switch Review\""));
        assert!(renamed.contains("c = \"workspace-send Review\" # service"));
        assert!(renamed.contains("\"Alt+C\" = { run  = 'nimble desk-switch Code' } # manual"));
        assert_eq!(
            renamed.split("[hooks]").nth(1),
            tiling.split("[hooks]").nth(1)
        );
        let benches = fs::read_to_string(store.file("workspaces")).unwrap();
        assert!(benches.contains("landingDesk = \"Review\" # Keep this landing target."));
        assert!(benches.contains("desk = \"Review\" # Keep this slot target."));
        assert!(benches.contains("futureSlot = true"));
        assert!(
            benches.contains("[profiles.workspaceLayouts] # Keep layouts."),
            "{benches}"
        );
        assert!(benches.contains("Review = \"tiles\""), "{benches}");
        assert!(
            benches.contains("Elsewhere = 'zones' # Keep this override."),
            "{benches}"
        );
        assert!(!store.file("benches").exists());
        let settings = fs::read_to_string(store.file("settings")).unwrap();
        assert!(settings.contains("deskDisplays = { Review = \"DELL\" } # Keep this override."));
        assert_eq!(fs::read(store.file("leaders")).unwrap(), leaders);

        let remove = |target: Option<&str>| Edit::Remove {
            name: "Review".into(),
            target: target.map(str::to_owned),
        };
        apply(
            &store,
            local.path(),
            Edit::Create {
                name: "Mail".into(),
                label: None,
                displays: "built-in".into(),
                color: None,
                position: 1,
            },
        )
        .unwrap();
        assert!(apply(&store, local.path(), remove(None)).is_err());
        let edit = remove(Some("Mail"));
        let before = store.current_revision().unwrap();
        assert!(
            store
                .edit_workspaces(
                    &before,
                    edit.files(),
                    local.path(),
                    |values| {
                        edit_file(values, &edit)?;
                        Ok(())
                    },
                    || Err(ConfigError::Invalid(
                        "A parked window refused to move".into()
                    ))
                )
                .is_err()
        );
        assert_eq!(store.current_revision().unwrap(), before);
        apply(&store, local.path(), edit).unwrap();
        let removed = fs::read_to_string(store.file("tiling")).unwrap();
        assert!(!removed.contains("desk-switch Review"));
        assert!(!removed.contains("workspace-send Review"));
        assert!(removed.contains("nimble desk-switch Code"));
        let benches = fs::read_to_string(store.file("workspaces")).unwrap();
        assert!(benches.contains("landingDesk = \"Mail\""));
        assert!(!benches.contains("Review ="));
        assert!(!benches.contains("Mail ="));
        assert!(
            benches.contains("Elsewhere = 'zones' # Keep this override."),
            "{benches}"
        );

        apply(
            &store,
            local.path(),
            Edit::Remove {
                name: "Mail".into(),
                target: None,
            },
        )
        .unwrap();
        assert_eq!(
            store.peek_namespace("desks").unwrap().unwrap()["named"],
            json!([])
        );
        assert!(
            store.peek_namespace("workspace").unwrap().unwrap()["profiles"][0]
                .get("landingDesk")
                .is_none()
        );
    }

    #[test]
    fn reordering_keeps_comments_with_rows_and_stale_and_broken_edits_write_nothing() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        let file = store.file("tiling");
        let text = "version = 1\n[workspaces]\n# Code comment\n[[workspaces.named]]\nname = 'Code'\nfuture = 7\n# Mail comment\n[[workspaces.named]]\nname = 'Mail'\n";
        fs::write(&file, text).unwrap();
        let based_on = store.current_revision().unwrap();
        let edit = Edit::Reorder {
            name: "Code".into(),
            position: 1,
        };
        apply(&store, root.path(), edit).unwrap();
        let reordered = fs::read_to_string(&file).unwrap();
        assert!(
            reordered.find("# Mail comment").unwrap() < reordered.find("# Code comment").unwrap()
        );
        assert!(
            reordered.contains("# Code comment\n[[workspaces.named]]\nname = 'Code'\nfuture = 7")
        );
        assert!(matches!(
            store.edit_workspaces(
                &based_on,
                &["desks"],
                root.path(),
                |_| panic!("stale"),
                || panic!("stale")
            ),
            Err(ConfigError::Conflict { .. })
        ));
        assert_eq!(fs::read_to_string(&file).unwrap(), reordered);

        fs::write(&file, "version = 1\n[workspaces]\nnamed = [").unwrap();
        let result = apply(
            &store,
            root.path(),
            Edit::Create {
                name: "Notes".into(),
                label: None,
                color: None,
                displays: "".into(),
                position: 0,
            },
        );
        assert!(matches!(result, Err(ConfigError::Broken(_))));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "version = 1\n[workspaces]\nnamed = ["
        );
        assert!(store.load().unwrap().recovered_from.is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_workspace_edit_writes_through_a_link() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        let target = root.path().join("dotfile.toml");
        fs::write(
            &target,
            "version = 1\n[workspaces]\nnamed = [{ name = 'Code' }]\n",
        )
        .unwrap();
        std::os::unix::fs::symlink(&target, store.file("tiling")).unwrap();
        apply(
            &store,
            root.path(),
            Edit::Create {
                name: "chat".into(),
                label: None,
                color: None,
                displays: "".into(),
                position: 0,
            },
        )
        .unwrap();
        assert!(store.file("tiling").is_symlink());
        let written = fs::read_to_string(&target).unwrap();
        assert!(written.contains("name = \"chat\""), "{written}");
        assert!(written.contains("Code"), "{written}");
        assert!(
            apply(
                &store,
                root.path(),
                Edit::Rename {
                    name: "Code".into(),
                    target: " Chat ".into()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn workspace_actions_save_reorder_carry_on_rename_drop_on_remove_and_keep_unrelated_toml() {
        let root = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        let initial = "\
version = 1
# Unrelated top comment
inner = { horizontal = 8, vertical = 12 }

[shortcuts.direct]
\"Alt+1\" = 'workspace-switch Mail'

[hooks]
# Keep hooks byte-for-byte
workspaceChanged = 'echo \"$NIMBLE_FOCUSED_WORKSPACE\"'

[workspaces]
# Mail workspace
[[workspaces.named]]
name = \"Mail\"
display = \"HISENSE\"

# Code workspace
[[workspaces.named]]
name = \"Code\"
display = \"built-in\"
";
        fs::write(store.file("tiling"), initial).unwrap();

        for (trigger, action) in [
            (
                ActionTrigger::Enter,
                WorkspaceAction::Bench {
                    bench: "Inbox zero".into(),
                },
            ),
            (
                ActionTrigger::Enter,
                WorkspaceAction::Command {
                    command: "echo enter Mail".into(),
                },
            ),
            (
                ActionTrigger::Enter,
                WorkspaceAction::App {
                    app: "com.spotify.client".into(),
                    label: Some("Spotify".into()),
                },
            ),
            (
                ActionTrigger::Enter,
                WorkspaceAction::Url {
                    url: "https://mail.example.com".into(),
                },
            ),
            (
                ActionTrigger::Leave,
                WorkspaceAction::Command {
                    command: "echo leave".into(),
                },
            ),
        ] {
            apply(
                &store,
                local.path(),
                Edit::AddAction {
                    name: "Mail".into(),
                    trigger,
                    action,
                },
            )
            .unwrap();
        }

        apply(
            &store,
            local.path(),
            Edit::ReorderAction {
                name: "Mail".into(),
                trigger: ActionTrigger::Enter,
                from: 3,
                to: 0,
            },
        )
        .unwrap();

        let url = "\n[[workspaces.named.enter]]\nurl = \"https://mail.example.com\"\n";
        let enter = "\n[[workspaces.named.enter]]\nbench = \"Inbox zero\"\n\
            \n[[workspaces.named.enter]]\ncommand = \"echo enter Mail\"\n\
            \n[[workspaces.named.enter]]\napp = \"com.spotify.client\"\nlabel = \"Spotify\"\n";
        let leave = "\n[[workspaces.named.leave]]\ncommand = \"echo leave\"\n";
        // Nimble drops a Workspace `display` from tiling.toml the next time it writes the file.
        let initial = initial
            .replace("\ndisplay = \"HISENSE\"", "")
            .replace("\ndisplay = \"built-in\"", "");
        let mail = "name = \"Mail\"\n";
        let after_actions = fs::read_to_string(store.file("tiling")).unwrap();
        assert_eq!(
            after_actions,
            initial.replace(mail, &format!("{mail}{url}{enter}{leave}"))
        );
        let parsed = Config::parse(store.peek_namespace("desks").unwrap().as_ref()).unwrap();
        assert_eq!(parsed.named[0].enter.len(), 4);
        assert_eq!(
            parsed.named[0].enter[0],
            WorkspaceAction::Url {
                url: "https://mail.example.com".into()
            }
        );
        assert_eq!(parsed.named[0].leave.len(), 1);

        let values = store.load().unwrap().document.namespaces;
        let desc = describe(
            &parsed.named[0],
            &parsed.named,
            &values,
            &SavedDisplays::default(),
        );
        assert!(
            desc["commands"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == "Workspace Mail enter action")
        );

        apply(
            &store,
            local.path(),
            Edit::Rename {
                name: "Mail".into(),
                target: "Inbox".into(),
            },
        )
        .unwrap();
        let renamed_toml = fs::read_to_string(store.file("tiling")).unwrap();
        assert_eq!(
            renamed_toml,
            after_actions
                .replace("name = \"Mail\"", "name = \"Inbox\"\nid = \"mail\"")
                .replace("'workspace-switch Mail'", "\"workspace-switch Inbox\"")
        );
        let renamed = Config::parse(store.peek_namespace("desks").unwrap().as_ref()).unwrap();
        assert_eq!(renamed.named[0].name, "Inbox");
        assert_eq!(renamed.named[0].enter, parsed.named[0].enter);
        assert_eq!(renamed.named[0].leave, parsed.named[0].leave);

        apply(
            &store,
            local.path(),
            Edit::RemoveAction {
                name: "Inbox".into(),
                trigger: ActionTrigger::Enter,
                index: 0,
            },
        )
        .unwrap();
        apply(
            &store,
            local.path(),
            Edit::RemoveAction {
                name: "Inbox".into(),
                trigger: ActionTrigger::Leave,
                index: 0,
            },
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(store.file("tiling")).unwrap(),
            renamed_toml.replacen(url, "", 1).replacen(leave, "", 1)
        );

        apply(
            &store,
            local.path(),
            Edit::Remove {
                name: "Inbox".into(),
                target: Some("Code".into()),
            },
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(store.file("tiling")).unwrap(),
            initial
                .replace(
                    "[shortcuts.direct]\n\"Alt+1\" = 'workspace-switch Mail'\n\n",
                    ""
                )
                .replace(
                    &format!("# Mail workspace\n[[workspaces.named]]\n{mail}"),
                    ""
                )
        );
        let final_cfg = Config::parse(store.peek_namespace("desks").unwrap().as_ref()).unwrap();
        assert_eq!(final_cfg.named.len(), 1);
        assert_eq!(final_cfg.named[0].name, "Code");
        assert!(final_cfg.named[0].enter.is_empty());
        assert!(final_cfg.named[0].leave.is_empty());
    }

    #[test]
    fn a_paused_upgrade_shows_one_notice_instead_of_the_seeding_one() {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(root.path());
        let failed = Some("tiling.toml has a mistake.".to_owned());
        assert_eq!(
            seed_notice(&store, failed.clone(), true, false),
            (true, failed.clone())
        );
        assert_eq!(
            seed_notice(&store, failed.clone(), false, true),
            (true, None)
        );
        assert_eq!(seed_notice(&store, None, false, false), (false, None));
        crate::runtime::config::hold_upgrade(root.path(), Some("Paused.".into()));
        assert_eq!(
            seed_notice(&store, failed.clone(), true, false),
            (false, None)
        );
        assert_eq!(seed_notice(&store, failed, false, true), (false, None));
        crate::runtime::config::hold_upgrade(root.path(), None);
    }

    #[test]
    fn leader_keys_list_only_shortcut_triggers() {
        let leader = json!({"leaders": [
            {"name": "Main", "trigger": {"mode": "shortcut", "key": "Alt+Space"}},
            {"name": "Tap", "trigger": {"mode": "tap", "key": "MetaRight"}},
            {"name": "Unset", "trigger": {"mode": "shortcut", "key": ""}}
        ]});
        assert_eq!(
            leader_keys(Some(&leader)),
            [json!({"name": "Main", "key": "Alt+Space"})]
        );
        assert!(leader_keys(None).is_empty());
    }

    #[test]
    fn switch_workspace_validates_refreshes_and_switches_without_snapshot_disk_work() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct EmptyDesktop;

        impl crate::tiling::Desktop for EmptyDesktop {
            fn windows(&mut self) -> Result<Vec<crate::tiling::Observed>, String> {
                Ok(Vec::new())
            }

            fn apply(&mut self, _: &[crate::tiling::Move]) {}
        }

        let observations = Arc::new(AtomicUsize::new(0));
        let obs_count = observations.clone();
        let manager = super::super::Manager::with_config(
            move || {
                obs_count.fetch_add(1, Ordering::Relaxed);
                super::super::Observation {
                    supported: true,
                    permission: true,
                    focused: None,
                    displays: json!([
                        {
                            "id": "main",
                            "name": "Main",
                            "primary": true,
                            "workArea": {"x": 0, "y": 0, "width": 1440, "height": 900}
                        }
                    ]),
                }
            },
            || Ok(Config::legacy()),
            Box::new(EmptyDesktop),
        );
        manager.update(|state| {
            state.requested = true;
            true
        });
        let before_obs = observations.load(Ordering::Relaxed);

        assert_eq!(
            switch_workspace_on(&manager, "   ").unwrap_err(),
            "Choose a Workspace to switch to."
        );
        assert_eq!(observations.load(Ordering::Relaxed), before_obs);

        switch_workspace_on(&manager, "2").unwrap();
        assert_eq!(observations.load(Ordering::Relaxed), before_obs + 1);
        assert_eq!(manager.state.lock().unwrap().desks.focus().0, "2");
    }
}
