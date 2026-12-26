use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::preferred::PreferredDisplays;
use crate::runtime::known_displays::SavedDisplays;
use crate::tiling::tree::Mode;
use crate::tiling::zones::ZoneSettings;

pub(crate) const MAX_ACTIONS: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ActionTrigger {
    Enter,
    Leave,
}

impl ActionTrigger {
    pub(crate) const fn field(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Leave => "leave",
        }
    }
}

pub(crate) fn valid_workspace_url(url: &str) -> bool {
    let url = url.trim();
    if !crate::runtime::action::valid_url(url) {
        return false;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        rest.strip_prefix("//")
            .is_some_and(|after| !after.is_empty() && !after.starts_with('/'))
    } else if scheme.eq_ignore_ascii_case("mailto") {
        !rest.is_empty()
    } else {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum WorkspaceAction {
    Command {
        command: String,
    },
    Bench {
        bench: String,
    },
    App {
        app: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    Url {
        url: String,
    },
}

impl WorkspaceAction {
    pub(crate) fn normalised(&self) -> Self {
        match self {
            Self::Command { command } => Self::Command {
                command: command.trim().to_owned(),
            },
            Self::Bench { bench } => Self::Bench {
                bench: bench.trim().to_owned(),
            },
            Self::App { app, label } => Self::App {
                app: app.trim().to_owned(),
                label: label
                    .as_deref()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .map(str::to_owned),
            },
            Self::Url { url } => Self::Url {
                url: url.trim().to_owned(),
            },
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Command { command } if command.trim().is_empty() => {
                Err("Enter a command to run.".into())
            }
            Self::Bench { bench } if bench.trim().is_empty() => {
                Err("Choose a Bench to switch to.".into())
            }
            Self::App { app, .. } if app.trim().is_empty() => Err("Choose an app to open.".into()),
            Self::Url { url } if !valid_workspace_url(url) => {
                Err("Enter an http://, https:// or mailto: URL.".into())
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn command_script(&self) -> Option<&str> {
        match self {
            Self::Command { command } => Some(command.as_str()),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Named {
    /// A stable, readable reference: the slug of the Workspace's first name. Kept on rename.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) id: String,
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(equal = 1))]
    pub(crate) label: Option<String>,
    #[serde(default, rename = "display")]
    pub(crate) displays: PreferredDisplays,
    #[serde(skip)]
    pub(crate) only_when_connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) layout: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) zone_layout: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) display_layouts: BTreeMap<String, ZoneSettings>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) enter: Vec<WorkspaceAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) leave: Vec<WorkspaceAction>,
}

/// The lowercase kebab-case slug of a Workspace name: "Dev tools" is `dev-tools`.
pub(crate) fn workspace_slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() && !c.is_uppercase() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "workspace".into()
    } else {
        slug
    }
}

/// A new ID for `name`, made unique against `taken` with -2, -3 and so on.
pub(crate) fn unique_workspace_id<'a>(
    name: &str,
    taken: impl IntoIterator<Item = &'a str> + Clone,
) -> String {
    let base = workspace_slug(name);
    let free = |id: &str| !taken.clone().into_iter().any(|t| t == id);
    if free(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| free(id))
        .expect("an unused suffix exists")
}

/// Whether `id` is a valid Workspace ID: lowercase letters, digits and single hyphens.
pub(crate) fn valid_workspace_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c == '-' || (c.is_alphanumeric() && !c.is_uppercase()))
}

/// Gives every Workspace without an `id` the slug of its name, made unique.
pub(crate) fn fill_workspace_ids(named: &mut [Named]) {
    let mut taken: Vec<String> = named
        .iter()
        .map(|desk| desk.id.clone())
        .filter(|id| !id.is_empty())
        .collect();
    let names: Vec<String> = named.iter().map(|desk| desk.name.clone()).collect();
    for (index, desk) in named.iter_mut().enumerate() {
        if !desk.id.is_empty() {
            continue;
        }
        // An ID never matches another Workspace's name, so a reference can't mean both.
        let others = names
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, name)| name.as_str());
        let id = unique_workspace_id(&desk.name, taken.iter().map(String::as_str).chain(others));
        taken.push(id.clone());
        desk.id = id;
    }
}

