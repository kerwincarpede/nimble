#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::bar_presets::{self, Catalogue, DisplayKind, Entry, Rules};
use super::layout::Layout;
use super::notice::LayoutNoticeSettings;
use super::preset::{self, Preset};
use crate::runtime::known_displays::display_label;

/// How many presets a display remembers under Used before.
const USED_BEFORE: usize = 3;

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct BarSettings {
    pub enabled: bool,
    pub displays: BTreeMap<String, DisplaySettings>,
    pub preset: String,
    pub presets: BTreeMap<String, Preset>,
    pub layout_notice: LayoutNoticeSettings,
    #[serde(skip_serializing_if = "Rules::is_default")]
    pub rules: Rules,
    /// Each capsule's shared settings, which presets can override.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shared: super::capsules::Shared,
    /// Set by a backend that can only place a bar at the top, so presets with
    /// side bars fall back to Floating bar there.
    #[serde(skip)]
    pub top_only: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaySettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub layout: String,
    pub widgets: Vec<WidgetSetting>,
    /// The bar preset chosen for this display, which wins over its rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Presets this display used before, most recent first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub used: Vec<String>,
    /// Whether this is a computer's own display, so Used before can say a
    /// closed laptop is Closed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub built_in: bool,
    /// The display rule this display used when Nimble last saw it: notched,
    /// builtin, external or ultrawide, so Used before can name its rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSetting {
    pub id: String,
    #[serde(default = "shown")]
    pub enabled: bool,
}

fn shown() -> bool {
    true
}

pub(super) fn with_ai_default(
    mut widgets: Vec<WidgetSetting>,
    ai_configured: bool,
) -> Vec<WidgetSetting> {
    if ai_configured && !widgets.iter().any(|widget| widget.id == "ai") {
        widgets.push(WidgetSetting {
            id: "ai".into(),
            enabled: true,
        });
    }
    widgets
}

