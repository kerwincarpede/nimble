use serde::Deserialize;
use serde_json::{Value, json};

use super::rules::{
    AppPlacementRule, AppRule, Manage, NewWindows, TilingConfig, WindowKind, WindowRule, same_name,
};

pub const MAX_IDS: usize = 16;
const MAX_TEXT: usize = 512;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleChange {
    #[serde(default)]
    pub label: Option<String>,
    pub apps: Vec<AppRule>,
    pub rule: AppPlacementRule,
    #[serde(default)]
    pub remove: Vec<AppRule>,
    /// Text a matching window's title contains, in any case.
    #[serde(default)]
    pub title: Option<String>,
    /// A Rust regex a matching window's title matches.
    #[serde(default)]
    pub title_regex: Option<String>,
    #[serde(default)]
    pub kind: Option<WindowKind>,
    /// The Workspace ID new matching windows go to.
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub windows: Option<NewWindows>,
    /// Percent of the display.
    #[serde(default)]
    pub width: Option<u8>,
    #[serde(default)]
    pub height: Option<u8>,
    /// Points on macOS, pixels elsewhere.
    #[serde(default)]
    pub min_width: Option<u32>,
    #[serde(default)]
    pub min_height: Option<u32>,
}

fn checked_text(value: &str) -> Result<(), String> {
    if value.chars().count() > MAX_TEXT || value.chars().any(char::is_control) {
        return Err(format!(
            "Use at most {MAX_TEXT} characters without control characters for an app ID or name."
        ));
    }
    Ok(())
}

fn identity(rule: &AppRule) -> AppRule {
    let trim = |value: &Option<String>| value.as_deref().map(|value| value.trim().to_owned());
    AppRule {
        platform: rule.platform,
        bundle_id: trim(&rule.bundle_id),
        app_name: trim(&rule.app_name),
        exe: trim(&rule.exe),
        aumid: trim(&rule.aumid),
        desktop_id: trim(&rule.desktop_id),
        wm_class: trim(&rule.wm_class),
        label: None,
    }
}

fn same_identity(left: &AppRule, right: &AppRule) -> bool {
    let (left, right) = (identity(left), identity(right));
    let exact = |a: &Option<String>, b: &Option<String>| a == b;
    let folded = |a: &Option<String>, b: &Option<String>| match (a, b) {
        (Some(a), Some(b)) => same_name(a, b),
        (None, None) => true,
        _ => false,
    };
    left.effective_platform().is_some()
        && left.effective_platform() == right.effective_platform()
        && exact(&left.bundle_id, &right.bundle_id)
        && folded(&left.app_name, &right.app_name)
        && folded(&left.exe, &right.exe)
        && exact(&left.aumid, &right.aumid)
        && exact(&left.desktop_id, &right.desktop_id)
        && exact(&left.wm_class, &right.wm_class)
}

/// A new rule's `title` and `titleRegex`.
type TitleMatch = (Option<String>, Option<String>);

struct Checked {
    label: Option<String>,
    apps: Vec<AppRule>,
    remove: Vec<AppRule>,
}

impl RuleChange {
    fn checked(&self) -> Result<Checked, String> {
        if self.apps.is_empty() && self.remove.is_empty() {
            return Err("Choose an app for the rule.".into());
        }
        if self.apps.len() + self.remove.len() > MAX_IDS {
            return Err(format!("One app's rule can cover at most {MAX_IDS} IDs."));
        }
        let label = match self.label.as_deref().map(str::trim) {
            Some("") | None => None,
            Some(label) => {
                checked_text(label)?;
                Some(label.to_owned())
            }
        };
        let check = |rules: &[AppRule]| {
            rules
                .iter()
                .map(|rule| {
                    let rule = identity(rule);
                    rule.validate()?;
                    for value in [
                        &rule.bundle_id,
                        &rule.app_name,
                        &rule.exe,
                        &rule.aumid,
                        &rule.desktop_id,
                        &rule.wm_class,
                    ]
                    .into_iter()
                    .flatten()
                    {
                        checked_text(value)?;
                    }
                    Ok(rule)
                })
                .collect::<Result<Vec<_>, String>>()
        };
        Ok(Checked {
            label,
            apps: check(&self.apps)?,
            remove: check(&self.remove)?,
        })
    }

