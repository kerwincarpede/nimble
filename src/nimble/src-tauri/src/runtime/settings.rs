use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::config::{self, ConfigError, ConfigStore};
use super::edits::apply_edits;
use crate::bar::bar_presets::{self, Catalogue};
use crate::bar::migrate::{replace_bar, up_to_date};

pub const SETTINGS: &str = "settings";

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SharedSettings {
    pub text_scale: Option<u8>,
    pub theme: Option<crate::appearance::Theme>,
    pub manage_nimble: Option<bool>,
    pub menu: Option<crate::leader::menu::MenuSettings>,
    pub hyper: Option<crate::leader::hyper::HyperConfig>,
    pub update_channel: Option<crate::update::UpdateChannel>,
    pub share_statistics: Option<bool>,
    pub start_at_login: Option<bool>,
    pub autosave: Option<bool>,
    pub highlight: Option<crate::highlight::HighlightSwitches>,
    pub bar: Option<crate::bar::settings::BarSettings>,
    pub ai_usage: Option<crate::bar::ai_usage::AiUsageSettings>,
    pub github: Option<crate::bar::github::GithubSettings>,
    pub keyboard: Option<String>,
    #[serde(rename = "workspaceDisplays", alias = "deskDisplays")]
    pub desk_displays:
        Option<std::collections::BTreeMap<String, crate::manager::preferred::PreferredDisplays>>,
    pub workspaces_only_when_connected: Option<Vec<String>>,
    pub known_displays: Option<std::collections::BTreeMap<String, String>>,
    pub identical_displays: Option<Vec<String>>,
    #[schemars(skip)]
    pub snippets: Option<crate::snippets::Library>,
}

const KEYS: [&str; 12] = [
    "textScale",
    "theme",
    "menu",
    "hyper",
    "updateChannel",
    "startAtLogin",
    "autosave",
    "highlight",
    "bar",
    "aiUsage",
    "keyboard",
    "deskDisplays",
];

pub fn check_settings(value: &Value) -> Result<(), String> {
    serde_json::from_value::<SharedSettings>(value.clone())
        .map(|_| ())
        .map_err(|e| format!("A setting is not valid: {e}"))
}

fn namespace(store: &ConfigStore) -> Map<String, Value> {
    match store.read_namespace(SETTINGS) {
        Ok(Some(Value::Object(fields))) => fields,
        _ => Map::new(),
    }
}

const BAR: &str = "bar";
const HIGHLIGHT: &str = crate::highlight::SETTING;

pub fn resolve(store: &ConfigStore, key: &str) -> Option<Value> {
    let mut settings = namespace(store);
    if key != BAR && key != HIGHLIGHT {
        return settings.remove(key);
    }
    let (bar, highlight) = up_to_date(
        settings.remove(BAR),
        settings.remove(HIGHLIGHT),
        &bar_presets::current(),
    );
    if key == BAR { bar } else { highlight }
}

fn write_look(settings: &mut Map<String, Value>, key: &str, value: Value, themes: &Catalogue) {
    let (mut bar, mut highlight) =
        up_to_date(settings.remove(BAR), settings.remove(HIGHLIGHT), themes);
    if key == BAR {
        bar = Some(replace_bar(bar, value));
    } else {
        bar = Some(replace_bar(None, bar.unwrap_or_else(|| Map::new().into())));
        highlight = Some(value);
    }
    let (bar, highlight) = up_to_date(bar, highlight, themes);
    for (key, value) in [(BAR, bar), (HIGHLIGHT, highlight)] {
        if let Some(value) = value {
            settings.insert(key.to_owned(), value);
        }
    }
}

pub(crate) fn settle_theme(
    store: &ConfigStore,
    pick: impl FnOnce(&Value) -> Option<String>,
) -> Result<Option<String>, ConfigError> {
    let Some(id) = namespace(store).get(BAR).and_then(pick) else {
        return Ok(None);
    };
    store
        .modify_namespace(SETTINGS, |current| {
            let bar = current
                .as_mut()
                .and_then(|settings| settings.get_mut(BAR))
                .and_then(Value::as_object_mut);
            let Some(bar) = bar else {
                return;
            };
            let theme = bar.entry("theme").or_insert_with(|| Map::new().into());
            let chosen = theme["id"].as_str().is_some_and(|id| !id.trim().is_empty());
            if !chosen {
                theme["id"] = id.into();
            }
        })
        .map(Some)
}