/// A display's place on the desktop in points, y growing downwards.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    /// From a bar's display frame; macOS counts y upwards from the bottom.
    pub fn from_frame([x, y, width, height]: [f64; 4], y_up: bool) -> Option<Self> {
        (width > 0.0 && height > 0.0).then_some(Self {
            x,
            y: if y_up { -(y + height) } else { y },
            width,
            height,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayStatus {
    pub id: String,
    pub name: String,
    pub notched: bool,
    pub layout: String,
    pub widgets: Vec<WidgetSetting>,
    /// The preset chosen for this display, or none while it follows its rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// The preset the display's bar shows now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub showing: Option<String>,
    /// Presets this display used before, most recent first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub used: Vec<String>,
    /// Where the display sits, with y growing downwards, for the overview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    /// Why the bar shows another preset than the one chosen, if so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// The main display, where readings show when a preset keeps them there.
    pub main: bool,
    /// The display rule that applies: notched, builtin, external or ultrawide.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<&'static str>,
    /// Where each of its bars sits, in order: Outer side resolves to left or right.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sides: Vec<&'static str>,
    /// The camera notch's width in points, when the display has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notch_width: Option<f64>,
}

/// A display that isn't connected, as Used before lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptDisplay {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preset: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    built_in: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    menu_bar_auto_hide: bool,
    displays: Vec<DisplayStatus>,
    /// Displays that aren't connected but still have saved bar settings.
    kept: Vec<String>,
    /// Those displays with their names and chosen presets, for Used before.
    kept_displays: Vec<KeptDisplay>,
    preset: String,
    presets: Vec<preset::Entry>,
    layout_notice: LayoutNoticeSettings,
    /// The bar presets Nimble knows and the preset files it skipped.
    bar_presets: Vec<BarPresetSummary>,
    preset_problems: Vec<PresetProblem>,
    /// The preset each kind of display uses unless it chooses one.
    rules: Rules,
    /// Each capsule's shared settings.
    shared: super::capsules::Shared,
    /// The preset a Duplicate or New preset request just made, so Settings opens it.
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<String>,
}

/// New shared settings for one capsule; `None` clears them.
#[derive(Deserialize, Debug)]
pub struct SharedChange {
    capsule: String,
    settings: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BarPresetSummary {
    id: String,
    name: String,
    built_in: bool,
    /// Every capsule the preset's bars show, once each.
    capsules: Vec<String>,
    /// The capsules whose shared settings this preset overrides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    overridden: Vec<String>,
    /// The values of those overrides, so the page shows this preset's own.
    #[serde(skip_serializing_if = "super::capsules::Shared::is_empty")]
    overrides: super::capsules::Shared,
    /// Each bar: where it sits for the overview, and its capsules for the
    /// editor.
    bars: Vec<bar_presets::Bar>,
    /// The preset's glass, type and motion.
    style: Preset,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetProblem {
    file: String,
    message: String,
}

fn catalogue_status(catalogue: &Catalogue) -> (Vec<BarPresetSummary>, Vec<PresetProblem>) {
    (
        catalogue
            .presets
            .iter()
            .map(|entry| BarPresetSummary {
                id: entry.id.clone(),
                name: entry.preset.name.clone(),
                built_in: entry.built_in,
                capsules: entry.preset.bars.iter().fold(Vec::new(), |mut all, bar| {
                    for id in bar.start.iter().chain(&bar.centre).chain(&bar.end) {
                        if !all.contains(id) {
                            all.push(id.clone());
                        }
                    }
                    all
                }),
                overridden: entry
                    .preset
                    .overrides
                    .iter()
                    .filter(|(_, fields)| !fields.is_empty())
                    .map(|(capsule, _)| capsule.clone())
                    .collect(),
                overrides: entry
                    .preset
                    .overrides
                    .iter()
                    .filter(|(_, fields)| !fields.is_empty())
                    .map(|(capsule, fields)| {
                        (capsule.clone(), super::capsules::toml_to_json(fields))
                    })
                    .collect(),
                bars: entry.preset.bars.clone(),
                style: entry.preset.style.clone(),
            })
            .collect(),
        catalogue
            .problems
            .iter()
            .map(|problem| PresetProblem {
                file: problem.file.clone(),
                message: problem.message.clone(),
            })
            .collect(),
    )
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DisplayChange {
    id: String,
    layout: Option<String>,
    widgets: Option<Vec<WidgetSetting>>,
    /// The bar preset for this display, or "" to follow its kind's rule.
    preset: Option<String>,
}

fn stored_layout(stored: &str) -> &'static str {
    Layout::parse(stored).map_or("auto", Layout::name)
}

impl BarSettings {
    pub(super) fn saved_key<'a>(
        &'a self,
        id: &str,
        connected: &[(String, String, bool)],
    ) -> Option<&'a str> {
        if let Some((key, _)) = self.displays.get_key_value(id) {
            return Some(key);
        }
        let (_, name, _) = connected.iter().find(|(screen, _, _)| screen == id)?;
        let wanted = display_label(name);
        if wanted.is_empty()
            || connected
                .iter()
                .filter(|(_, label, _)| display_label(label) == wanted)
                .count()
                != 1
        {
            return None;
        }
        let mut matches = self.displays.iter().filter(|(key, choice)| {
            choice
                .name
                .as_ref()
                .is_some_and(|label| display_label(label) == wanted)
                && !connected.iter().any(|(screen, _, _)| screen == *key)
        });
        let (key, _) = matches.next()?;
        matches.next().is_none().then_some(key)
    }

    pub(super) fn choice(&self, id: &str, connected: &[(String, String, bool)]) -> DisplaySettings {
        self.saved_key(id, connected)
            .and_then(|key| self.displays.get(key))
            .cloned()
            .unwrap_or_default()
    }

    fn change_connected(
        &mut self,
        change: DisplayChange,
        connected: &[(String, String, bool)],
    ) -> Result<(), String> {
        let Some((_, name, _)) = connected.iter().find(|(id, _, _)| id == &change.id) else {
            // A display that is not connected keeps its saved settings, and
            // Used before can still change its preset.
            if !self.displays.contains_key(&change.id) {
                return Err("This display is no longer connected.".into());
            }
            self.change(change);
            return Ok(());
        };
        let previous = self.saved_key(&change.id, connected).map(str::to_owned);
        let mut choice = previous
            .and_then(|id| self.displays.remove(&id))
            .unwrap_or_default();
        choice.name = Some(name.clone());
        self.displays.insert(change.id.clone(), choice);
        self.change(change);
        Ok(())
    }

    fn change(&mut self, change: DisplayChange) {
        let entry = self.displays.entry(change.id).or_default();
        if let Some(layout) = change.layout {
            entry.layout = layout;
        }
        if let Some(widgets) = change.widgets {
            entry.widgets = widgets;
        }
        if let Some(preset) = change.preset {
            // A chosen preset replaces the layout saved before presets, and
            // following the rule clears both.
            entry.layout.clear();
            let next = (!preset.is_empty()).then_some(preset);
            if let Some(old) = entry.preset.take().filter(|old| next.as_ref() != Some(old)) {
                entry.used.retain(|used| used != &old);
                entry.used.insert(0, old);
                entry.used.truncate(USED_BEFORE);
            }
            if let Some(next) = &next {
                entry.used.retain(|used| used != next);
            }
            entry.preset = next;
        }
    }

    /// Sets the display rules. A display of a kind whose rule changed drops
    /// the layout it saved before presets when that layout gave the old
    /// rule's preset, so it keeps following the rule. A layout that gave
    /// another preset is a choice the user made and stays.
    fn change_rules(&mut self, rules: bar_presets::Rules) {
        let rule = |rules: &bar_presets::Rules, kind: &str| -> Option<String> {
            match kind {
                "notched" => Some(rules.notched.clone()),
                "builtin" => Some(rules.builtin.clone()),
                "external" => Some(rules.external.clone()),
                "ultrawide" => Some(rules.ultrawide.clone()),
                _ => None,
            }
        };
        let stale: Vec<String> = self
            .displays
            .iter()
            .filter(|(_, choice)| choice.preset.is_none() && !choice.layout.is_empty())
            .filter(|(_, choice)| {
                let Some(kind) = choice.kind.as_deref() else {
                    return false;
                };
                let (Some(old), Some(new)) = (rule(&self.rules, kind), rule(&rules, kind)) else {
                    return false;
                };
                old != new
                    && bar_presets::layout_preset(&choice.layout, kind == "notched")
                        == Some(old.as_str())
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            if let Some(choice) = self.displays.get_mut(&id) {
                choice.layout.clear();
            }
        }
        self.rules = rules;
    }

    /// Deletes what the bar kept for one display: its layout and readings.
    fn forget(&mut self, id: &str) {
        self.displays.remove(id);
    }

    /// Saved displays missing from `connected`.
    fn kept(&self, connected: &[&str]) -> Vec<String> {
        self.displays
            .iter()
            .filter(|(id, choice)| {
                !connected.contains(&id.as_str())
                    && (!choice.layout.is_empty()
                        || !choice.widgets.is_empty()
                        || choice.preset.is_some()
                        || choice.name.is_some())
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Remembers each connected display Nimble has no settings for, by name
    /// and whether it is built in, so Used before lists it once it is
    /// unplugged or closed. Returns whether anything was added.
    fn remember(
        &mut self,
        connected: &[(String, String, bool)],
        kind: impl Fn(&str) -> Option<&'static str>,
    ) -> bool {
        let mut changed = false;
        for (id, name, _) in connected {
            let seen = kind(id);
            match self.saved_key(id, connected).map(str::to_string) {
                None => {
                    self.displays.insert(
                        id.clone(),
                        DisplaySettings {
                            name: Some(name.clone()),
                            built_in: matches!(seen, Some("notched" | "builtin")),
                            kind: seen.map(str::to_string),
                            ..DisplaySettings::default()
                        },
                    );
                    changed = true;
                }
                Some(key) => {
                    let saved = self.displays.get_mut(&key);
                    if let (Some(saved), Some(seen)) = (saved, seen)
                        && saved.kind.as_deref() != Some(seen)
                    {
                        saved.kind = Some(seen.to_string());
                        saved.built_in = matches!(seen, "notched" | "builtin");
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Merges `change` into one capsule's shared settings, or clears them.
    fn change_shared(&mut self, change: SharedChange) {
        match change.settings {
            Some(settings) => self
                .shared
                .entry(change.capsule)
                .or_default()
                .extend(settings),
            None => {
                self.shared.remove(&change.capsule);
            }
        }
    }

    /// The preset one display uses. Until presets are saved, a display's old
    /// layout stands in for its override.
    pub fn display_preset<'a>(
        &self,
        catalogue: &'a Catalogue,
        choice: &DisplaySettings,
        kind: DisplayKind,
        size: (f64, f64),
    ) -> &'a Entry {
        let legacy =
            bar_presets::layout_preset(&choice.layout, kind == DisplayKind::NotchedBuiltIn);
        let chosen = choice.preset.as_deref().or(legacy);
        bar_presets::resolve(catalogue, &self.rules, chosen, kind, size)
    }

    /// Today's per-display layouts and readings moved into presets.
    pub fn migration(&self, notched: impl Fn(&str) -> bool) -> bar_presets::Migration {
        let displays = self
            .displays
            .iter()
            .filter(|(_, choice)| choice.preset.is_none())
            .map(|(key, choice)| bar_presets::LegacyDisplay {
                key,
                name: choice.name.as_deref().unwrap_or(key),
                notched: notched(key),
                layout: &choice.layout,
                hidden: choice
                    .widgets
                    .iter()
                    .filter(|widget| !widget.enabled)
                    .map(|widget| widget.id.as_str())
                    .collect(),
            })
            .collect::<Vec<_>>();
        bar_presets::migrate(&displays, &self.active_preset())
    }

    pub fn active_preset(&self) -> Preset {
        preset::active(&self.preset, &self.presets)
    }

    fn change_preset(&mut self, change: preset::Change) -> Result<(), String> {
        preset::apply(change, &mut self.preset, &mut self.presets)
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(super) fn load(app: &tauri::AppHandle) -> BarSettings {
    use tauri::Manager;
    let runtime = app.state::<crate::runtime::RuntimeState>();
    let mut settings: BarSettings = runtime
        .setting("bar")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    if settings
        .displays
        .values()
        .any(|choice| choice.name.is_none())
    {
        for known in runtime.known_displays() {
            if let Some(choice) = settings.displays.get_mut(&known.id) {
                choice.name.get_or_insert(known.name);
            }
        }
    }
    settings
}

/// Windows has no menu bar to hide.
#[cfg(target_os = "windows")]
pub(super) const fn menu_bar_auto_hide() -> bool {
    false
}

#[cfg(target_os = "macos")]
pub(super) fn menu_bar_auto_hide() -> bool {
    use core_foundation::base::TCFType;
    use core_foundation::string::{CFString, CFStringRef};

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFPreferencesAnyApplication: CFStringRef;
        fn CFPreferencesAppSynchronize(application: CFStringRef) -> u8;
        fn CFPreferencesGetAppBooleanValue(
            key: CFStringRef,
            application: CFStringRef,
            valid: *mut u8,
        ) -> u8;
    }

    let desktop = CFString::new("_HIHideMenuBar");
    let full_screen = CFString::new("AppleMenuBarVisibleInFullscreen");
    unsafe {
        let domain = kCFPreferencesAnyApplication;
        CFPreferencesAppSynchronize(domain);
        CFPreferencesGetAppBooleanValue(desktop.as_concrete_TypeRef(), domain, std::ptr::null_mut())
            != 0
            && CFPreferencesGetAppBooleanValue(
                full_screen.as_concrete_TypeRef(),
                domain,
                std::ptr::null_mut(),
            ) == 0
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // One optional argument per change Settings sends.
pub(crate) async fn bar_settings(
    window: tauri::WebviewWindow,
    enabled: Option<bool>,
    open_menu_bar_settings: Option<bool>,
    display: Option<serde_json::Value>,
    preset: Option<serde_json::Value>,
    forget: Option<String>,
    layout_notice: Option<LayoutNoticeSettings>,
    rules: Option<Rules>,
    preset_file: Option<bar_presets::FileChange>,
    shared: Option<SharedChange>,
) -> Result<Status, String> {
    if window.label() != crate::background::MAIN {
        return Err("Open Nimble Settings to change the Workspace bar.".into());
    }
    #[cfg(target_os = "linux")]
    if !super::window::support().shows_bar {
        let _ = open_menu_bar_settings;
        return Ok(unavailable());
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    {
        use tauri::Manager;
        let app = window.app_handle().clone();
        tauri::async_runtime::spawn_blocking(move || {
            #[cfg(not(target_os = "macos"))]
            let _ = open_menu_bar_settings;
            #[cfg(target_os = "macos")]
            if open_menu_bar_settings == Some(true) {
                use crate::runtime::executor::{Launcher, SystemLauncher};
                let pane = if objc2::available!(macos = 13.0) {
                    "x-apple.systempreferences:com.apple.ControlCenter-Settings.extension"
                } else {
                    "x-apple.systempreferences:com.apple.preference.dock"
                };
                SystemLauncher.spawn_detached("open", &[pane.into()])?;
            }
            let connected = super::connected_displays(&app);
            let showing = super::registry::showing(&app);
            {
                let mut settings = load(&app);
                let kind = |id: &str| {
                    showing
                        .iter()
                        .find(|shown| shown.id == id)
                        .map(|shown| shown.kind)
                        .filter(|kind| !kind.is_empty())
                };
                if settings.remember(&connected, kind) {
                    let runtime = app.state::<crate::runtime::RuntimeState>();
                    let revision = runtime.set_setting(
                        "bar",
                        serde_json::to_value(settings).map_err(|e| e.to_string())?,
                    )?;
                    crate::runtime::announce_change(&app, &revision);
                }
            }
            if enabled.is_some()
                || display.is_some()
                || preset.is_some()
                || forget.is_some()
                || layout_notice.is_some()
                || rules.is_some()
                || shared.is_some()
            {
                let runtime = app.state::<crate::runtime::RuntimeState>();
                let mut settings = load(&app);
                if let Some(enabled) = enabled {
                    settings.enabled = enabled;
                }
                if let Some(display) = display {
                    let change: DisplayChange =
                        serde_json::from_value(display).map_err(|e| e.to_string())?;
                    settings.change_connected(change, &connected)?;
                }
                if let Some(id) = &forget {
                    settings.forget(id);
                }
                if let Some(preset) = preset {
                    let change: preset::Change =
                        serde_json::from_value(preset).map_err(|e| e.to_string())?;
                    settings.change_preset(change)?;
                }
                if let Some(layout_notice) = layout_notice {
                    settings.layout_notice = layout_notice;
                }
                if let Some(rules) = rules {
                    settings.change_rules(rules);
                }
                if let Some(change) = shared {
                    settings.change_shared(change);
                }
                let revision = runtime.set_setting(
                    "bar",
                    serde_json::to_value(settings).map_err(|e| e.to_string())?,
                )?;
                crate::runtime::announce_change(&app, &revision);
            }
            let mut created = None;
            if let Some(change) = preset_file {
                let duplicate = matches!(change, bar_presets::FileChange::Duplicate { .. });
                let folder = app
                    .state::<crate::runtime::RuntimeState>()
                    .store()
                    .folder()
                    .to_path_buf();
                let id = bar_presets::change_file(&folder, &bar_presets::current(), change)?;
                bar_presets::reload(&folder);
                if duplicate {
                    created = Some(id);
                }
            }
            let saved = load(&app);
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            let ai_configured = super::ai_usage::configured(&app);
            #[cfg(target_os = "windows")]
            let ai_configured = false;
            let ids: Vec<&str> = connected
                .iter()
                .filter_map(|(id, _, _)| saved.saved_key(id, &connected))
                .collect();
            let kept = saved.kept(&ids);
            let displays = connected
                .iter()
                .map(|(id, name, notched)| {
                    let choice = saved.choice(id, &connected);
                    let shown = showing.iter().find(|shown| &shown.id == id);
                    DisplayStatus {
                        id: id.clone(),
                        name: name.clone(),
                        notched: *notched,
                        layout: stored_layout(&choice.layout).into(),
                        widgets: with_ai_default(choice.widgets, ai_configured),
                        preset: choice.preset,
                        used: choice.used,
                        showing: shown
                            .map(|shown| shown.preset.clone())
                            .filter(|preset| !preset.is_empty()),
                        area: shown.and_then(|shown| {
                            Area::from_frame(shown.area, cfg!(target_os = "macos"))
                        }),
                        fallback: shown.and_then(|shown| shown.fallback.clone()),
                        main: shown.is_some_and(|shown| shown.main),
                        kind: shown.map(|shown| shown.kind),
                        sides: showing
                            .iter()
                            .filter(|shown| &shown.id == id)
                            .filter_map(|shown| shown.side)
                            .collect(),
                        notch_width: shown
                            .map(|shown| shown.notch_width)
                            .filter(|width| *width > 0.0),
                    }
                })
                .collect();
            let (bar_presets, preset_problems) = catalogue_status(&bar_presets::current());
            Ok(Status {
                enabled: saved.enabled,
                #[cfg(target_os = "macos")]
                menu_bar_auto_hide: menu_bar_auto_hide(),
                #[cfg(not(target_os = "macos"))]
                menu_bar_auto_hide: false,
                displays,
                kept_displays: kept
                    .iter()
                    .filter_map(|id| {
                        saved.displays.get(id).map(|choice| KeptDisplay {
                            id: id.clone(),
                            name: choice.name.clone().unwrap_or_else(|| id.clone()),
                            preset: choice.preset.clone(),
                            built_in: choice.built_in,
                            kind: choice.kind.clone(),
                        })
                    })
                    .collect(),
                kept,
                preset: preset::active_name(&saved.preset, &saved.presets).into(),
                presets: preset::entries(&saved.presets),
                layout_notice: saved.layout_notice,
                bar_presets,
                preset_problems,
                rules: saved.rules,
                shared: saved.shared,
                created,
            })
        })
        .await
        .map_err(|error| error.to_string())?
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = (
            enabled,
            open_menu_bar_settings,
            display,
            preset,
            forget,
            layout_notice,
            rules,
            preset_file,
            shared,
        );
        Ok(unavailable())
    }
}

/// What Settings reads on a system that can't show the bar.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn unavailable() -> Status {
    Status {
        enabled: false,
        menu_bar_auto_hide: false,
        displays: Vec::new(),
        kept: Vec::new(),
        kept_displays: Vec::new(),
        preset: preset::DEFAULT_NAME.into(),
        presets: preset::entries(&BTreeMap::new()),
        layout_notice: LayoutNoticeSettings::default(),
        bar_presets: Vec::new(),
        preset_problems: Vec::new(),
        rules: Rules::default(),
        shared: super::capsules::Shared::new(),
        created: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BarSettings, DisplayChange, DisplayKind, WidgetSetting, bar_presets, stored_layout,
        with_ai_default,
    };
    use crate::runtime::{config::ConfigStore, settings};
    use serde_json::json;

    #[test]
    fn a_display_s_old_layout_picks_its_preset_until_it_chooses_one() {
        use crate::bar::bar_presets::{DisplayKind, current};
        let catalogue = current();
        let mut settings: BarSettings = serde_json::from_value(json!({
            "displays": {
                "left": { "layout": "rail-left" },
                "wide": { "layout": "", "preset": "strip" },
                "new": {}
            }
        }))
        .unwrap();
        let id = |settings: &BarSettings, key: &str, size| {
            settings
                .display_preset(
                    &catalogue,
                    &settings.displays[key],
                    DisplayKind::External,
                    size,
                )
                .id
                .clone()
        };
        assert_eq!(id(&settings, "left", (2560.0, 1440.0)), "left-rail");
        assert_eq!(id(&settings, "wide", (3440.0, 1440.0)), "strip");
        assert_eq!(id(&settings, "new", (3440.0, 1440.0)), "islands");
        assert_eq!(id(&settings, "new", (2560.0, 1440.0)), "outer-rail");
        settings.displays.get_mut("left").unwrap().preset = Some("frame".into());
        assert_eq!(id(&settings, "left", (2560.0, 1440.0)), "frame");
        assert!(settings.migration(|_| false).overrides.is_empty());
        settings.displays.get_mut("left").unwrap().preset = None;
        let migration = settings.migration(|_| false);
        assert_eq!(migration.overrides.keys().collect::<Vec<_>>(), ["left"]);
    }

    #[test]
    fn the_overview_counts_y_downwards_on_every_system() {
        use super::Area;
        let above = Area::from_frame([840.0, 1440.0, 3440.0, 1440.0], true).unwrap();
        assert_eq!((above.x, above.y), (840.0, -2880.0));
        let below = Area::from_frame([0.0, 1440.0, 2560.0, 1440.0], false).unwrap();
        assert_eq!(below.y, 1440.0);
        assert_eq!(Area::from_frame([0.0; 4], false), None);
    }

    #[test]
    fn shared_capsule_settings_merge_and_clear() {
        let mut bar = BarSettings::default();
        let change = |settings: Option<serde_json::Value>| {
            serde_json::from_value::<super::SharedChange>(
                json!({ "capsule": "aiUsage", "settings": settings }),
            )
            .unwrap()
        };
        bar.change_shared(change(Some(json!({ "intervalMinutes": 10 }))));
        bar.change_shared(change(Some(json!({ "display": "lowest" }))));
        assert_eq!(
            serde_json::Value::Object(bar.shared["aiUsage"].clone()),
            json!({ "intervalMinutes": 10, "display": "lowest" })
        );
        bar.change_shared(change(None));
        assert!(bar.shared.is_empty());
    }

    #[test]
    fn a_display_remembers_the_presets_it_used_before() {
        let mut bar = BarSettings::default();
        for preset in ["strip", "frame", "islands", "outer-rail", "strip", ""] {
            bar.change(DisplayChange {
                id: "dell".into(),
                preset: Some(preset.into()),
                ..DisplayChange::default()
            });
        }
        let dell = &bar.displays["dell"];
        assert_eq!(dell.preset, None, "following the rule again");
        assert_eq!(dell.used, ["strip", "outer-rail", "islands"]);
    }

    #[test]
    fn the_page_learns_which_capsules_a_preset_overrides() {
        let mut presets = crate::bar::bar_presets::built_ins();
        let mut fields = toml::Table::new();
        fields.insert("intervalMinutes".into(), toml::Value::Integer(5));
        presets[1].preset.overrides.insert("aiUsage".into(), fields);
        presets[1]
            .preset
            .overrides
            .insert("clock".into(), toml::Table::new());
        let catalogue = crate::bar::bar_presets::Catalogue {
            presets,
            problems: Vec::new(),
        };
        let (presets, _) = super::catalogue_status(&catalogue);
        assert!(presets[0].overridden.is_empty());
        assert_eq!(
            presets[1].overridden,
            ["aiUsage"],
            "an empty table overrides nothing"
        );
        assert_eq!(
            presets[1].overrides["aiUsage"]["intervalMinutes"], 5,
            "the page shows the preset's own value"
        );
        assert!(!presets[1].overrides.contains_key("clock"));
    }

    #[test]
    fn the_page_lists_every_preset_and_each_skipped_file() {
        let catalogue = crate::bar::bar_presets::Catalogue {
            presets: crate::bar::bar_presets::built_ins(),
            problems: vec![crate::bar::bar_presets::Problem {
                file: "notch.toml".into(),
                message: "Reserved".into(),
            }],
        };
        let (presets, problems) = super::catalogue_status(&catalogue);
        assert_eq!(presets.len(), 12);
        assert_eq!(presets[0].name, "Notch");
        assert!(presets[0].built_in);
        assert_eq!(
            presets[0].capsules,
            [
                "frontApp",
                "aiUsage",
                "workspaces",
                "battery",
                "volume",
                "clock"
            ],
            "each capsule once, in bar order"
        );
        assert_eq!(problems[0].file, "notch.toml");
    }

    #[test]
    fn rules_and_display_presets_are_saved_only_when_chosen() {
        let saved = serde_json::to_value(BarSettings::default()).unwrap();
        assert!(saved.get("rules").is_none());
        let settings: BarSettings = serde_json::from_value(json!({
            "rules": { "external": "left-rail" },
            "displays": { "a": { "preset": "frame" } }
        }))
        .unwrap();
        assert_eq!(settings.rules.external, "left-rail");
        assert_eq!(settings.rules.notched, "notch");
        let saved = serde_json::to_value(&settings).unwrap();
        assert_eq!(saved["displays"]["a"]["preset"], "frame");
        assert_eq!(saved["rules"]["external"], "left-rail");
    }

    #[test]
    fn the_bar_is_opt_in_and_uses_shared_settings() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        let load = || {
            settings::resolve(&store, "bar")
                .and_then(|value| serde_json::from_value::<BarSettings>(value).ok())
                .unwrap_or_default()
        };
        assert!(!load().enabled);
        settings::save(&store, "bar", json!({"enabled": true})).unwrap();
        assert!(load().enabled);
        assert!(settings::check_settings(&json!({"bar": {"enabled": "on"}})).is_err());
    }

    #[test]
    fn the_ai_widget_shows_once_providers_are_added_unless_the_display_chose() {
        let ai = |widgets: &[WidgetSetting]| {
            widgets
                .iter()
                .find(|widget| widget.id == "ai")
                .map(|widget| widget.enabled)
        };
        assert_eq!(ai(&with_ai_default(Vec::new(), false)), None);
        assert_eq!(ai(&with_ai_default(Vec::new(), true)), Some(true));
        let chosen = vec![WidgetSetting {
            id: "ai".into(),
            enabled: false,
        }];
        assert_eq!(ai(&with_ai_default(chosen, true)), Some(false));
    }

    #[test]
    fn each_display_keeps_its_own_layout_and_widgets() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        let mut bar = BarSettings::default();
        bar.change(DisplayChange {
            id: "external".into(),
            layout: Some("rail-left".into()),
            widgets: Some(vec![
                WidgetSetting {
                    id: "clock".into(),
                    enabled: false,
                },
                WidgetSetting {
                    id: "workspaces".into(),
                    enabled: true,
                },
            ]),
            preset: None,
        });
        bar.change(DisplayChange {
            id: "external".into(),
            layout: Some("centre-wing".into()),
            widgets: None,
            preset: None,
        });
        bar.change(DisplayChange {
            id: "built-in".into(),
            ..DisplayChange::default()
        });
        settings::save(&store, "bar", serde_json::to_value(&bar).unwrap()).unwrap();
        let loaded: BarSettings =
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap();
        assert_eq!(loaded, bar);
        assert_eq!(loaded.displays["external"].layout, "centre-wing");
        assert_eq!(
            stored_layout(&loaded.displays["external"].layout),
            "centre-wing"
        );
        assert_eq!(loaded.displays["external"].widgets.len(), 2);
        assert_eq!(loaded.displays["built-in"].layout, "");
        assert!(
            settings::check_settings(&json!({"bar": {"displays": {"x": {"layout": 3}}}})).is_err()
        );
    }

    #[test]
    fn a_unique_name_recovers_bar_settings_after_the_display_id_changes() {
        let mut bar = BarSettings::default();
        let change = |id: &str, layout: &str| DisplayChange {
            id: id.into(),
            layout: Some(layout.into()),
            widgets: None,
            preset: None,
        };
        bar.change_connected(
            change("old", "rail-left"),
            &[("old".into(), "Studio".into(), false)],
        )
        .unwrap();
        let screens = [
            ("new".into(), "Studio".into(), false),
            ("other".into(), "Studio".into(), false),
        ];
        assert!(bar.saved_key("new", &screens).is_none());
        assert_eq!(bar.choice("new", &screens[..1]).layout, "rail-left");
        bar.change_connected(change("new", "rail-right"), &screens[..1])
            .unwrap();
        assert!(!bar.displays.contains_key("old"));
        assert_eq!(bar.choice("new", &screens).layout, "rail-right");
        assert!(
            bar.change_connected(change("old", "rail-left"), &screens)
                .is_err()
        );
    }

    #[test]
    fn used_before_changes_the_preset_of_a_display_that_is_not_connected() {
        let mut bar = BarSettings::default();
        let pick = |id: &str| DisplayChange {
            id: id.into(),
            preset: Some("islands".into()),
            ..DisplayChange::default()
        };
        bar.change_connected(
            pick("macbook"),
            &[("macbook".into(), "MacBook Pro".into(), true)],
        )
        .unwrap();
        bar.change_connected(
            DisplayChange {
                preset: Some("notch".into()),
                ..pick("macbook")
            },
            &[],
        )
        .unwrap();
        assert_eq!(bar.displays["macbook"].preset.as_deref(), Some("notch"));
        assert!(bar.change_connected(pick("never-seen"), &[]).is_err());
    }

    #[test]
    fn a_display_can_choose_a_preset_and_go_back_to_its_rule() {
        let mut bar = BarSettings::default();
        let pick = |preset: &str| DisplayChange {
            id: "dell".into(),
            preset: Some(preset.into()),
            ..DisplayChange::default()
        };
        bar.change(DisplayChange {
            id: "dell".into(),
            layout: Some("rail-left".into()),
            ..DisplayChange::default()
        });
        bar.change(pick("islands"));
        assert_eq!(bar.displays["dell"].preset.as_deref(), Some("islands"));
        assert_eq!(bar.displays["dell"].layout, "", "the old layout gives way");
        assert_eq!(bar.kept(&[]), ["dell"], "kept while unplugged");
        let catalogue = bar_presets::current();
        let chosen = |bar: &BarSettings| {
            bar.display_preset(
                &catalogue,
                &bar.displays["dell"],
                DisplayKind::External,
                (2560.0, 1440.0),
            )
            .id
            .clone()
        };
        assert_eq!(chosen(&bar), "islands");
        bar.change(pick(""));
        assert_eq!(bar.displays["dell"].preset, None);
        assert_eq!(chosen(&bar), "outer-rail", "Follow rule");
    }

    #[test]
    fn a_macbook_with_capsules_saved_before_presets_gets_notch() {
        // The settings a notched MacBook saved before presets: the built-in
        // display kept the capsule layout, which drew capsules either side of
        // the camera.
        let bar: BarSettings = serde_json::from_value(serde_json::json!({
            "enabled": true,
            "preset": "",
            "displays": {
                "built-in": {
                    "layout": "capsules",
                    "name": "Built-in Retina Display",
                    "widgets": [{ "id": "cpu", "enabled": true }]
                },
                "hisense": { "layout": "auto", "widgets": [], "name": "HISENSE" }
            }
        }))
        .unwrap();
        let catalogue = bar_presets::current();
        let shown = bar.display_preset(
            &catalogue,
            &bar.displays["built-in"],
            DisplayKind::NotchedBuiltIn,
            (1512.0, 982.0),
        );
        assert_eq!(shown.id, "notch");
        let migration = bar.migration(|key| key == "built-in");
        let own = &migration.overrides["built-in"];
        let preset = migration.presets.iter().find(|entry| &entry.id == own);
        assert_eq!(preset.unwrap().preset.based_on.as_deref(), Some("notch"));
    }

    #[test]
    fn changing_a_rule_takes_effect_over_a_layout_saved_before_presets() {
        let mut bar: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": {
                "built-in": { "layout": "capsules", "kind": "notched" },
                "dell": { "layout": "rail-left", "kind": "external" },
                "air": { "layout": "rail-right", "kind": "notched" },
                "studio": { "layout": "rail-left", "kind": "external" }
            }
        }))
        .unwrap();
        let catalogue = bar_presets::current();
        let shown = |bar: &BarSettings, id: &str, kind| {
            bar.display_preset(&catalogue, &bar.displays[id], kind, (1512.0, 982.0))
                .id
                .clone()
        };
        assert_eq!(
            shown(&bar, "built-in", DisplayKind::NotchedBuiltIn),
            "notch"
        );
        bar.change_rules(bar_presets::Rules {
            notched: "left-rail".into(),
            ..bar_presets::Rules::default()
        });
        assert_eq!(
            shown(&bar, "built-in", DisplayKind::NotchedBuiltIn),
            "left-rail"
        );
        assert_eq!(
            bar.displays["dell"].layout, "rail-left",
            "other kinds keep theirs"
        );
        assert_eq!(
            bar.displays["air"].layout, "rail-right",
            "a same-kind layout that gave another preset than the old rule stays"
        );
        assert_eq!(
            shown(&bar, "air", DisplayKind::NotchedBuiltIn),
            "right-rail"
        );
        bar.change_rules(bar_presets::Rules {
            notched: "left-rail".into(),
            external: "islands".into(),
            ..bar_presets::Rules::default()
        });
        assert_eq!(
            bar.displays["studio"].layout, "rail-left",
            "a layout that gave another preset than the old rule stays"
        );
        assert_eq!(shown(&bar, "studio", DisplayKind::External), "left-rail");
    }

    #[test]
    fn forgetting_a_display_deletes_its_bar_settings() {
        let mut bar = BarSettings::default();
        for id in ["external", "built-in", "plain"] {
            bar.change(DisplayChange {
                id: id.into(),
                layout: (id != "plain").then(|| "rail-left".into()),
                widgets: None,
                preset: None,
            });
        }
        assert_eq!(bar.kept(&["built-in"]), ["external"]);
        bar.forget("external");
        assert!(!bar.displays.contains_key("external"));
        assert!(bar.kept(&["built-in"]).is_empty());
        assert!(bar.displays.contains_key("built-in"));
    }

    #[test]
    fn every_display_seen_is_listed_once_it_is_gone_and_a_built_in_one_is_marked() {
        let mut bar = BarSettings::default();
        let connected = |ids: &[&str]| -> Vec<(String, String, bool)> {
            ids.iter()
                .map(|id| ((*id).to_owned(), format!("{id} display"), false))
                .collect()
        };
        let office = connected(&["macbook", "left", "right"]);
        let kind = |id: &str| {
            Some(if id == "macbook" {
                "notched"
            } else {
                "external"
            })
        };
        assert!(bar.remember(&office, kind));
        assert!(!bar.remember(&office, kind), "only once");
        assert_eq!(bar.displays["macbook"].kind.as_deref(), Some("notched"));
        assert!(bar.displays["macbook"].built_in);
        assert!(!bar.displays["left"].built_in);
        assert!(bar.kept(&["macbook", "left", "right"]).is_empty());
        assert_eq!(bar.kept(&["left", "right"]), ["macbook"], "closed");
        assert_eq!(
            bar.choice("left", &office).preset,
            None,
            "still follows its rule"
        );
    }

    #[test]
    fn an_unknown_stored_layout_reports_auto() {
        assert_eq!(stored_layout("rail-right"), "rail-right");
        assert_eq!(stored_layout("wings"), "capsules");
        for stored in ["", "auto", "sideways"] {
            assert_eq!(stored_layout(stored), "auto");
        }
    }

    #[test]
    fn presets_save_to_shared_settings_and_default_is_never_stored() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        let mut bar = BarSettings::default();
        assert_eq!(bar.active_preset(), crate::bar::preset::Preset::default());
        bar.change_preset(
            serde_json::from_value(json!({
                "save": {"name": "Night", "values": {"theme": "black"}},
                "select": "Night",
            }))
            .unwrap(),
        )
        .unwrap();
        settings::save(&store, "bar", serde_json::to_value(&bar).unwrap()).unwrap();
        let loaded: BarSettings =
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap();
        assert_eq!(loaded, bar);
        assert_eq!(loaded.active_preset().theme, "black");
        assert!(!loaded.presets.contains_key("Default"));
        assert!(
            settings::check_settings(&json!({"bar": {"presets": {"x": {"capH": "tall"}}}}))
                .is_err()
        );
    }

    #[test]
    fn a_bar_saved_before_layout_notices_shows_them_and_keeps_a_later_choice() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        let load = || -> BarSettings {
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap()
        };
        settings::save(&store, "bar", json!({"enabled": true})).unwrap();
        let mut bar = load();
        assert!(bar.layout_notice.enabled);
        bar.layout_notice = serde_json::from_value(json!({
            "enabled": false, "style": "all", "stayMs": 1800,
        }))
        .unwrap();
        settings::save(&store, "bar", serde_json::to_value(&bar).unwrap()).unwrap();
        assert_eq!(load(), bar);
        assert!(
            settings::check_settings(&json!({"bar": {"layoutNotice": {"style": "loud"}}})).is_err()
        );
    }

    #[test]
    fn a_widget_without_a_choice_shows() {
        let parsed: WidgetSetting = serde_json::from_value(json!({"id": "clock"})).unwrap();
        assert!(parsed.enabled);
    }

    #[test]
    fn the_capture_gallery_layout_reaches_the_bar_after_nimble_upgrades_its_settings() {
        use crate::bar::layout::Layout;
        use crate::runtime::RuntimeState;

        let app_config = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let folder = crate::runtime::config::default_folder(home.path());
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.toml");
        std::fs::write(
            &path,
            "version = 1\n\n[bar]\nenabled = true\n\n[highlight]\nenabled = true\ncolor = \"#ff0000\"\nwidth = 8\nplacement = \"outside\"\n",
        )
        .unwrap();
        let open = || {
            RuntimeState::open_in(
                app_config.path().into(),
                data.path().into(),
                data.path().into(),
                &folder,
            )
        };
        let id = "EEBC8EBB-1747-4179-8CB3-7038F756154C";
        let connected = [(id.to_string(), "Display".to_string(), false)];
        let layout_at_launch = || {
            let runtime = open();
            let saved: BarSettings = runtime
                .setting("bar")
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default();
            assert!(saved.enabled);
            Layout::resolve(&saved.choice(id, &connected).layout)
        };
        assert_eq!(layout_at_launch(), Layout::Capsules);
        for wanted in [Layout::Full, Layout::RailLeft, Layout::CentreWing] {
            let current = std::fs::read_to_string(&path).unwrap();
            let next = crate::test_build::bar_layout_settings(&current, id, wanted.name()).unwrap();
            std::fs::write(&path, next).unwrap();
            assert_eq!(layout_at_launch(), wanted);
        }
    }
}
