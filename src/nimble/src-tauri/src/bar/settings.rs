#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::bar_presets::{self, Catalogue, DisplayKind, Edge, Entry, Rules};
use super::layout::Layout;
use super::notice::LayoutNoticeSettings;
use super::preset::{self, Preset};
use super::styles::{self, Style};
use crate::runtime::known_displays::display_label;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_text"
    )]
    #[schemars(with = "Option<String>")]
    pub position: Option<String>,
}

fn lenient_text<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::String(text) => Some(text),
        _ => None,
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Source<'a> {
    Shipped(&'static Style),
    File(&'a Entry),
}

impl Source<'_> {
    pub fn id(&self) -> &str {
        match self {
            Self::Shipped(style) => style.id,
            Self::File(entry) => &entry.id,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Resolved<'a> {
    pub source: Source<'a>,
    pub position: Edge,
    pub arrangement: Option<Layout>,
    pub explicit: bool,
}

fn lookup<'a>(
    id: &str,
    wanted: Option<Edge>,
    catalogue: &'a Catalogue,
) -> Option<(Source<'a>, Edge)> {
    if let Some(style) = styles::get(id) {
        return Some((Source::Shipped(style), style.position(wanted)));
    }
    if let Some(entry) = catalogue.get(id).filter(|entry| !entry.built_in) {
        let edge = entry.preset.bars.first().map_or(Edge::Top, |bar| bar.edge);
        return Some((Source::File(entry), edge));
    }
    styles::alias(id).map(|(style, position)| {
        (
            Source::Shipped(style),
            style.position(wanted.or(Some(position))),
        )
    })
}

fn main_layout(stored: &str) -> Option<Layout> {
    match stored {
        "capsules" | "wings" => Some(Layout::Capsules),
        "full" => Some(Layout::Full),
        "centre-wing" => Some(Layout::CentreWing),
        "rail-left" => Some(Layout::RailLeft),
        "rail-right" => Some(Layout::RailRight),
        _ => None,
    }
}

pub fn display_kind(built_in: bool, notched: bool) -> DisplayKind {
    if notched {
        DisplayKind::NotchedBuiltIn
    } else if built_in {
        DisplayKind::BuiltIn
    } else {
        DisplayKind::External
    }
}

pub fn display_kind_name(kind: DisplayKind, (width, height): (f64, f64)) -> &'static str {
    if kind != DisplayKind::NotchedBuiltIn && bar_presets::is_ultrawide(width, height) {
        return "ultrawide";
    }
    match kind {
        DisplayKind::NotchedBuiltIn => "notched",
        DisplayKind::BuiltIn => "builtin",
        DisplayKind::External => "external",
    }
}

pub(super) fn default_for<'a>(
    kind: DisplayKind,
    size: (f64, f64),
    rules: &Rules,
    catalogue: &'a Catalogue,
) -> (Source<'a>, Edge) {
    let defaults = Rules::default();
    let rule = |rules: &Rules| match kind {
        DisplayKind::NotchedBuiltIn => rules.notched.clone(),
        DisplayKind::BuiltIn => rules.builtin.clone(),
        DisplayKind::External => rules.external.clone(),
    };
    let ultrawide = (display_kind_name(kind, size) == "ultrawide").then(|| rules.ultrawide.clone());
    ultrawide
        .into_iter()
        .chain([rule(rules), rule(&defaults)])
        .find_map(|rule| {
            let (id, position) = styles::split_rule(&rule);
            lookup(id, position, catalogue)
        })
        .unwrap_or((Source::Shipped(styles::nimble()), Edge::Top))
}