impl Config {
    /// Finds a Workspace by its ID, then by its name.
    pub(crate) fn find(&self, reference: &str) -> Option<&Named> {
        self.named
            .iter()
            .find(|desk| desk.id == reference)
            .or_else(|| self.named.iter().find(|desk| desk.name == reference))
    }

    /// The old and new names of the Workspaces that kept their ID in `next`
    /// under another name. IDs made from names that share a slug follow the
    /// order of the Workspaces, so they count only when neither name was in
    /// both configurations.
    pub(super) fn renames(&self, next: &Self) -> Vec<(String, String)> {
        let has = |config: &Self, name: &str| config.named.iter().any(|desk| desk.name == name);
        next.named
            .iter()
            .filter(|desk| !desk.id.is_empty())
            .filter_map(|desk| {
                let old = self.named.iter().find(|old| old.id == desk.id)?;
                let reordered = workspace_slug(&old.name) == workspace_slug(&desk.name)
                    && (has(next, &old.name) || has(self, &desk.name));
                (old.name != desk.name && !reordered).then(|| (old.name.clone(), desk.name.clone()))
            })
            .collect()
    }

    /// The name of the Workspace an ID or name refers to.
    pub(crate) fn resolve_name(&self, reference: &str) -> Option<&str> {
        self.find(reference).map(|desk| desk.name.as_str())
    }
}

/// The name of the Workspace an Open app item opens on, or None for the focused Workspace,
/// including when the ID is no longer known.
pub(crate) fn opens_on_target(config: &Config, opens_on: Option<&str>) -> Option<String> {
    let reference = opens_on.map(str::trim).filter(|id| !id.is_empty())?;
    config.resolve_name(reference).map(str::to_owned)
}

#[cfg(not(test))]
static LIVE_IDS: std::sync::RwLock<BTreeMap<String, String>> =
    std::sync::RwLock::new(BTreeMap::new());

#[cfg(not(test))]
fn with_live_ids<R>(read: impl FnOnce(&mut BTreeMap<String, String>) -> R) -> R {
    read(&mut LIVE_IDS.write().unwrap_or_else(|e| e.into_inner()))
}