    /// The title and kind the new rule matches, if it names any.
    fn window_match(&self) -> Result<Option<TitleMatch>, String> {
        let text = |value: &Option<String>| -> Result<Option<String>, String> {
            match value.as_deref().map(str::trim) {
                Some("") | None => Ok(None),
                Some(value) => {
                    if value.chars().count() > MAX_TEXT || value.chars().any(char::is_control) {
                        return Err(format!(
                            "Use at most {MAX_TEXT} characters without control characters for a window title."
                        ));
                    }
                    Ok(Some(value.to_owned()))
                }
            }
        };
        let (title, title_regex) = (text(&self.title)?, text(&self.title_regex)?);
        Ok(
            (title.is_some() || title_regex.is_some() || self.kind.is_some() || self.places())
                .then_some((title, title_regex)),
        )
    }

    /// Whether the rule sends or sizes windows, which only `[[rules]]` can.
    fn places(&self) -> bool {
        self.workspace
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty())
            || self.width.is_some()
            || self.height.is_some()
            || self.min_width.is_some()
            || self.min_height.is_some()
    }

    /// Adds a rule that matches a window title or kind as well as the apps.
    /// Older rules for the same apps stay as they are.
    fn apply_window_rule(
        &self,
        namespace: Option<Value>,
        label: Option<String>,
        apps: Vec<AppRule>,
        (title, title_regex): TitleMatch,
    ) -> Result<Value, String> {
        let manage = match self.rule {
            AppPlacementRule::UseWorkspaceLayout => Manage::Tile,
            AppPlacementRule::FloatOnWorkspace => Manage::Float,
            AppPlacementRule::ExcludeFromManagement => Manage::Exclude,
        };
        if manage == Manage::Exclude && self.places() {
            return Err(
                "Nimble never moves or sizes an excluded window. Clear its Workspace and sizes, or choose another rule."
                    .into(),
            );
        }
        let mut namespace = namespace.unwrap_or_else(|| json!({}));
        let fields = namespace
            .as_object_mut()
            .ok_or("The tiling settings are not a table.")?;
        if title.is_none() && title_regex.is_none() && self.kind.is_none() {
            remove_older_app_rules(fields, &apps)?;
        }
        let list = fields
            .entry("rules")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("[[rules]] is not a list of rules.")?;
        for app in apps {
            let mut rule = WindowRule::new(
                AppRule {
                    label: label.clone(),
                    ..app
                },
                manage,
            );
            rule.title.clone_from(&title);
            rule.title_regex.clone_from(&title_regex);
            rule.kind = self.kind;
            rule.workspace = self
                .workspace
                .as_deref()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            rule.windows = self.windows.filter(|_| rule.workspace.is_some());
            rule.width = self.width;
            rule.height = self.height;
            rule.min_width = self.min_width;
            rule.min_height = self.min_height;
            let rule = rule.prepare()?;
            let entry = json!(rule);
            let mut replaced = false;
            list.retain_mut(|old| {
                let matches_the_same =
                    serde_json::from_value::<WindowRule>(old.clone()).is_ok_and(|old| {
                        same_identity(&old.app, &rule.app)
                            && old.title == rule.title
                            && old.title_regex == rule.title_regex
                            && old.kind == rule.kind
                    });
                if !matches_the_same {
                    return true;
                }
                let first = !replaced;
                if first {
                    old.clone_from(&entry);
                    replaced = true;
                }
                first
            });
            if !replaced {
                list.push(entry);
            }
        }
        TilingConfig::from_namespace(Some(&namespace)).map_err(|error| {
            format!("{error} Fix the configuration in your editor, then change the rule.")
        })?;
        Ok(namespace)
    }

    pub fn apply(&self, namespace: Option<Value>) -> Result<Value, String> {
        if let Some(window) = self.window_match()? {
            let Checked { label, apps, .. } = self.checked()?;
            if apps.is_empty() {
                return Err("Choose an app for the rule.".into());
            }
            return self.apply_window_rule(namespace, label, apps, window);
        }
        let Checked {
            label,
            apps,
            remove,
        } = self.checked()?;
        let mut namespace = namespace.unwrap_or_else(|| json!({}));
        let fields = namespace
            .as_object_mut()
            .ok_or("The tiling settings are not a table.")?;
        let target = match self.rule {
            AppPlacementRule::UseWorkspaceLayout => None,
            AppPlacementRule::FloatOnWorkspace => Some("float"),
            AppPlacementRule::ExcludeFromManagement => Some("exclude"),
        };
        // Old `[[float]]` and `[[exclude]]` entries for these apps move into
        // `[[rules]]`; rules that match a title or kind are left alone.
        let mut kept = vec![false; apps.len()];
        let mut moved: Vec<Option<Value>> = vec![None; apps.len()];
        for table in ["float", "exclude", "rules"] {
            let Some(list) = fields.get_mut(table) else {
                continue;
            };
            let list = list
                .as_array_mut()
                .ok_or_else(|| format!("[[{table}]] is not a list of rules."))?;
            list.retain_mut(|entry| {
                let Some(fields) = entry.as_object() else {
                    return true;
                };
                let places =
                    table == "rules" && PLACEMENT_KEYS.iter().any(|key| fields.contains_key(*key));
                let manage = if table == "rules" {
                    if ["title", "titleRegex", "kind"]
                        .iter()
                        .any(|key| fields.contains_key(*key))
                    {
                        return true;
                    }
                    match fields.get("manage").and_then(Value::as_str) {
                        Some(manage @ ("float" | "exclude" | "tile")) => Some(manage),
                        // A value this page doesn't know is left as written.
                        _ => return true,
                    }
                } else {
                    Some(table)
                };
                let Ok(rule) = serde_json::from_value::<AppRule>(entry.clone()) else {
                    return true;
                };
                let keep_placing = |entry: &mut Value, manage: Option<&str>| {
                    if let Some(entry) = entry.as_object_mut() {
                        entry.insert("manage".into(), json!(manage.unwrap_or("tile")));
                    }
                    true
                };
                if remove.iter().any(|gone| same_identity(gone, &rule)) {
                    return places && keep_placing(entry, None);
                }
                let Some(index) = apps.iter().position(|app| same_identity(app, &rule)) else {
                    return true;
                };
                if places {
                    if !kept[index] && target.is_some() {
                        kept[index] = true;
                        if let (Some(label), Some(entry)) = (&label, entry.as_object_mut()) {
                            entry.insert("label".into(), json!(label));
                        }
                    }
                    return keep_placing(entry, target);
                }
                if table != "rules" {
                    if manage == target && moved[index].is_none() {
                        moved[index] = Some(entry.clone());
                    }
                    return false;
                }
                let (Some(target), false) = (target, kept[index]) else {
                    return false;
                };
                kept[index] = true;
                if let (Some(label), Some(entry)) = (&label, entry.as_object_mut()) {
                    entry.insert("label".into(), json!(label));
                }
                keep_placing(entry, Some(target))
            });
            if list.is_empty() {
                fields.remove(table);
            }
        }
        if let Some(manage) = target {
            let added: Vec<Value> = apps
                .iter()
                .zip(&kept)
                .zip(moved)
                .filter(|((_, kept), _)| !**kept)
                .map(|((app, _), moved)| {
                    let mut rule = moved.unwrap_or_else(|| json!(app));
                    if let Some(rule) = rule.as_object_mut() {
                        if let Some(label) = &label {
                            rule.insert("label".into(), json!(label));
                        }
                        rule.insert("manage".into(), json!(manage));
                    }
                    rule
                })
                .collect();
            if !added.is_empty() {
                fields
                    .entry("rules")
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .expect("the table was checked or just made")
                    .extend(added);
            }
        }
        TilingConfig::from_namespace(Some(&namespace)).map_err(|error| {
            format!("{error} Fix the configuration in your editor, then change the rule.")
        })?;
        Ok(namespace)
    }
}