pub(super) fn resolve_display<'a>(
    choice: &DisplaySettings,
    kind: DisplayKind,
    size: (f64, f64),
    rules: &Rules,
    catalogue: &'a Catalogue,
) -> Resolved<'a> {
    let wanted = choice.position.as_deref().and_then(styles::parse_position);
    let own = choice
        .preset
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .and_then(|id| lookup(id, wanted, catalogue));
    if let Some((source, position)) = own {
        return Resolved {
            source,
            position,
            arrangement: None,
            explicit: true,
        };
    }
    if let Some(layout) = main_layout(&choice.layout) {
        let position = match layout {
            Layout::RailLeft => Edge::Left,
            Layout::RailRight => Edge::Right,
            _ => Edge::Top,
        };
        return Resolved {
            source: Source::Shipped(styles::nimble()),
            position,
            arrangement: matches!(layout, Layout::Full | Layout::CentreWing).then_some(layout),
            explicit: true,
        };
    }
    let (source, position) = default_for(kind, size, rules, catalogue);
    Resolved {
        source,
        position,
        arrangement: None,
        explicit: false,
    }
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

pub fn what_shows(
    widgets: &[WidgetSetting],
    style: &Style,
    ai_configured: bool,
) -> Vec<WidgetSetting> {
    let own = if widgets.is_empty() {
        style
            .default_capsules
            .iter()
            .map(|id| WidgetSetting {
                id: (*id).into(),
                enabled: true,
            })
            .collect()
    } else {
        widgets.to_vec()
    };
    let mut shown: Vec<WidgetSetting> = Vec::new();
    for widget in with_ai_default(own, ai_configured) {
        if styles::draws(&widget.id) && !shown.iter().any(|seen| seen.id == widget.id) {
            shown.push(widget);
        }
    }
    for id in styles::CAPSULES {
        if styles::draws(id) && !shown.iter().any(|seen| seen.id == id) {
            shown.push(WidgetSetting {
                id: id.into(),
                enabled: style.shows_by_default(id),
            });
        }
    }
    shown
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
            entry.layout.clear();
            entry.position = None;
            entry.preset = (!preset.is_empty()).then_some(preset);
        }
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
                    settings.rules = rules;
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
        BarSettings, DisplayChange, DisplayKind, DisplaySettings, Resolved, WidgetSetting,
        bar_presets, resolve_display, stored_layout, what_shows, with_ai_default,
    };
    use crate::bar::bar_presets::{Catalogue, Edge, Entry};
    use crate::bar::layout::Layout;
    use crate::bar::styles;
    use crate::runtime::{config::ConfigStore, settings};
    use serde_json::json;

    fn resolved<'a>(
        settings: &BarSettings,
        catalogue: &'a Catalogue,
        choice: serde_json::Value,
        kind: DisplayKind,
        size: (f64, f64),
    ) -> Resolved<'a> {
        let choice: DisplaySettings = serde_json::from_value(choice).unwrap();
        resolve_display(&choice, kind, size, &settings.rules, catalogue)
    }

    fn named(resolved: &Resolved<'_>) -> (String, Edge, bool) {
        (
            resolved.source.id().to_string(),
            resolved.position,
            resolved.explicit,
        )
    }

    const EXTERNAL: (DisplayKind, (f64, f64)) = (DisplayKind::External, (3840.0, 2160.0));

    #[test]
    fn a_layout_saved_on_main_is_an_explicit_nimble_choice() {
        let bar = BarSettings::default();
        let catalogue = Catalogue::default();
        let (kind, size) = EXTERNAL;
        let capsules = resolved(&bar, &catalogue, json!({"layout": "capsules"}), kind, size);
        assert_eq!(named(&capsules), ("nimble".into(), Edge::Top, true));
        assert_eq!(capsules.arrangement, None);
        let right = resolved(
            &bar,
            &catalogue,
            json!({"layout": "rail-right"}),
            kind,
            size,
        );
        assert_eq!(named(&right), ("nimble".into(), Edge::Right, true));
        let full = resolved(&bar, &catalogue, json!({"layout": "full"}), kind, size);
        assert_eq!(named(&full), ("nimble".into(), Edge::Top, true));
        assert_eq!(full.arrangement, Some(Layout::Full));
        let wing = resolved(
            &bar,
            &catalogue,
            json!({"layout": "centre-wing"}),
            kind,
            size,
        );
        assert_eq!(wing.arrangement, Some(Layout::CentreWing));
    }

    #[test]
    fn a_display_without_a_choice_follows_the_default_for_its_kind() {
        let mut bar = BarSettings::default();
        let catalogue = Catalogue::default();
        for (choice, kind, size) in [
            (json!({"layout": "auto"}), EXTERNAL.0, EXTERNAL.1),
            (json!({}), DisplayKind::External, (5120.0, 1440.0)),
            (
                json!({"layout": "bottom"}),
                DisplayKind::BuiltIn,
                (1920.0, 1200.0),
            ),
            (json!({}), DisplayKind::NotchedBuiltIn, (1512.0, 982.0)),
        ] {
            let used = resolved(&bar, &catalogue, choice.clone(), kind, size);
            assert_eq!(
                named(&used),
                ("nimble".into(), Edge::Top, false),
                "{choice}"
            );
        }
        bar.rules.external = "outer-rail".into();
        bar.rules.ultrawide = "islands".into();
        let (kind, size) = EXTERNAL;
        let external = resolved(&bar, &catalogue, json!({}), kind, size);
        assert_eq!(named(&external), ("rail".into(), Edge::Outer, false));
        let wide = resolved(&bar, &catalogue, json!({}), kind, (5120.0, 1440.0));
        assert_eq!(
            named(&wide),
            ("rail".into(), Edge::Outer, false),
            "Islands has not shipped, so the external rule applies"
        );
        bar.rules.external = "strip:bottom".into();
        let strip = resolved(&bar, &catalogue, json!({}), kind, size);
        assert_eq!(named(&strip), ("strip".into(), Edge::Bottom, false));
        bar.rules.external = "deleted".into();
        let missing = resolved(&bar, &catalogue, json!({}), kind, size);
        assert_eq!(named(&missing), ("nimble".into(), Edge::Top, false));
    }

    #[test]
    fn a_chosen_preset_and_position_win_and_old_ids_are_read_as_aliases() {
        let bar = BarSettings::default();
        let catalogue = Catalogue {
            presets: vec![Entry {
                id: "studio".into(),
                built_in: false,
                preset: bar_presets::BarPreset {
                    bars: vec![bar_presets::Bar {
                        edge: Edge::Bottom,
                        ..bar_presets::Bar::default()
                    }],
                    ..bar_presets::BarPreset::default()
                },
            }],
            problems: Vec::new(),
        };
        let (kind, size) = EXTERNAL;
        let pick = |choice| named(&resolved(&bar, &catalogue, choice, kind, size));
        assert_eq!(
            pick(json!({"preset": "outer-rail"})),
            ("rail".into(), Edge::Outer, true)
        );
        assert_eq!(
            pick(json!({"preset": "rail", "position": "right"})),
            ("rail".into(), Edge::Right, true)
        );
        assert_eq!(
            pick(json!({"preset": "rail", "position": "sideways"})),
            ("rail".into(), Edge::Outer, true),
            "an unknown position gives the preset's default"
        );
        assert_eq!(
            pick(json!({"preset": "strip", "position": "left"})),
            ("strip".into(), Edge::Top, true),
            "a position the preset does not offer gives its default"
        );
        assert_eq!(
            pick(json!({"preset": "left-rail", "position": "right"})),
            ("rail".into(), Edge::Right, true)
        );
        assert_eq!(
            pick(json!({"preset": "studio", "position": "top"})),
            ("studio".into(), Edge::Bottom, true),
            "a file sets its own position"
        );
        assert_eq!(
            pick(json!({"preset": "islands", "layout": ""})),
            ("nimble".into(), Edge::Top, false),
            "a preset that has not shipped follows the default"
        );
        assert_eq!(
            pick(json!({"preset": "", "layout": "rail-left"})),
            ("nimble".into(), Edge::Left, true)
        );
    }

    #[test]
    fn a_file_saved_by_an_earlier_build_still_loads_and_keeps_the_bar_on() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        settings::save(
            &store,
            "bar",
            json!({
                "enabled": true,
                "displays": {
                    "built-in": {
                        "layout": "capsules",
                        "builtIn": true,
                        "kind": "notched",
                        "used": ["strip", "outer-rail"],
                        "position": 3
                    }
                }
            }),
        )
        .unwrap();
        let value = settings::resolve(&store, "bar").unwrap();
        assert!(settings::check_settings(&json!({ "bar": value.clone() })).is_ok());
        let loaded: BarSettings = serde_json::from_value(value).unwrap();
        assert!(loaded.enabled);
        assert_eq!(loaded.displays["built-in"].layout, "capsules");
        assert_eq!(loaded.displays["built-in"].position, None);
        let saved = serde_json::to_value(&loaded).unwrap();
        for gone in ["builtIn", "kind", "used", "position"] {
            assert!(saved["displays"]["built-in"].get(gone).is_none(), "{gone}");
        }
    }

    #[test]
    fn choosing_a_preset_replaces_the_layout_and_the_default_clears_it_but_keeps_capsules() {
        let mut bar = BarSettings::default();
        let catalogue = Catalogue::default();
        bar.change(DisplayChange {
            id: "dell".into(),
            layout: Some("rail-left".into()),
            widgets: Some(vec![WidgetSetting {
                id: "cpu".into(),
                enabled: false,
            }]),
            ..DisplayChange::default()
        });
        bar.displays.get_mut("dell").unwrap().position = Some("right".into());
        bar.change(DisplayChange {
            id: "dell".into(),
            preset: Some("strip".into()),
            ..DisplayChange::default()
        });
        let dell = &bar.displays["dell"];
        assert_eq!(dell.preset.as_deref(), Some("strip"));
        assert_eq!(dell.layout, "", "the old layout gives way");
        assert_eq!(dell.position, None);
        let (kind, size) = EXTERNAL;
        let used = resolve_display(dell, kind, size, &bar.rules, &catalogue);
        assert_eq!(named(&used), ("strip".into(), Edge::Top, true));
        bar.change(DisplayChange {
            id: "dell".into(),
            preset: Some(String::new()),
            ..DisplayChange::default()
        });
        let dell = &bar.displays["dell"];
        assert_eq!(dell.preset, None);
        assert_eq!(dell.widgets.len(), 1, "What shows stays");
        let used = resolve_display(dell, kind, size, &bar.rules, &catalogue);
        assert_eq!(named(&used), ("nimble".into(), Edge::Top, false));
    }

    #[test]
    fn what_shows_keeps_the_display_s_order_and_fills_in_the_preset_s_choice() {
        let strip = styles::get("strip").unwrap();
        let ids = |widgets: Vec<WidgetSetting>| -> Vec<(String, bool)> {
            widgets.into_iter().map(|w| (w.id, w.enabled)).collect()
        };
        let none = what_shows(&[], strip, false);
        let shown: Vec<_> = none
            .iter()
            .filter(|w| w.enabled)
            .map(|w| w.id.as_str())
            .collect();
        assert_eq!(shown, strip.default_capsules);
        assert_eq!(
            none.len(),
            styles::CAPSULES
                .iter()
                .filter(|id| styles::draws(id))
                .count()
        );
        let own = vec![
            WidgetSetting {
                id: "clock".into(),
                enabled: true,
            },
            WidgetSetting {
                id: "cpu".into(),
                enabled: false,
            },
            WidgetSetting {
                id: "network".into(),
                enabled: true,
            },
        ];
        let listed = ids(what_shows(&own, strip, false));
        assert_eq!(listed[0], ("clock".into(), true));
        assert_eq!(listed[1], ("cpu".into(), false));
        assert!(!listed.iter().any(|(id, _)| id == "network"), "not drawn");
        assert!(
            listed.contains(&("battery".into(), false)),
            "Strip leaves battery off"
        );
        assert!(listed.contains(&("memory".into(), true)));
        #[cfg(not(target_os = "windows"))]
        assert!(ids(what_shows(&[], strip, true)).contains(&("ai".into(), true)));
        #[cfg(target_os = "windows")]
        assert!(
            !ids(what_shows(&[], strip, true))
                .iter()
                .any(|(id, _)| id == "ai")
        );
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
        assert_eq!(settings.rules.notched, "nimble");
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