// Each test thread keeps its own IDs, so parallel tests can't change each other's.
#[cfg(test)]
thread_local! {
    static LIVE_IDS: std::cell::RefCell<BTreeMap<String, String>> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

#[cfg(test)]
fn with_live_ids<R>(read: impl FnOnce(&mut BTreeMap<String, String>) -> R) -> R {
    LIVE_IDS.with(|ids| read(&mut ids.borrow_mut()))
}

/// Remembers the IDs of the Workspaces the manager is running, for event command variables.
pub(crate) fn remember_live_ids(named: &[Named]) {
    let ids = named
        .iter()
        .map(|desk| (desk.name.clone(), desk.id.clone()))
        .collect();
    with_live_ids(|live| *live = ids);
}

/// Keeps a renamed Workspace's ID for event command variables.
pub(crate) fn rename_live_id(old: &str, new: &str) {
    with_live_ids(|ids| {
        if let Some(id) = ids.remove(old) {
            ids.insert(new.to_owned(), id);
        }
    });
}

/// The ID of a running Workspace, or the slug of its name when it isn't known. Empty stays empty.
pub(crate) fn live_id(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    with_live_ids(|ids| ids.get(name).filter(|id| !id.is_empty()).cloned())
        .unwrap_or_else(|| workspace_slug(name))
}

/// The IDs of the Workspaces the manager is running.
pub(crate) fn live_ids() -> Vec<String> {
    with_live_ids(|ids| ids.values().filter(|id| !id.is_empty()).cloned().collect())
}

/// The current name of a running Workspace an ID refers to; a name or unknown ID stays as written.
pub(crate) fn live_name(reference: &str) -> String {
    with_live_ids(|ids| {
        if ids.contains_key(reference) {
            return reference.to_owned();
        }
        ids.iter()
            .find(|(_, id)| id.as_str() == reference)
            .map_or_else(|| reference.to_owned(), |(name, _)| name.clone())
    })
}

pub(crate) fn valid_label(label: &str) -> Option<String> {
    let mut letters = label.trim().chars();
    let letter = letters.next().filter(|_| letters.next().is_none())?;
    let upper: String = letter.to_uppercase().collect();
    ((letter.is_alphabetic() || letter.is_ascii_digit()) && upper.chars().count() == 1)
        .then_some(upper)
}

fn chosen_label(desk: &Named) -> Option<String> {
    let numbered = || {
        (!desk.name.is_empty() && desk.name.chars().all(|c| c.is_ascii_digit()))
            .then(|| desk.name.clone())
    };
    desk.label.clone().or_else(numbered)
}

fn clashing_labels(named: &[Named]) -> Option<(&Named, &Named, String)> {
    let mut used: BTreeMap<String, &Named> = BTreeMap::new();
    for desk in named {
        let Some(label) = chosen_label(desk) else {
            continue;
        };
        if let Some(first) = used.insert(label.clone(), desk) {
            return Some((first, desk, label));
        }
    }
    None
}

pub(crate) fn labels(named: &[Named]) -> Vec<String> {
    let mut labels: Vec<Option<String>> = named.iter().map(chosen_label).collect();
    let mut taken: BTreeSet<String> = labels.iter().flatten().cloned().collect();
    for (index, label) in labels.iter_mut().enumerate() {
        let number = (index + 1).to_string();
        if label.is_none() && taken.insert(number.clone()) {
            *label = Some(number);
        }
    }
    labels
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            label.unwrap_or_else(|| {
                (index + 2..)
                    .map(|number| number.to_string())
                    .find(|number| taken.insert(number.clone()))
                    .expect("an unused number exists")
            })
        })
        .collect()
}

pub(crate) const PLATE_COLORS: usize = 6;

pub(crate) fn desk_color(named: &[Named], position: usize) -> Option<String> {
    let desk = named.get(position)?;
    Some(match &desk.color {
        Some(color) => color.to_ascii_lowercase(),
        None => format!("var(--c{})", position % PLATE_COLORS + 1),
    })
}

pub(crate) fn is_hex_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default)]
pub(crate) struct Config {
    pub(crate) named: Vec<Named>,
    pub overlay: String,
}

impl Config {
    pub(crate) fn legacy() -> Self {
        Self {
            named: (1..=7)
                .map(|i| Named {
                    id: i.to_string(),
                    name: i.to_string(),
                    label: None,
                    only_when_connected: false,
                    displays: if i < 6 { "HISENSE" } else { "built-in" }.into(),
                    color: None,
                    layout: None,
                    zone_layout: None,
                    display_layouts: Default::default(),
                    enter: Vec::new(),
                    leave: Vec::new(),
                })
                .collect(),
            overlay: "OpenWhispr".into(),
        }
    }
}

type ParsedDesks = (Value, Result<Config, String>);

static PARSED: std::sync::Mutex<Option<ParsedDesks>> = std::sync::Mutex::new(None);

impl Config {
    pub fn with_displays(mut self, displays: Option<&Value>) -> Self {
        // A Workspace's display is saved on this computer only; a `display` left in tiling.toml is ignored.
        fill_workspace_ids(&mut self.named);
        for desk in &mut self.named {
            desk.displays = PreferredDisplays::saved_for(displays, desk);
        }
        self
    }