pub fn save(store: &ConfigStore, key: &str, value: Value) -> Result<String, ConfigError> {
    let themes = bar_presets::current();
    store.modify_namespace(SETTINGS, |current| {
        let mut settings = match current.take() {
            Some(Value::Object(fields)) => fields,
            _ => Map::new(),
        };
        if key == BAR || key == HIGHLIGHT {
            write_look(&mut settings, key, value, &themes);
        } else {
            settings.insert(key.to_owned(), value);
        }
        *current = Some(Value::Object(settings));
    })
}

pub(crate) fn change_bar(
    store: &ConfigStore,
    before: &Value,
    after: Value,
) -> Result<String, ConfigError> {
    let themes = bar_presets::current();
    store.modify_namespace(SETTINGS, |current| {
        let mut settings = match current.take() {
            Some(Value::Object(fields)) => fields,
            _ => Map::new(),
        };
        let (bar, highlight) = up_to_date(
            settings.get(BAR).cloned(),
            settings.get(HIGHLIGHT).cloned(),
            &themes,
        );
        let raw = bar.unwrap_or_else(|| Map::new().into());
        settings.insert(BAR.to_owned(), raw.clone());
        if let Some(highlight) = highlight {
            settings.insert(HIGHLIGHT.to_owned(), highlight);
        }
        write_look(
            &mut settings,
            BAR,
            apply_edits(&raw, before, after),
            &themes,
        );
        *current = Some(Value::Object(settings));
    })
}

const COMPUTERS_FILE: &str = "computers";
const COMPUTER_FILE: &str = "computer.json";
const MERGED: &str = "computers-merged-v1.json";

#[derive(Default, Serialize, Deserialize)]
struct Merged {
    #[serde(default)]
    folders: BTreeSet<String>,
}

#[derive(Deserialize)]
struct EarlierName {
    name: String,
}

fn earlier_name(app_config: &Path) -> String {
    std::fs::read(app_config.join(COMPUTER_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<EarlierName>(&bytes).ok())
        .map(|computer| computer.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            let host = gethostname::gethostname()
                .to_string_lossy()
                .trim()
                .to_owned();
            if host.is_empty() {
                "this-computer".into()
            } else {
                host
            }
        })
}