fn remove_older_app_rules(
    fields: &mut serde_json::Map<String, Value>,
    apps: &[AppRule],
) -> Result<(), String> {
    for table in ["float", "exclude"] {
        let Some(list) = fields.get_mut(table) else {
            continue;
        };
        let list = list
            .as_array_mut()
            .ok_or_else(|| format!("[[{table}]] is not a list of rules."))?;
        list.retain(|entry| {
            serde_json::from_value::<AppRule>(entry.clone())
                .map_or(true, |old| !apps.iter().any(|app| same_identity(app, &old)))
        });
        if list.is_empty() {
            fields.remove(table);
        }
    }
    Ok(())
}

/// The `[[rules]]` keys that place a window, which the page keeps when it
/// changes the rule's `manage`.
const PLACEMENT_KEYS: [&str; 6] = [
    "workspace",
    "windows",
    "width",
    "height",
    "minWidth",
    "minHeight",
];

/// Switches **Return reopened apps to their Workspace**: `returnReopenedApps`
/// under `[tiling]`, left out while it is on, as it is by default.
pub fn switch_return_reopened_apps(namespace: Option<Value>, on: bool) -> Result<Value, String> {
    let mut namespace = namespace.unwrap_or_else(|| json!({}));
    let fields = namespace
        .as_object_mut()
        .ok_or("The tiling settings are not a table.")?;
    if on {
        fields.remove("returnReopenedApps");
    } else {
        fields.insert("returnReopenedApps".into(), Value::Bool(false));
    }
    super::rules::TilingConfig::from_namespace(Some(&namespace)).map_err(|error| {
        format!("{error} Fix the configuration in your editor, then change the switch.")
    })?;
    Ok(namespace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::action::Platform;

    #[test]
    fn return_reopened_apps_is_saved_only_while_it_is_off() {
        let off = switch_return_reopened_apps(Some(json!({"inner": 4})), false).unwrap();
        assert_eq!(off, json!({"inner": 4, "returnReopenedApps": false}));
        let on = switch_return_reopened_apps(Some(off), true).unwrap();
        assert_eq!(on, json!({"inner": 4}));
    }

    fn bundle(id: &str) -> AppRule {
        AppRule {
            bundle_id: Some(id.into()),
            ..AppRule::default()
        }
    }

    fn change(label: &str, apps: Vec<AppRule>, rule: AppPlacementRule) -> RuleChange {
        RuleChange {
            label: Some(label.into()),
            apps,
            rule,
            remove: Vec::new(),
            title: None,
            title_regex: None,
            kind: None,
            workspace: None,
            windows: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
        }
    }

    use AppPlacementRule::{ExcludeFromManagement, FloatOnWorkspace, UseWorkspaceLayout};

    #[test]
    fn changing_an_apps_rule_keeps_where_it_sends_and_sizes_windows() {
        let namespace = json!({"rules": [
            {"appName": "Slack", "manage": "tile", "workspace": "chat", "minWidth": 600}
        ]});
        let slack = AppRule {
            app_name: Some("Slack".into()),
            ..AppRule::default()
        };
        let floated = change("Slack", vec![slack.clone()], FloatOnWorkspace)
            .apply(Some(namespace))
            .unwrap();
        assert_eq!(
            floated,
            json!({"rules": [{
                "appName": "Slack",
                "label": "Slack",
                "manage": "float",
                "workspace": "chat",
                "minWidth": 600,
            }]})
        );
        let tiled = change("Slack", vec![slack.clone()], UseWorkspaceLayout)
            .apply(Some(floated))
            .unwrap();
        assert_eq!(tiled["rules"][0]["manage"], "tile");
        assert_eq!(tiled["rules"][0]["workspace"], "chat");
        let mut removing = change("Other", Vec::new(), UseWorkspaceLayout);
        removing.remove = vec![slack];
        let removed = removing.apply(Some(tiled)).unwrap_or_default();
        assert_eq!(removed["rules"][0]["workspace"], "chat");
    }

    #[test]
    fn a_rule_that_sends_and_sizes_windows_is_saved_with_those_keys() {
        let mut rule = change(
            "Slack",
            vec![bundle("com.tinyspeck.slackmacgap")],
            FloatOnWorkspace,
        );
        rule.workspace = Some(" chat ".into());
        rule.windows = Some(NewWindows::First);
        rule.width = Some(60);
        rule.height = Some(70);
        rule.min_width = Some(600);
        rule.min_height = Some(400);
        assert_eq!(
            rule.apply(None).unwrap(),
            json!({"rules": [{
                "bundleId": "com.tinyspeck.slackmacgap",
                "label": "Slack",
                "manage": "float",
                "workspace": "chat",
                "windows": "first",
                "width": 60,
                "height": 70,
                "minWidth": 600,
                "minHeight": 400,
            }]})
        );
        rule.workspace = None;
        rule.width = Some(5);
        assert!(rule.apply(None).is_err(), "a width under 10% is refused");
    }

    #[test]
    fn a_title_and_kind_rule_is_added_beside_the_app_s_other_rules() {
        let namespace = json!({"float": [{"bundleId": "com.example.browser"}]});
        let mut rule = change(
            "Browser",
            vec![bundle("com.example.browser")],
            FloatOnWorkspace,
        );
        rule.title_regex = Some(" ^Picture ".into());
        rule.kind = Some(WindowKind::Dialog);
        let saved = rule.apply(Some(namespace)).unwrap();
        assert_eq!(
            saved,
            json!({
                "float": [{"bundleId": "com.example.browser"}],
                "rules": [{
                    "bundleId": "com.example.browser",
                    "label": "Browser",
                    "titleRegex": "^Picture",
                    "kind": "dialog",
                    "manage": "float",
                }],
            })
        );
        assert_eq!(
            rule.apply(Some(saved.clone())).unwrap(),
            saved,
            "saved once"
        );
    }

    #[test]
    fn a_new_rule_for_the_same_windows_replaces_the_old_one() {
        let slack = bundle("com.tinyspeck.slackmacgap");
        let mut rule = change("Slack", vec![slack.clone()], UseWorkspaceLayout);
        rule.workspace = Some("chat".into());
        let mut saved = rule.apply(None).unwrap();
        let mut titled = change("Slack", vec![slack.clone()], UseWorkspaceLayout);
        titled.title = Some("Huddle".into());
        titled.workspace = Some("calls".into());
        saved = titled.apply(Some(saved)).unwrap();
        rule.workspace = Some("mail".into());
        saved = rule.apply(Some(saved)).unwrap();
        let sent: Vec<_> = saved["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| (rule["title"].as_str(), rule["workspace"].as_str()))
            .collect();
        assert_eq!(
            sent,
            [(None, Some("mail")), (Some("Huddle"), Some("calls"))]
        );
    }

    #[test]
    fn a_placing_rule_for_a_whole_app_replaces_its_older_float_and_exclude_rules() {
        let chat = "com.tinyspeck.slackmacgap";
        let older = json!({
            "float": [{"bundleId": "com.example.other"}],
            "exclude": [{"bundleId": chat}],
        });
        let mut rule = change("Slack", vec![bundle(chat)], FloatOnWorkspace);
        rule.workspace = Some("chat".into());
        let saved = rule.apply(Some(older.clone())).unwrap();
        assert_eq!(saved["float"], older["float"]);
        assert!(saved.get("exclude").is_none());
        let config = TilingConfig::from_namespace(Some(&saved)).unwrap();
        assert!(config.floats(Some(chat), "Slack"));

        rule.title = Some("Huddle".into());
        let titled = rule.apply(Some(older.clone())).unwrap();
        assert_eq!(titled["exclude"], older["exclude"]);
    }

    #[test]
    fn a_bad_title_pattern_is_refused() {
        let mut rule = change(
            "Browser",
            vec![bundle("com.example.browser")],
            FloatOnWorkspace,
        );
        rule.title_regex = Some("([".into());
        let error = rule.apply(None).unwrap_err();
        assert!(
            error.starts_with("`titleRegex` is not a valid pattern"),
            "{error}"
        );
        let mut rule = change("Browser", Vec::new(), FloatOnWorkspace);
        rule.title = Some("Settings".into());
        assert_eq!(rule.apply(None).unwrap_err(), "Choose an app for the rule.");
    }

    #[test]
    fn adds_both_ids_of_one_app_under_one_label() {
        let grabit = change(
            "Grab-it",
            vec![bundle("com.grabit.app"), bundle("com.grabit.helper")],
            ExcludeFromManagement,
        );
        let saved = grabit.apply(None).unwrap();
        assert_eq!(
            saved,
            json!({"rules": [
                {"bundleId": "com.grabit.app", "label": "Grab-it", "manage": "exclude"},
                {"bundleId": "com.grabit.helper", "label": "Grab-it", "manage": "exclude"},
            ]})
        );
        let config = TilingConfig::from_namespace(Some(&saved)).unwrap();
        assert!(config.excludes_macos(Some("com.grabit.helper"), "Grab-it Helper"));
        assert!(!config.excludes_macos(Some("com.other"), "Grab-it"));
    }

    #[test]
    fn a_rule_that_changes_mode_keeps_its_place_and_comments() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.toml");
        let text = "version = 2\n\n# Chat floats\n[[tiling.rules]]\nbundleId = \"com.chat\" # work\nlabel = \"Chat\"\nmanage = \"float\" # for now\n\n# Notes\n[[tiling.rules]]\nbundleId = \"com.notes\"\nlabel = \"Notes\"\nmanage = \"float\"\n";
        std::fs::write(&file, text).unwrap();
        let store = crate::runtime::config::ConfigStore::new(folder.path());
        let edit = change(
            "Chat",
            vec![bundle("com.chat")],
            AppPlacementRule::ExcludeFromManagement,
        );
        let edited = edit.apply(store.read_namespace("tiling").unwrap()).unwrap();
        store
            .save_namespace("tiling", edited, &store.current_revision().unwrap())
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            text.replacen("\"float\"", "\"exclude\"", 1)
        );
    }

    #[test]
    fn moving_a_float_to_exclude_moves_it_to_rules_and_keeps_the_others_in_place() {
        let before = json!({
            "inner": 6,
            "float": [
                {"bundleId": "com.apple.systempreferences"},
                {"bundleId": "com.jetbrains.rider", "label": "Rider"},
                {"appName": "Calculator"},
            ],
            "exclude": [{"bundleId": "com.bentobox.app"}],
        });
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            ExcludeFromManagement,
        )
        .apply(Some(before))
        .unwrap();
        assert_eq!(
            saved,
            json!({
                "inner": 6,
                "float": [
                    {"bundleId": "com.apple.systempreferences"},
                    {"appName": "Calculator"},
                ],
                "exclude": [{"bundleId": "com.bentobox.app"}],
                "rules": [
                    {"bundleId": "com.jetbrains.rider", "label": "Rider", "manage": "exclude"},
                ],
            })
        );
    }

    #[test]
    fn use_workspace_layout_removes_the_rule_and_an_empty_table() {
        let before = json!({"float": [{"bundleId": " com.jetbrains.rider "}, {"bundleId": "com.jetbrains.rider"}]});
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            UseWorkspaceLayout,
        )
        .apply(Some(before))
        .unwrap();
        assert_eq!(saved, json!({}));
    }

    #[test]
    fn a_rule_that_already_exists_is_kept_once_and_relabelled() {
        let before = json!({"float": [
            {"bundleId": "com.jetbrains.rider", "platform": "macos"},
            {"bundleId": "com.jetbrains.rider"},
        ]});
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            FloatOnWorkspace,
        )
        .apply(Some(before))
        .unwrap();
        assert_eq!(
            saved,
            json!({"rules": [{"bundleId": "com.jetbrains.rider", "platform": "macos", "label": "Rider", "manage": "float"}]})
        );
    }

    #[test]
    fn removes_one_id_of_an_app_and_leaves_other_platforms_alone() {
        let before = json!({"exclude": [
            {"bundleId": "com.grabit.app", "label": "Grab-it"},
            {"bundleId": "com.grabit.helper", "label": "Grab-it"},
            {"exe": "grabit.exe", "label": "Grab-it"},
        ]});
        let saved = RuleChange {
            label: Some("Grab-it".into()),
            apps: vec![bundle("com.grabit.app")],
            rule: ExcludeFromManagement,
            title: None,
            title_regex: None,
            kind: None,
            workspace: None,
            windows: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            remove: vec![bundle("com.grabit.helper")],
        }
        .apply(Some(before))
        .unwrap();
        assert_eq!(
            saved,
            json!({
                "exclude": [{"exe": "grabit.exe", "label": "Grab-it"}],
                "rules": [{"bundleId": "com.grabit.app", "label": "Grab-it", "manage": "exclude"}],
            })
        );
    }

    #[test]
    fn matches_names_and_executables_without_regard_to_case() {
        let before = json!({"float": [{"appName": "calculator"}], "exclude": [{"exe": "C:\\Tools\\GRAB.EXE"}]});
        let name = AppRule {
            app_name: Some("Calculator".into()),
            ..AppRule::default()
        };
        let exe = AppRule {
            exe: Some("c:\\tools\\grab.exe".into()),
            ..AppRule::default()
        };
        let saved = change("Calculator", vec![name], UseWorkspaceLayout)
            .apply(Some(before))
            .unwrap();
        let saved = change("Grab", vec![exe], UseWorkspaceLayout)
            .apply(Some(saved))
            .unwrap();
        assert_eq!(saved, json!({}));
    }

    #[test]
    fn keeps_rules_it_cannot_read_and_rules_for_other_apps() {
        let before = json!({"exclude": [{"bundleId": ""}, {"bundleId": "a", "exe": "b.exe"}, {"wmClass": "Rider"}]});
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            UseWorkspaceLayout,
        )
        .apply(Some(before.clone()))
        .unwrap();
        assert_eq!(saved, before);
    }

    #[test]
    fn refuses_bad_requests() {
        let refuse = |change: RuleChange| change.apply(None).unwrap_err();
        assert_eq!(
            refuse(change("A", vec![], FloatOnWorkspace)),
            "Choose an app for the rule."
        );
        assert_eq!(
            refuse(change("A", vec![bundle("  ")], FloatOnWorkspace)),
            "An app rule identity cannot be empty."
        );
        let mixed = AppRule {
            bundle_id: Some("a".into()),
            exe: Some("a.exe".into()),
            ..AppRule::default()
        };
        assert_eq!(
            refuse(change("A", vec![mixed], FloatOnWorkspace)),
            "Each app rule must match a single platform."
        );
        let wrong = AppRule {
            platform: Some(Platform::Windows),
            ..bundle("a")
        };
        assert!(refuse(change("A", vec![wrong], FloatOnWorkspace)).contains("declared platform"));
        assert!(refuse(change("A", vec![bundle("a\nb")], FloatOnWorkspace)).contains("control"));
        assert!(refuse(change("A\u{7}", vec![bundle("a")], FloatOnWorkspace)).contains("control"));
        let many = (0..=MAX_IDS).map(|i| bundle(&format!("app.{i}"))).collect();
        assert!(refuse(change("A", many, FloatOnWorkspace)).contains("at most"));
        assert!(
            refuse(change(
                "A",
                vec![bundle(&"a".repeat(MAX_TEXT + 1))],
                FloatOnWorkspace
            ))
            .contains("512")
        );
    }

    #[test]
    fn refuses_to_write_settings_it_cannot_read() {
        let error = change("A", vec![bundle("a")], FloatOnWorkspace)
            .apply(Some(json!({"inner": "wide"})))
            .unwrap_err();
        assert!(error.contains("in your editor"), "{error}");
        let error = change("A", vec![bundle("a")], FloatOnWorkspace)
            .apply(Some(json!({"float": {"bundleId": "a"}})))
            .unwrap_err();
        assert_eq!(error, "[[float]] is not a list of rules.");
        let error = change("A", vec![bundle("a")], FloatOnWorkspace)
            .apply(Some(json!(3)))
            .unwrap_err();
        assert_eq!(error, "The tiling settings are not a table.");
    }

    #[test]
    fn an_empty_label_is_not_written() {
        let saved = RuleChange {
            label: Some("  ".into()),
            ..change("", vec![bundle("a")], FloatOnWorkspace)
        }
        .apply(None)
        .unwrap();
        assert_eq!(
            saved,
            json!({"rules": [{"bundleId": "a", "manage": "float"}]})
        );
    }
    #[test]
    fn a_saved_rule_in_rules_is_kept_and_title_rules_are_left_alone() {
        let before = json!({"rules": [
            {"bundleId": "com.jetbrains.rider", "title": "Settings", "manage": "float"},
            {"bundleId": "com.jetbrains.rider", "manage": "float"},
        ]});
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            ExcludeFromManagement,
        )
        .apply(Some(before))
        .unwrap();
        assert_eq!(
            saved,
            json!({"rules": [
                {"bundleId": "com.jetbrains.rider", "title": "Settings", "manage": "float"},
                {"bundleId": "com.jetbrains.rider", "label": "Rider", "manage": "exclude"},
            ]})
        );
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            ExcludeFromManagement,
        )
        .apply(Some(saved.clone()))
        .unwrap();
        assert_eq!(saved["rules"].as_array().unwrap().len(), 2);
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            UseWorkspaceLayout,
        )
        .apply(Some(saved))
        .unwrap();
        assert_eq!(
            saved,
            json!({"rules": [
                {"bundleId": "com.jetbrains.rider", "title": "Settings", "manage": "float"},
            ]})
        );
    }

    #[test]
    fn refuses_to_send_or_size_an_excluded_window_and_saves_a_tiled_one() {
        let mut excluded = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            ExcludeFromManagement,
        );
        excluded.workspace = Some("chat".into());
        assert!(
            excluded
                .apply(None)
                .unwrap_err()
                .contains("never moves or sizes an excluded window")
        );
        let mut tiled = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            UseWorkspaceLayout,
        );
        tiled.workspace = Some("chat".into());
        let saved = tiled.apply(None).unwrap();
        assert_eq!(saved["rules"][0]["manage"], "tile");
        assert_eq!(saved["rules"][0]["workspace"], "chat");
    }

    #[test]
    fn keeps_a_rule_whose_manage_it_does_not_know() {
        let before = json!({"rules": [
            {"bundleId": "com.jetbrains.rider", "manage": "sticky"},
            {"bundleId": "com.jetbrains.rider", "manage": "tile"},
        ]});
        let saved = change(
            "Rider",
            vec![bundle("com.jetbrains.rider")],
            UseWorkspaceLayout,
        )
        .apply(Some(before))
        .unwrap();
        assert_eq!(
            saved,
            json!({"rules": [{"bundleId": "com.jetbrains.rider", "manage": "sticky"}]})
        );
    }
}