    pub fn with_saved(self, saved: &SavedDisplays) -> Self {
        let mut config = self.with_displays(saved.displays.as_ref());
        for desk in &mut config.named {
            desk.only_when_connected = saved.only_when_connected(&desk.id, &desk.name);
        }
        config
    }

    pub fn parse(value: Option<&Value>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self::default());
        };
        if let Some((_, parsed)) = PARSED
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .filter(|(held, _)| held == value)
        {
            return parsed.clone();
        }
        let parsed = Self::parse_uncached(value);
        *PARSED.lock().unwrap_or_else(|p| p.into_inner()) = Some((value.clone(), parsed.clone()));
        parsed
    }

    fn parse_uncached(value: &Value) -> Result<Self, String> {
        let mut config: Self = serde_json::from_value(value.clone())
            .map_err(|e| format!("The Workspace settings are not valid: {e}"))?;
        let mut ids = BTreeSet::new();
        for desk in &config.named {
            if !desk.id.is_empty() && !valid_workspace_id(&desk.id) {
                return Err(format!(
                    "The Workspace \"{}\" needs an ID of lowercase letters, digits and hyphens.",
                    desk.name
                ));
            }
            if !desk.id.is_empty() && !ids.insert(desk.id.clone()) {
                return Err(format!(
                    "Each Workspace needs a unique ID; \"{}\" is used twice.",
                    desk.id
                ));
            }
        }
        fill_workspace_ids(&mut config.named);
        let mut names = BTreeSet::new();
        if config
            .named
            .iter()
            .any(|d| d.name.trim().is_empty() || !names.insert(&d.name))
        {
            return Err("Give each Workspace its own name.".into());
        }
        if let Some(desk) = config
            .named
            .iter()
            .find(|d| d.color.as_deref().is_some_and(|c| !is_hex_color(c)))
        {
            return Err(format!(
                "The Workspace \"{}\" needs its colour as #rrggbb.",
                desk.name
            ));
        }
        for desk in &mut config.named {
            let Some(label) = &desk.label else {
                continue;
            };
            desk.label = Some(valid_label(label).ok_or_else(|| {
                format!(
                    "The Workspace \"{}\" needs one letter or digit as its label.",
                    desk.name
                )
            })?);
        }
        if let Some((first, second, label)) = clashing_labels(&config.named) {
            return Err(format!(
                "The Workspaces \"{}\" and \"{}\" can't both use the label {label}.",
                first.name, second.name
            ));
        }
        for desk in &config.named {
            for (kind, actions) in [("enter", &desk.enter), ("leave", &desk.leave)] {
                if actions.len() > MAX_ACTIONS {
                    return Err(format!(
                        "The Workspace \"{}\" has more than {MAX_ACTIONS} {kind} actions.",
                        desk.name
                    ));
                }
                for action in actions {
                    action.validate().map_err(|problem| {
                        format!(
                            "The Workspace \"{}\" has an invalid {kind} action: {problem}",
                            desk.name
                        )
                    })?;
                }
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_in_styled_capitals_still_gets_a_valid_id() {
        for name in ["\u{1d402}ode", "\u{1d402}"] {
            assert!(valid_workspace_id(&workspace_slug(name)), "{name}");
        }
    }

    #[test]
    fn lists_workspace_names_on_every_platform() {
        assert_eq!(
            super::super::desk_names(Some(
                &json!({"named": [{"name": "Mail"}, {"name": "Code"}]})
            ))
            .unwrap(),
            ["Mail", "Code"]
        );
        assert_eq!(
            super::super::desk_names(None).unwrap(),
            Vec::<String>::new()
        );
        assert!(
            super::super::desk_names(Some(&json!({"named": []})))
                .unwrap()
                .is_empty()
        );
        assert!(
            super::super::desk_names(Some(
                &json!({"named": [{"name": "Code"}, {"name": "Code"}]})
            ))
            .is_err()
        );
    }

    #[test]
    fn only_this_computer_s_displays_place_workspaces() {
        let config = Config::parse(Some(&json!({"named": [
            {"name": "Code", "display": "HISENSE"},
            {"name": "Notes", "display": "built-in"}
        ]})))
        .unwrap()
        .with_displays(Some(&json!({"Code": "DELL"})));
        assert_eq!(config.named[0].displays, "DELL".into());
        assert_eq!(config.named[1].displays, "".into());
        assert_eq!(Config::default().with_displays(None), Config::default());
    }

    #[test]
    fn desks_use_their_own_colour_or_cycle_the_plate_colours() {
        let config = Config::parse(Some(&json!({"named": [
            {"name": "Code", "color": "#FF8800"},
            {"name": "Notes"},
            {"name": "3"}, {"name": "4"}, {"name": "5"}, {"name": "6"}, {"name": "7"}
        ]})))
        .unwrap();
        assert_eq!(desk_color(&config.named, 0).as_deref(), Some("#ff8800"));
        assert_eq!(desk_color(&config.named, 1).as_deref(), Some("var(--c2)"));
        assert_eq!(desk_color(&config.named, 6).as_deref(), Some("var(--c1)"));
        assert_eq!(desk_color(&config.named, 7), None);
    }

    fn labels_of(named: Value) -> Vec<String> {
        labels(
            &Config::parse(Some(&json!({ "named": named })))
                .unwrap()
                .named,
        )
    }

    #[test]
    fn a_workspace_shows_its_label_or_its_position_and_skips_numbers_others_use() {
        assert_eq!(
            labels_of(json!([{"name": "Top", "label": "t"}, {"name": "Code"}, {"name": "Mail"}])),
            ["T", "2", "3"]
        );
        assert_eq!(
            labels_of(json!([{"name": "Code", "label": "2"}, {"name": "Mail"}, {"name": "Web"}])),
            ["2", "4", "3"]
        );
        assert_eq!(
            labels_of(json!([{"name": "Code"}, {"name": "1"}])),
            ["2", "1"]
        );
        assert_eq!(
            labels_of(json!([{"name": "Code"}, {"name": "1", "label": "x"}])),
            ["1", "X"]
        );
    }

    #[test]
    fn a_label_is_one_letter_or_digit_no_other_workspace_uses() {
        let problem = |named: Value| Config::parse(Some(&json!({ "named": named }))).unwrap_err();
        for label in ["", "TT", "#", "ß"] {
            assert_eq!(
                problem(json!([{"name": "Top", "label": label}])),
                "The Workspace \"Top\" needs one letter or digit as its label."
            );
        }
        assert_eq!(
            problem(json!([{"name": "Top", "label": "T"}, {"name": "Talk", "label": "t"}])),
            "The Workspaces \"Top\" and \"Talk\" can't both use the label T."
        );
        assert_eq!(
            problem(json!([{"name": "Code", "label": "3"}, {"name": "3"}])),
            "The Workspaces \"Code\" and \"3\" can't both use the label 3."
        );
    }

    #[test]
    fn a_desk_colour_must_be_hex() {
        for bad in ["red", "#fff", "#12345g", "#1234567"] {
            let parsed = Config::parse(Some(&json!({"named": [{"name": "Code", "color": bad}]})));
            assert!(parsed.is_err(), "{bad}");
        }
    }

    #[test]
    fn workspace_problems_name_the_workspace_in_british_english() {
        let problem = |named: Value| Config::parse(Some(&json!({ "named": named }))).unwrap_err();
        assert_eq!(
            problem(json!([{"name": "Code", "color": "red"}])),
            "The Workspace \"Code\" needs its colour as #rrggbb."
        );
        assert_eq!(
            problem(json!([{"name": "Code", "id": "Code!"}])),
            "The Workspace \"Code\" needs an ID of lowercase letters, digits and hyphens."
        );
        assert_eq!(
            problem(json!([{"name": "A", "id": "a"}, {"name": "B", "id": "a"}])),
            "Each Workspace needs a unique ID; \"a\" is used twice."
        );
        assert_eq!(
            problem(json!([{"name": " "}])),
            "Give each Workspace its own name."
        );
        assert!(
            problem(json!([{"name": "Mail", "enter": [{"command": ""}]}]))
                .starts_with("The Workspace \"Mail\" has an invalid enter action: ")
        );
    }

    #[test]
    fn workspace_actions_parse_and_validate_every_kind() {
        let config = Config::parse(Some(&json!({
            "named": [{
                "name": "Mail",
                "enter": [
                    {"bench": "Inbox zero"},
                    {"command": "echo hi"},
                    {"app": "com.spotify.client", "label": "Spotify"},
                    {"url": "https://mail.example.com"},
                    {"url": "http://localhost:8080/inbox"},
                    {"url": "mailto:team@example.com"}
                ],
                "leave": [
                    {"command": "echo bye"}
                ]
            }]
        })))
        .unwrap();
        assert_eq!(config.named[0].enter.len(), 6);
        assert_eq!(config.named[0].leave.len(), 1);
        assert_eq!(
            config.named[0].enter[0],
            WorkspaceAction::Bench {
                bench: "Inbox zero".into()
            }
        );

        for bad in [
            json!({"command": "   "}),
            json!({"bench": ""}),
            json!({"app": ""}),
            json!({"url": "mail.example.com"}),
            json!({"url": "file:///etc/passwd"}),
            json!({"url": "smb://server/share"}),
            json!({"url": "javascript:alert(1)"}),
            json!({"url": "https://"}),
            json!({"command": "echo hi", "url": "https://example.com"}),
            json!({"unknown": "x"}),
        ] {
            let parsed = Config::parse(Some(&json!({
                "named": [{"name": "Mail", "enter": [bad]}]
            })));
            assert!(parsed.is_err(), "{bad}");
        }
    }

    #[test]
    fn workspaces_get_readable_unique_ids_and_keep_stored_ones() {
        assert_eq!(workspace_slug("Dev tools"), "dev-tools");
        assert_eq!(workspace_slug("  Deep  Work!! "), "deep-work");
        assert_eq!(workspace_slug("!!!"), "workspace");
        assert_eq!(unique_workspace_id("Code", ["code", "code-2"]), "code-3");
        let config = Config::parse(Some(&json!({"named": [
            {"name": "Code"},
            {"id": "code", "name": "Writing"},
            {"name": "Dev tools"},
        ]})))
        .unwrap();
        let ids: Vec<_> = config.named.iter().map(|desk| desk.id.as_str()).collect();
        assert_eq!(ids, ["code-2", "code", "dev-tools"]);
        assert_eq!(config.resolve_name("code"), Some("Writing"));
        assert_eq!(config.resolve_name("Code"), Some("Code"));
        assert_eq!(config.resolve_name("dev-tools"), Some("Dev tools"));
        assert_eq!(config.resolve_name("missing"), None);
    }

    #[test]
    fn opens_on_falls_back_to_the_focused_workspace_for_an_unknown_id() {
        let config = Config::parse(Some(&json!({"named": [
            {"id": "term", "name": "Terminal work"},
        ]})))
        .unwrap();
        assert_eq!(
            opens_on_target(&config, Some("term")).as_deref(),
            Some("Terminal work")
        );
        assert_eq!(opens_on_target(&config, Some("gone")), None);
        assert_eq!(opens_on_target(&config, Some(" ")), None);
        assert_eq!(opens_on_target(&config, None), None);
    }

    #[test]
    fn a_workspace_id_must_be_a_unique_slug() {
        for named in [
            json!([{"id": "Code", "name": "Code"}]),
            json!([{"id": "a b", "name": "Code"}]),
            json!([{"id": "a", "name": "A"}, {"id": "a", "name": "B"}]),
        ] {
            assert!(
                Config::parse(Some(&json!({"named": named}))).is_err(),
                "{named}"
            );
        }
    }
}