pub fn absorb_computers(
    store: &ConfigStore,
    app_config: &Path,
    data: &Path,
) -> Result<(), ConfigError> {
    let key = store.folder().display().to_string();
    let record = data.join(MERGED);
    let mut merged: Merged = std::fs::read(&record)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if merged.folders.contains(&key) {
        return Ok(());
    }
    let text = match std::fs::read_to_string(store.file(COMPUTERS_FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(ConfigError::Io(error.to_string())),
    };
    let earlier = text
        .parse::<toml::Table>()
        .map_err(|error| ConfigError::Invalid(format!("computers.toml is not valid: {error}")))?;
    let mut own = Map::new();
    if let Some(entry) = earlier
        .get(&earlier_name(app_config))
        .and_then(toml::Value::as_table)
    {
        for (field, value) in entry {
            let field = if field == "workspaceDisplays" {
                "deskDisplays"
            } else {
                field
            };
            if KEYS.contains(&field)
                && let Ok(value) = serde_json::to_value(value)
            {
                own.insert(field.to_owned(), value);
            }
        }
    }
    if !own.is_empty() {
        check_settings(&Value::Object(own.clone())).map_err(ConfigError::Invalid)?;
        store.modify_namespace(SETTINGS, |current| {
            let mut settings = match current.take() {
                Some(Value::Object(fields)) => fields,
                _ => Map::new(),
            };
            settings.extend(own);
            *current = Some(Value::Object(settings));
        })?;
    }
    merged.folders.insert(key);
    config::write_atomic(
        &record,
        &serde_json::to_vec(&merged).expect("the record serialises"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_setting_is_saved_to_settings_toml_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        assert_eq!(resolve(&store, "textScale"), None);
        save(&store, "textScale", json!(110)).unwrap();
        save(&store, "keyboard", json!("iso")).unwrap();
        assert_eq!(resolve(&store, "textScale"), Some(json!(110)));
        assert_eq!(resolve(&store, "keyboard"), Some(json!("iso")));
        assert!(!dir.path().join("computers.toml").exists());
    }

    #[test]
    fn a_broken_file_falls_back_to_its_last_good_copy() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        save(&store, "textScale", json!(110)).unwrap();
        std::fs::write(dir.path().join("settings.toml"), "textScale = ").unwrap();
        assert_eq!(resolve(&store, "textScale"), Some(json!(110)));
        std::fs::remove_file(dir.path().join("configuration.last-good.toml")).unwrap();
        assert_eq!(resolve(&store, "textScale"), None);
        assert!(save(&store, "keyboard", json!("ansi")).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("settings.toml")).unwrap(),
            "textScale = "
        );
    }

    #[test]
    fn saves_made_at_once_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let store = store.clone();
                std::thread::spawn(move || {
                    save(&store, &format!("k{i}"), json!(i)).unwrap();
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        for i in 0..8 {
            assert_eq!(resolve(&store, &format!("k{i}")), Some(json!(i)));
        }
    }

    #[test]
    fn settings_are_checked_by_type() {
        assert!(check_settings(&json!({"textScale": 110, "updateChannel": "edge"})).is_ok());
        assert!(check_settings(&json!({"hyper": 3})).is_err());
        assert!(check_settings(&json!({"theme": "dark"})).is_ok());
        assert!(check_settings(&json!({"theme": "neon"})).is_err());
        assert!(check_settings(&json!({"updateChannel": "nightly"})).is_err());
        assert!(check_settings(&json!({"shareStatistics": false})).is_ok());
        assert!(check_settings(&json!({"shareStatistics": "no"})).is_err());
        assert!(check_settings(&json!({"keyboard": "iso"})).is_ok());
        assert!(check_settings(&json!({"keyboard": 3})).is_err());
        assert!(check_settings(&json!({"deskDisplays": {"Code": "DELL"}})).is_ok());
        assert!(check_settings(&json!({"workspaceDisplays": {"Code": "DELL"}})).is_ok());
        assert!(check_settings(&json!({"workspaceDisplays": {"Code": ["DELL", "LG"]}})).is_ok());
        assert!(check_settings(&json!({"workspacesOnlyWhenConnected": ["code"]})).is_ok());
        assert!(check_settings(&json!({"workspacesOnlyWhenConnected": "code"})).is_err());
        assert!(check_settings(&json!({"deskDisplays": 1})).is_err());
        assert!(check_settings(&json!({"knownDisplays": {"H1": "HISENSE"}})).is_ok());
        assert!(check_settings(&json!({"knownDisplays": {"H1": 3}})).is_err());
        assert!(check_settings(&json!({"highlight": {"enabled": true, "mark": "aura"}})).is_ok());
        assert!(check_settings(&json!({"highlight": {"enabled": "on"}})).is_err());
        assert!(check_settings(&json!({"bar": {"theme": {"id": 3, "focus": 4}}})).is_ok());
    }

    const OLD_LOOK: &str = r##"
[settings]
textScale = 110

[settings.bar]
enabled = true

[settings.bar.theme]
focusOpacity = { ember = 40 }

[settings.bar.theme.palettes]
ember = "Garnet"
focus = "ember"

[settings.bar.displays.macbook]
name = "Built-in Retina Display"
preset = "ember"
shows = { ember = [{ id = "clock", enabled = true, zone = "start" }] }

[settings.highlight]
enabled = true
color = "accent"
width = 5
opacity = 100
presets = [{ name = "Mine", width = 7 }]
custom = { mark = "aura", width = 9 }
"##;

    fn written(store: &ConfigStore) -> Value {
        store.read_namespace(SETTINGS).unwrap().unwrap()
    }

    fn assert_the_look_is_in_its_new_form(settings: &Value) {
        assert_eq!(settings["textScale"], 110);
        assert_eq!(settings["bar"]["enabled"], true);
        assert_eq!(
            settings["bar"]["theme"],
            json!({
                "id": "ember",
                "palettes": { "ember": "Garnet" },
                "focus": {
                    "ember": { "opacity": 40, "width": 5 },
                    "monolith": { "width": 5 },
                    "halo": { "width": 5 },
                    "capsule": { "width": 5 },
                    "overdrive": { "width": 5 },
                    "orchid": { "width": 5 },
                    "folio": { "width": 5 },
                    "transit": { "width": 5 },
                    "tide": { "width": 5 }
                }
            })
        );
        assert_eq!(
            settings["bar"]["displays"]["macbook"],
            json!({
                "name": "Built-in Retina Display",
                "widgets": [{ "id": "clock", "enabled": true, "zone": "start" }]
            })
        );
        let highlight = settings["highlight"].as_object().unwrap();
        assert!(
            crate::highlight::look::LOOK_KEYS
                .iter()
                .all(|key| !highlight.contains_key(*key)),
            "{highlight:?}"
        );
        assert!(!highlight.contains_key("custom"));
        let names: Vec<_> = highlight["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|look| look["name"].clone())
            .collect();
        assert_eq!(names, ["Mine", "Custom look"]);
    }

    #[test]
    fn saving_either_half_of_an_old_look_rewrites_both_in_the_new_form_at_once() {
        for key in ["bar", "highlight"] {
            let dir = tempfile::tempdir().unwrap();
            let store = ConfigStore::new(dir.path()).upgraded();
            let file = dir.path().join("settings.toml");
            std::fs::write(&file, format!("version = 2\n{OLD_LOOK}")).unwrap();
            let shown = resolve(&store, key).unwrap();
            let other = if key == "bar" { "highlight" } else { "bar" };
            let before = resolve(&store, other).unwrap();
            assert!(
                std::fs::read_to_string(&file)
                    .unwrap()
                    .contains("focusOpacity"),
                "reading writes nothing"
            );
            save(&store, key, shown.clone()).unwrap();
            assert_the_look_is_in_its_new_form(&written(&store));
            assert_eq!(resolve(&store, key).unwrap(), shown);
            assert_eq!(resolve(&store, other).unwrap(), before);
            save(&store, key, shown).unwrap();
            assert_the_look_is_in_its_new_form(&written(&store));
        }
    }

    #[test]
    fn a_look_kept_in_an_included_file_is_rewritten_in_the_new_form() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        std::fs::write(
            dir.path().join("settings.toml"),
            "version = 2\ninclude = [\"look.toml\"]\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("look.toml"), OLD_LOOK).unwrap();
        let highlight = resolve(&store, "highlight").unwrap();
        save(&store, "highlight", highlight).unwrap();
        assert_the_look_is_in_its_new_form(&written(&store));
        let look = std::fs::read_to_string(dir.path().join("look.toml")).unwrap();
        assert!(!look.contains("focusOpacity"), "{look}");
    }

    #[test]
    fn a_new_user_who_turns_the_highlight_on_gets_the_theme_s_own_style() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        assert_eq!(resolve(&store, "bar"), None);
        assert_eq!(resolve(&store, "highlight"), None);
        save(&store, "highlight", json!({ "enabled": true })).unwrap();
        let bar = resolve(&store, "bar").unwrap();
        assert_eq!(bar, json!({ "theme": { "focus": {} } }));
        save(&store, "bar", json!({ "enabled": true })).unwrap();
        assert_eq!(
            resolve(&store, "bar").unwrap(),
            json!({ "enabled": true, "theme": { "focus": {} } })
        );
        let text = std::fs::read_to_string(dir.path().join("settings.toml")).unwrap();
        let again = ConfigStore::new(dir.path()).upgraded();
        assert_eq!(
            resolve(&again, "bar").unwrap()["theme"],
            json!({ "focus": {} }),
            "the empty table survives in the file: {text}"
        );
    }

    #[test]
    fn resetting_the_last_focus_change_gives_the_theme_its_own_look_back() {
        let dir = tempfile::tempdir().unwrap();
        save(
            &ConfigStore::new(dir.path()).upgraded(),
            "highlight",
            json!({ "enabled": true }),
        )
        .unwrap();
        for focus in [json!({ "ember": { "opacity": 40 } }), json!({})] {
            let bar = json!({ "enabled": true, "theme": { "id": "ember", "focus": focus } });
            save(&ConfigStore::new(dir.path()).upgraded(), "bar", bar).unwrap();
            let fresh = ConfigStore::new(dir.path()).upgraded();
            assert_eq!(resolve(&fresh, "bar").unwrap()["theme"]["focus"], focus);
            let highlight = resolve(&fresh, "highlight").unwrap();
            save(&fresh, "highlight", highlight).unwrap();
            assert_eq!(resolve(&fresh, "bar").unwrap()["theme"]["focus"], focus);
        }
    }

    #[test]
    fn settling_the_theme_replaces_an_id_that_names_nothing() {
        for theme in ["{ id = \"\" }", "{ id = 3 }"] {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("settings.toml");
            std::fs::write(
                file,
                format!("version = 2\n[settings.bar]\nenabled = true\ntheme = {theme}\n"),
            )
            .unwrap();
            let store = ConfigStore::new(dir.path()).upgraded();
            settle_theme(&store, |_| Some("ember".into())).unwrap();
            assert_eq!(written(&store)["bar"]["theme"]["id"], "ember", "{theme}");
        }
    }

    #[test]
    fn settling_the_theme_adds_only_its_id_and_only_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let root = std::fs::read(dir.path().join("settings.toml")).unwrap();
        assert!(
            settle_theme(&store, |_| Some("ember".into()))
                .unwrap()
                .is_none()
        );
        assert_eq!(
            std::fs::read(dir.path().join("settings.toml")).unwrap(),
            root
        );
        std::fs::write(
            dir.path().join("settings.toml"),
            format!("version = 2\n{OLD_LOOK}"),
        )
        .unwrap();
        let mut before = written(&store);
        assert!(settle_theme(&store, |_| None).unwrap().is_none());
        assert_eq!(written(&store), before);
        assert!(
            settle_theme(&store, |_| Some("monolith".into()))
                .unwrap()
                .is_some()
        );
        before["bar"]["theme"]["id"] = "monolith".into();
        assert_eq!(
            written(&store),
            before,
            "the old settings stay as they were"
        );
        settle_theme(&store, |_| Some("ember".into())).unwrap();
        assert_eq!(written(&store), before);
        assert_eq!(resolve(&store, "bar").unwrap()["theme"]["id"], "monolith");
    }

    #[test]
    fn this_computers_earlier_entry_moves_into_settings_once() {
        let config = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        std::fs::write(
            config.path().join(COMPUTER_FILE),
            r#"{"name": "Work laptop"}"#,
        )
        .unwrap();
        save(&store, "textScale", json!(100)).unwrap();
        save(&store, "theme", json!("dark")).unwrap();
        let old = "version = 1\n\n[\"Work laptop\"]\nkeyboard = \"iso\"\ntextScale = 120\nworkspaceDisplays = { Code = \"DELL\" }\nunknown = 1\n\n[Other]\nkeyboard = \"ansi\"\n";
        std::fs::write(dir.path().join("computers.toml"), old).unwrap();
        absorb_computers(&store, config.path(), data.path()).unwrap();
        assert_eq!(resolve(&store, "keyboard"), Some(json!("iso")));
        assert_eq!(resolve(&store, "textScale"), Some(json!(120)));
        assert_eq!(resolve(&store, "theme"), Some(json!("dark")));
        assert_eq!(
            resolve(&store, "deskDisplays"),
            Some(json!({"Code": "DELL"}))
        );
        assert_eq!(resolve(&store, "unknown"), None);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("computers.toml")).unwrap(),
            old
        );
        save(&store, "keyboard", json!("macbook")).unwrap();
        absorb_computers(&store, config.path(), data.path()).unwrap();
        assert_eq!(resolve(&store, "keyboard"), Some(json!("macbook")));
    }

    #[test]
    fn nothing_moves_without_an_earlier_file_or_entry() {
        let config = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let root = std::fs::read(dir.path().join("settings.toml")).unwrap();
        absorb_computers(&store, config.path(), data.path()).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join("settings.toml")).unwrap(),
            root
        );
        assert!(!data.path().join(MERGED).exists());
        std::fs::write(
            dir.path().join("computers.toml"),
            "version = 1\n\n[Other]\nkeyboard = \"ansi\"\n",
        )
        .unwrap();
        absorb_computers(&store, config.path(), data.path()).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join("settings.toml")).unwrap(),
            root
        );
        assert!(data.path().join(MERGED).exists());
    }

    #[test]
    fn a_broken_earlier_file_or_entry_is_reported_and_tried_again() {
        let config = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let root = std::fs::read(dir.path().join("settings.toml")).unwrap();
        std::fs::write(dir.path().join("computers.toml"), "broken = ").unwrap();
        assert!(absorb_computers(&store, config.path(), data.path()).is_err());
        let name = earlier_name(config.path());
        std::fs::write(
            dir.path().join("computers.toml"),
            format!("version = 1\n\n[\"{name}\"]\nkeyboard = 3\n"),
        )
        .unwrap();
        assert!(absorb_computers(&store, config.path(), data.path()).is_err());
        assert!(!data.path().join(MERGED).exists());
        assert_eq!(
            std::fs::read(dir.path().join("settings.toml")).unwrap(),
            root
        );
    }

    #[test]
    fn an_unnamed_computer_uses_its_host_name() {
        let config = tempfile::tempdir().unwrap();
        assert!(!earlier_name(config.path()).is_empty());
        std::fs::write(config.path().join(COMPUTER_FILE), r#"{"name": " "}"#).unwrap();
        assert!(!earlier_name(config.path()).trim().is_empty());
    }
}
