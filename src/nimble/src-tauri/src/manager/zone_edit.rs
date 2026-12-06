use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::runtime::config::ConfigError;
use crate::tiling::TilingConfig;
use crate::tiling::zones::{ZoneLayout, ZoneSettings, preset};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ZoneCommit {
    layouts: Vec<LayoutChange>,
    levels: Vec<LevelChange>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutChange {
    id: String,
    value: Option<ZoneLayout>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LevelChange {
    workspace: Option<String>,
    display: Option<String>,
    display_rule_name: Option<String>,
    settings: ZoneSettings,
}

fn table(value: &mut Value) -> Result<&mut serde_json::Map<String, Value>, ConfigError> {
    value
        .as_object_mut()
        .ok_or_else(|| ConfigError::Invalid("Expected a table in tiling.toml.".into()))
}

fn list<'a>(value: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, ConfigError> {
    table(value)?
        .entry(key)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| ConfigError::Invalid(format!("Expected a list for {key} in tiling.toml.")))
}

fn assign(value: &mut Value, settings: &ZoneSettings) -> Result<(), ConfigError> {
    let table = table(value)?;
    for (key, value) in [
        ("layout", json!(settings.layout)),
        ("zoneLayout", json!(settings.zone_layout)),
    ] {
        if value.is_null() {
            table.remove(key);
        } else {
            table.insert(key.into(), value);
        }
    }
    Ok(())
}

fn display_rule(tiling: &mut Value, id: &str, level: &LevelChange) -> Result<(), ConfigError> {
    let displays = list(tiling, "displays")?;
    let index = displays
        .iter()
        .position(|rule| rule["id"] == id)
        .or_else(|| {
            level.display_rule_name.as_deref().and_then(|name| {
                displays
                    .iter()
                    .position(|rule| rule["id"].is_null() && rule["name"] == name)
            })
        });
    let empty = level.settings == ZoneSettings::default();
    if let Some(index) = index {
        let rule = &mut displays[index];
        assign(rule, &level.settings)?;
        if table(rule)?.keys().all(|key| key == "id" || key == "name") {
            displays.remove(index);
        }
    } else if !empty {
        let mut rule = level
            .display_rule_name
            .as_ref()
            .map_or_else(|| json!({"id": id}), |name| json!({"name": name}));
        assign(&mut rule, &level.settings)?;
        displays.push(rule);
    }
    if displays.is_empty() {
        table(tiling)?.remove("displays");
    }
    Ok(())
}

fn workspace_rule(desks: &mut Value, name: &str, level: &LevelChange) -> Result<(), ConfigError> {
    let workspace = list(desks, "named")?
        .iter_mut()
        .find(|row| row["name"] == name)
        .ok_or_else(|| ConfigError::Invalid("This Workspace no longer exists.".into()))?;
    let Some(display) = &level.display else {
        return assign(workspace, &level.settings);
    };
    let rows = table(workspace)?
        .entry("displayLayouts")
        .or_insert_with(|| json!({}));
    let rows = table(rows)?;
    if level.settings == ZoneSettings::default() {
        rows.remove(display);
    } else {
        rows.insert(display.clone(), json!(level.settings));
    }
    if rows.is_empty() {
        table(workspace)?.remove("displayLayouts");
    }
    Ok(())
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 512 && !id.chars().any(char::is_control)
}

impl ZoneCommit {
    pub(super) fn apply(
        &self,
        namespaces: &mut BTreeMap<String, Value>,
    ) -> Result<(), ConfigError> {
        let mut layout_ids = BTreeSet::new();
        let tiling = namespaces
            .entry("tiling".into())
            .or_insert_with(|| json!({}));
        if !self.layouts.is_empty() {
            let layouts = list(tiling, "zoneLayouts")?;
            for change in &self.layouts {
                if !valid_id(&change.id)
                    || !layout_ids.insert(&change.id)
                    || preset(&change.id).is_some()
                    || change
                        .value
                        .as_ref()
                        .is_some_and(|value| value.id != change.id)
                {
                    return Err(ConfigError::Invalid(
                        "Choose a valid saved zone layout.".into(),
                    ));
                }
                let existing = layouts.iter().position(|value| value["id"] == change.id);
                match (existing, &change.value) {
                    (Some(index), Some(value)) => layouts[index] = json!(value),
                    (None, Some(value)) => layouts.push(json!(value)),
                    (Some(index), None) => {
                        layouts.remove(index);
                    }
                    (None, None) => {}
                }
            }
            if layouts.is_empty() {
                table(tiling)?.remove("zoneLayouts");
            }
        }

        let mut levels = BTreeSet::new();
        for level in &self.levels {
            if !levels.insert((&level.workspace, &level.display))
                || level.display.as_deref().is_some_and(|id| !valid_id(id))
                || level
                    .settings
                    .zone_layout
                    .as_deref()
                    .is_some_and(|id| !valid_id(id))
            {
                return Err(ConfigError::Invalid(
                    "Choose a valid level for these zones.".into(),
                ));
            }
            if level.workspace.is_none() {
                if let Some(id) = &level.display {
                    display_rule(tiling, id, level)?;
                } else {
                    assign(tiling, &level.settings)?;
                }
            }
        }
        TilingConfig::from_namespace(Some(tiling)).map_err(ConfigError::Invalid)?;

        let desks = namespaces
            .entry("desks".into())
            .or_insert_with(|| json!({}));
        for level in &self.levels {
            if let Some(name) = &level.workspace {
                workspace_rule(desks, name, level)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager::desk_config::Config;

    #[test]
    fn updating_and_clearing_levels_preserves_other_settings() {
        let mut namespaces = BTreeMap::from([
            (
                "tiling".into(),
                json!({"layout":"accordion","displays":[{"name":"Desk","outer":{"top":12}}]}),
            ),
            (
                "desks".into(),
                json!({"named":[{"name":"Docs","layout":"tiles"}]}),
            ),
        ]);
        let change: ZoneCommit = serde_json::from_value(json!({
            "layouts": [],
            "levels": [
                {"display":"H-1","displayRuleName":"Desk","settings":{"zoneLayout":"thirds"}},
                {"workspace":"Docs","display":"H-1","settings":{"layout":"zones","zoneLayout":"halves"}}
            ],
        })).unwrap();
        change.apply(&mut namespaces).unwrap();
        let config = Config::parse(namespaces.get("desks")).unwrap();
        assert_eq!(
            config.named[0].display_layouts["H-1"]
                .zone_layout
                .as_deref(),
            Some("halves")
        );
        assert_eq!(namespaces["tiling"]["displays"][0]["outer"]["top"], 12);
        assert_eq!(namespaces["tiling"]["displays"][0]["zoneLayout"], "thirds");
        let clear: ZoneCommit = serde_json::from_value(json!({
            "layouts": [],
            "levels": [{"workspace":"Docs","display":"H-1","settings":{}}]
        }))
        .unwrap();
        clear.apply(&mut namespaces).unwrap();
        assert!(
            namespaces["desks"]["named"][0]
                .get("displayLayouts")
                .is_none()
        );
        assert_eq!(namespaces["desks"]["named"][0]["layout"], "tiles");
        assert_eq!(namespaces["tiling"]["layout"], "accordion");
    }
}
