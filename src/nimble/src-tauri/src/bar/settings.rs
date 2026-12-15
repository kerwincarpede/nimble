#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::bar_presets::{self, Catalogue, DisplayKind, Edge, Entry, Rules};
use super::notice::LayoutNoticeSettings;
use super::palettes::{self, FocusOpacity, FocusOpacityChange, PaletteChange, PaletteChoices};
use super::preset::Preset;
use super::styles::{self, Style};
use crate::runtime::known_displays::display_label;

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeColours {
    #[serde(skip_serializing_if = "PaletteChoices::empty")]
    pub palettes: PaletteChoices,
    pub dark: BTreeMap<String, String>,
    pub light: BTreeMap<String, String>,
    #[serde(
        skip_serializing_if = "FocusOpacity::empty",
        deserialize_with = "palettes::lenient_focus_opacity"
    )]
    #[schemars(with = "FocusOpacity")]
    pub focus_opacity: FocusOpacity,
}

impl ThemeColours {
    fn empty(&self) -> bool {
        self.dark.is_empty()
            && self.light.is_empty()
            && self.palettes.empty()
            && self.focus_opacity.empty()
    }

    pub(super) fn apply(&self, look: &mut Preset) {
        if let Some(selected) = self.palettes.get(&look.skin) {
            look.dark.extend(selected.dark.clone());
            look.light.extend(selected.light.clone());
        }
        for (palette, overrides) in [(&mut look.dark, &self.dark), (&mut look.light, &self.light)] {
            for (name, value) in overrides {
                if crate::manager::desk_config::is_hex_color(value) {
                    palette.insert(name.clone(), value.clone());
                }
            }
        }
    }

    pub(crate) fn accent(&self, dark: bool) -> Option<&str> {
        let palette = if dark { &self.dark } else { &self.light };
        palette
            .get("accent")
            .filter(|value| crate::manager::desk_config::is_hex_color(value))
            .map(String::as_str)
            .or_else(|| self.palettes.focus_accent(dark))
    }

    /// How strongly the focus highlight draws in the theme's colour, from 0
    /// to 100: the theme the focus follows sets it, and a highlight coloured
    /// by hand alone draws at full strength.
    pub(crate) fn focus_strength(&self, dark: bool) -> u8 {
        self.focus_opacity
            .strength(&self.palettes.focus, &self.palettes, dark)
            .unwrap_or(100)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct BarSettings {
    #[serde(skip_serializing_if = "ThemeColours::empty")]
    pub theme: ThemeColours,
    pub enabled: bool,
    pub displays: BTreeMap<String, DisplaySettings>,
    pub preset: String,
    pub presets: BTreeMap<String, Preset>,
    pub layout_notice: LayoutNoticeSettings,
    /// The preset each kind of display uses unless it chooses one. The page
    /// sets these with Make default; they can also be edited by hand.
    #[serde(skip_serializing_if = "Rules::is_default")]
    pub rules: Rules,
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
    /// A Nimble layout saved before presets, read once when settings load.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layout: String,
    /// Nimble's capsules, saved before it retired, read once when settings
    /// load.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<WidgetSetting>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_text"
    )]
    #[schemars(with = "Option<String>")]
    pub preset: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_text"
    )]
    #[schemars(with = "Option<String>")]
    pub position: Option<String>,
    /// What shows for each preset other than Nimble, by preset ID. Nimble's
    /// list is `widgets`, as on main. A preset without an entry shows its
    /// own capsules.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "lenient_shows"
    )]
    #[schemars(with = "BTreeMap<String, Vec<WidgetSetting>>")]
    pub shows: BTreeMap<String, Vec<WidgetSetting>>,
    /// Draws a notch at the top of a display without one, so the bar lays
    /// out as on a notched MacBook.
    #[serde(
        default,
        skip_serializing_if = "std::ops::Not::not",
        deserialize_with = "lenient_flag"
    )]
    #[schemars(with = "bool")]
    pub drawn_notch: bool,
}

fn lenient_flag<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(serde_json::Value::deserialize(deserializer)?
        .as_bool()
        .unwrap_or(false))
}

/// Reads `shows` without ever failing: a value that isn't a table, an entry
/// that isn't a list and a capsule Nimble can't read are left out.
fn lenient_shows<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, Vec<WidgetSetting>>, D::Error> {
    let serde_json::Value::Object(table) = serde_json::Value::deserialize(deserializer)? else {
        return Ok(BTreeMap::new());
    };
    Ok(table
        .into_iter()
        .filter_map(|(preset, list)| match list {
            serde_json::Value::Array(items) => Some((
                preset,
                items
                    .into_iter()
                    .filter_map(|item| serde_json::from_value(item).ok())
                    .collect(),
            )),
            _ => None,
        })
        .collect())
}

impl DisplaySettings {
    /// What this display shows under `preset`, as it arranged it: that
    /// preset's own entry, empty when it has none.
    pub fn widgets_for(&self, preset: &str) -> &[WidgetSetting] {
        self.shows.get(preset).map_or(&[], Vec::as_slice)
    }

    fn set_widgets_for(&mut self, preset: &str, widgets: Vec<WidgetSetting>) {
        if widgets.is_empty() {
            self.shows.remove(preset);
        } else {
            self.shows.insert(preset.to_owned(), widgets);
        }
    }

    /// This display's choice with each retired preset replaced by the theme
    /// that took its place, keeping its position and the capsules it
    /// arranged. `named` lists the presets the display rules named before,
    /// so a display that follows a rule keeps that preset's capsules.
    fn upgrade(&mut self, named: &[String]) {
        let own = self
            .preset
            .clone()
            .filter(|id| !id.trim().is_empty())
            .map(|id| {
                (
                    id,
                    self.position.as_deref().and_then(styles::parse_position),
                )
            })
            .or_else(|| {
                legacy_position(&self.layout)
                    .map(|position| (OLD_DEFAULT.to_owned(), Some(position)))
            });
        if let Some((id, wanted)) = &own
            && let Some((style, position)) = retired_choice(id, *wanted)
        {
            self.preset = Some(style.id.to_owned());
            self.position = (wanted.is_some() || position != style.default_position)
                .then(|| styles::position_name(position).to_owned());
        }
        self.layout.clear();
        let mut lists: BTreeMap<String, Vec<WidgetSetting>> = BTreeMap::new();
        let widgets = std::mem::take(&mut self.widgets);
        if !widgets.is_empty() {
            lists.insert(OLD_DEFAULT.to_owned(), widgets);
        }
        for id in styles::retired() {
            if let Some(list) = self.shows.remove(id) {
                lists.entry(id.to_owned()).or_insert(list);
            }
        }
        let mut order: Vec<&str> = own.iter().map(|(id, _)| id.as_str()).collect();
        order.extend(named.iter().map(String::as_str));
        order.push(OLD_DEFAULT);
        for id in styles::retired() {
            order.push(id);
        }
        for id in order {
            let Some((style, _)) = styles::alias(id) else {
                continue;
            };
            let Some(list) = lists.remove(id).filter(|list| !list.is_empty()) else {
                continue;
            };
            if self.shows.get(style.id).is_none_or(Vec::is_empty) {
                self.shows.insert(style.id.to_owned(), list);
            }
        }
    }
}

/// The preset every display used before themes, whose capsules were saved
/// as `widgets`.
const OLD_DEFAULT: &str = "nimble";

/// Where a Nimble layout saved before presets put the bar.
fn legacy_position(stored: &str) -> Option<Edge> {
    match stored {
        "capsules" | "wings" | "full" | "centre-wing" => Some(Edge::Top),
        "rail-left" => Some(Edge::Left),
        "rail-right" => Some(Edge::Right),
        _ => None,
    }
}

/// The theme and position that replace a retired preset `id` a display or
/// rule chose, keeping the `wanted` position when the theme offers it.
fn retired_choice(id: &str, wanted: Option<Edge>) -> Option<(&'static Style, Edge)> {
    if styles::get(id).is_some() {
        return None;
    }
    let (style, position) = styles::alias(id)?;
    Some((
        style,
        wanted
            .filter(|wanted| style.offers(*wanted))
            .unwrap_or(position),
    ))
}

/// A rule naming a retired preset, rewritten to name its theme.
fn upgraded_rule(rule: &mut String) {
    let (id, wanted) = styles::split_rule(rule);
    if let Some((style, position)) = retired_choice(id, wanted) {
        *rule = if position == style.default_position {
            style.id.to_owned()
        } else {
            format!("{}:{}", style.id, styles::position_name(position))
        };
    }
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
    if let Some(entry) = catalogue.get(id) {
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
        .unwrap_or((Source::Shipped(styles::default_style()), Edge::Top))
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
            explicit: true,
        };
    }
    let (source, position) = default_for(kind, size, rules, catalogue);
    Resolved {
        source,
        position,
        explicit: false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSetting {
    pub id: String,
    #[serde(default = "shown")]
    pub enabled: bool,
    /// Where the display puts this capsule. Missing, or anything but
    /// `start`, `centre` or `end`, leaves it in the preset's own place.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_zone"
    )]
    #[schemars(with = "Option<String>")]
    pub zone: Option<styles::Zone>,
}

fn shown() -> bool {
    true
}

fn lenient_zone<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<styles::Zone>, D::Error> {
    Ok(lenient_text(deserializer)?
        .as_deref()
        .and_then(styles::Zone::parse))
}

pub(super) fn with_ai_default(
    mut widgets: Vec<WidgetSetting>,
    ai_configured: bool,
) -> Vec<WidgetSetting> {
    if ai_configured && !widgets.iter().any(|widget| widget.id == "ai") {
        widgets.push(WidgetSetting {
            id: "ai".into(),
            enabled: true,
            zone: None,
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
                zone: None,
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
                zone: None,
            });
        }
    }
    shown
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OwnChoice {
    pub preset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<&'static str>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Using {
    pub preset: String,
    pub position: &'static str,
    pub side: &'static str,
    pub explicit: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DefaultChoice {
    pub preset: String,
    pub position: &'static str,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Shows {
    pub id: String,
    pub enabled: bool,
    /// Where it sits now.
    pub zone: styles::Zone,
    /// Where it may sit under this preset on this display.
    pub zones: Vec<styles::Zone>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Placeable {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetSummary {
    pub id: String,
    pub name: String,
    pub blurb: String,
    pub source: &'static str,
    pub positions: Vec<&'static str>,
    pub default_position: &'static str,
    pub default_capsules: Vec<String>,
    pub placeable: BTreeMap<&'static str, Placeable>,
    pub fixed_position: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BarPreview {
    pub frame: [f64; 4],
    pub display: super::Display,
}

impl BarPreview {
    pub(super) fn of(display: super::Display) -> Self {
        Self {
            frame: display.frame,
            display,
        }
    }
}

pub(super) struct Place {
    pub built_in: bool,
    pub notched: bool,
    pub size: (f64, f64),
    pub screen: crate::tiling::Rect,
    pub others: Vec<crate::tiling::Rect>,
}

pub(super) struct Described {
    pub kind: &'static str,
    /// The zones the preset draws on this display, in bar order.
    pub zones: Vec<styles::Zone>,
    pub own: Option<OwnChoice>,
    pub using: Using,
    pub rule: String,
    pub default_choice: DefaultChoice,
    pub what_shows: Vec<Shows>,
    pub differs: bool,
}

const TOP_ONLY: &str = "This desktop shows the Workspace bar only at the top.";

pub(super) fn own_choice(choice: &DisplaySettings) -> Option<OwnChoice> {
    if let Some(preset) = choice.preset.as_deref().filter(|id| !id.trim().is_empty()) {
        return Some(OwnChoice {
            preset: preset.to_owned(),
            position: choice
                .position
                .as_deref()
                .and_then(styles::parse_position)
                .map(styles::position_name),
        });
    }
    None
}

fn side_name(side: super::geometry::Side) -> &'static str {
    match side {
        super::geometry::Side::Top => "top",
        super::geometry::Side::Bottom => "bottom",
        super::geometry::Side::Left => "left",
        super::geometry::Side::Right => "right",
    }
}

fn enabled_ids(shows: &[Shows]) -> Vec<&str> {
    shows
        .iter()
        .filter(|shown| shown.enabled)
        .map(|shown| shown.id.as_str())
        .collect()
}

fn enabled_places(shows: &[Shows]) -> Vec<(&str, styles::Zone)> {
    shows
        .iter()
        .filter(|shown| shown.enabled)
        .map(|shown| (shown.id.as_str(), shown.zone))
        .collect()
}

/// One capsule as the page lists it, with the zone it was given before the
/// camera moved it, so a list sorts into bar order.
struct Listed {
    shown: Shows,
    given: styles::Zone,
}

/// `listed` zone by zone, in bar order within each.
fn in_bar_order(mut listed: Vec<Listed>) -> Vec<Shows> {
    listed.sort_by_key(|listed| (listed.shown.zone, listed.given));
    listed.into_iter().map(|listed| listed.shown).collect()
}

/// Where the camera moves a capsule given `zone` at the top of a notched
/// display: nothing sits under it, so the middle leads the end. A pill wraps
/// the camera instead, which `drawn` reports for the capsules it shows.
fn beside_camera(zone: styles::Zone, at_camera: bool) -> styles::Zone {
    if at_camera && zone == styles::Zone::Centre {
        styles::Zone::End
    } else {
        zone
    }
}

/// The zone each capsule of `bar` is drawn in on `side`.
fn drawn_zone(drawn: &[Vec<String>; 3], id: &str) -> Option<styles::Zone> {
    styles::ZONES
        .into_iter()
        .zip(drawn)
        .find(|(_, ids)| ids.iter().any(|shown| shown == id))
        .map(|(zone, _)| zone)
}

fn file_zones(at_camera: bool) -> Vec<styles::Zone> {
    styles::surface_zones(at_camera).to_vec()
}

fn file_shows(
    entry: &Entry,
    widgets: &[WidgetSetting],
    side: super::geometry::Side,
    at_camera: bool,
) -> Vec<Shows> {
    let bars = super::screens::file_bars(&entry.preset.bars, widgets, at_camera);
    let zones = file_zones(at_camera);
    let mut listed: Vec<Listed> = Vec::new();
    for (index, bar) in bars.iter().enumerate() {
        let drawn = (index == 0).then(|| super::screens::drawn(bar, side, at_camera));
        for (given, ids) in [
            (styles::Zone::Start, &bar.start),
            (styles::Zone::Centre, &bar.centre),
            (styles::Zone::End, &bar.end),
        ] {
            for id in ids {
                let id = super::screens::window_id(id);
                if styles::draws(id) && !listed.iter().any(|seen| seen.shown.id == id) {
                    listed.push(Listed {
                        shown: Shows {
                            id: id.to_owned(),
                            enabled: true,
                            zone: drawn
                                .as_ref()
                                .and_then(|drawn| drawn_zone(drawn, id))
                                .unwrap_or(given),
                            zones: zones.clone(),
                        },
                        given,
                    });
                }
            }
        }
    }
    for id in styles::CAPSULES {
        if styles::draws(id) && !listed.iter().any(|seen| seen.shown.id == id) {
            let given = styles::home_zone(id);
            listed.push(Listed {
                shown: Shows {
                    id: id.to_owned(),
                    enabled: false,
                    zone: beside_camera(given, at_camera),
                    zones: zones.clone(),
                },
                given,
            });
        }
    }
    in_bar_order(listed)
}

fn style_shows(
    widgets: &[WidgetSetting],
    style: &Style,
    ai_configured: bool,
    (position, side, at_camera): (Edge, super::geometry::Side, bool),
) -> Vec<Shows> {
    let shows = what_shows(widgets, style, ai_configured);
    let placed: Vec<(String, styles::Zone)> = shows
        .iter()
        .filter(|widget| widget.enabled)
        .map(|widget| {
            (
                widget.id.clone(),
                style.place(&widget.id, widget.zone, at_camera),
            )
        })
        .collect();
    let drawn = super::screens::drawn(&style.bar_placed(position, &placed), side, at_camera);
    let listed = shows
        .into_iter()
        .map(|widget| {
            let given = style.place(&widget.id, widget.zone, at_camera);
            let zone = widget
                .enabled
                .then(|| drawn_zone(&drawn, &widget.id))
                .flatten()
                .unwrap_or_else(|| beside_camera(given, at_camera));
            Listed {
                shown: Shows {
                    zones: style.zones(at_camera).to_vec(),
                    zone,
                    id: widget.id,
                    enabled: widget.enabled,
                },
                given,
            }
        })
        .collect();
    in_bar_order(listed)
}

fn rule_value(source: &Source<'_>, position: Edge) -> String {
    match source {
        Source::Shipped(style) => format!("{}:{}", style.id, styles::position_name(position)),
        Source::File(entry) => entry.id.clone(),
    }
}

pub(super) fn describe(
    choice: &DisplaySettings,
    saved: &BarSettings,
    catalogue: &Catalogue,
    place: &Place,
    ai_configured: bool,
) -> Described {
    let rules = &saved.rules;
    let kind = display_kind(place.built_in, place.notched);
    let resolved = resolve_display(choice, kind, place.size, rules, catalogue);
    let fallback = match resolved.source {
        Source::Shipped(style) => style.template(resolved.position).fallback,
        Source::File(entry) => entry
            .preset
            .bars
            .first()
            .map_or(bar_presets::Fallback::Left, |bar| bar.fallback),
    };
    let side =
        super::geometry::resolve_side(resolved.position, fallback, place.screen, &place.others);
    let at_top = side == super::geometry::Side::Top;
    let at_camera = at_top && (place.notched || choice.drawn_notch);
    let own = choice.widgets_for(resolved.source.id());
    let (zones, what_shows, defaults) = match resolved.source {
        Source::Shipped(style) => {
            let here = (resolved.position, side, at_camera);
            (
                style.zones(at_camera).to_vec(),
                style_shows(own, style, ai_configured, here),
                style_shows(&[], style, ai_configured, here),
            )
        }
        Source::File(entry) => (
            file_zones(at_camera),
            file_shows(entry, own, side, at_camera),
            file_shows(entry, &[], side, at_camera),
        ),
    };
    let differs = !own.is_empty() && enabled_places(&what_shows) != enabled_places(&defaults);
    let (default_source, default_position) = default_for(kind, place.size, rules, catalogue);
    Described {
        kind: display_kind_name(kind, place.size),
        zones,
        own: own_choice(choice),
        rule: rule_value(&resolved.source, resolved.position),
        using: Using {
            preset: resolved.source.id().to_owned(),
            position: styles::position_name(resolved.position),
            side: side_name(side),
            explicit: resolved.explicit,
        },
        default_choice: DefaultChoice {
            preset: default_source.id().to_owned(),
            position: styles::position_name(default_position),
        },
        what_shows,
        differs,
    }
}

fn placeable(positions: &[Edge], top_only: bool) -> BTreeMap<&'static str, Placeable> {
    positions
        .iter()
        .map(|position| {
            let ok = !top_only || *position == Edge::Top;
            (
                styles::position_name(*position),
                Placeable {
                    ok,
                    reason: (!ok).then(|| TOP_ONLY.to_owned()),
                },
            )
        })
        .collect()
}

pub(super) fn preset_summaries(catalogue: &Catalogue, top_only: bool) -> Vec<PresetSummary> {
    let shipped = styles::shipped().iter().map(|style| {
        let positions: Vec<Edge> = style.positions.to_vec();
        PresetSummary {
            id: style.id.into(),
            name: style.name.into(),
            blurb: style.blurb.into(),
            source: "shipped",
            positions: positions
                .iter()
                .map(|p| styles::position_name(*p))
                .collect(),
            default_position: styles::position_name(style.default_position),
            default_capsules: style
                .default_capsules
                .iter()
                .filter(|id| styles::draws(id))
                .map(|id| (*id).to_owned())
                .collect(),
            placeable: placeable(&positions, top_only),
            fixed_position: false,
        }
    });
    let files = catalogue.presets.iter().map(|entry| {
        let edge = entry.preset.bars.first().map_or(Edge::Top, |bar| bar.edge);
        PresetSummary {
            id: entry.id.clone(),
            name: entry.preset.name.clone(),
            blurb: String::new(),
            source: "file",
            positions: vec![styles::position_name(edge)],
            default_position: styles::position_name(edge),
            default_capsules: enabled_ids(&file_shows(
                entry,
                &[],
                super::geometry::Side::Top,
                false,
            ))
            .into_iter()
            .map(str::to_owned)
            .collect(),
            placeable: placeable(&[edge], top_only),
            fixed_position: true,
        }
    });
    shipped.chain(files).collect()
}

pub(super) fn place_of(
    id: &str,
    notched: bool,
    desk: Option<&super::registry::Desk>,
    showing: &[super::registry::Showing],
) -> Place {
    let rect = |[x, y, width, height]: [f64; 4]| {
        super::screens::rect(super::layout::Frame {
            x,
            y,
            width,
            height,
        })
    };
    if let Some(desk) = desk
        && let Some(area) = desk.areas.iter().find(|area| area.id == id)
    {
        return Place {
            built_in: area.built_in || area.notch_height > 0.0,
            notched: area.notch_height > 0.0,
            size: (area.full.width, area.full.height),
            screen: super::screens::rect(area.full),
            others: desk
                .areas
                .iter()
                .filter(|other| other.id != id)
                .map(|other| super::screens::rect(other.full))
                .collect(),
        };
    }
    let area = showing
        .iter()
        .find(|shown| shown.id == id)
        .map_or([0.0; 4], |shown| shown.area);
    Place {
        built_in: notched,
        notched,
        size: (area[2], area[3]),
        screen: rect(area),
        others: showing
            .iter()
            .filter(|shown| shown.id != id)
            .map(|shown| rect(shown.area))
            .collect(),
    }
}

pub(super) struct Inputs<'a> {
    pub id: &'a str,
    pub connected: &'a [(String, String, bool)],
    pub place: Place,
    pub saved: &'a BarSettings,
    pub catalogue: &'a Catalogue,
    pub desk: Option<&'a super::registry::Desk>,
    pub windows: &'a [super::Display],
    pub workspaces: &'a super::Workspaces,
    pub summaries: &'a [PresetSummary],
    pub ai_configured: bool,
}

pub(super) struct DisplayParts {
    pub built_in: bool,
    pub size: [f64; 2],
    pub described: Described,
    pub bars: Vec<BarPreview>,
    pub previews: BTreeMap<String, Vec<BarPreview>>,
}

pub(super) fn display_parts(inputs: &Inputs<'_>) -> DisplayParts {
    let Inputs {
        id,
        connected,
        saved,
        catalogue,
        desk,
        windows,
        workspaces,
        summaries,
        ai_configured,
        ..
    } = *inputs;
    let place = &inputs.place;
    let choice = saved.choice(id, connected);
    let mut described = describe(&choice, saved, catalogue, place, ai_configured);
    if desk.is_some_and(|desk| desk.top_only) {
        described.using.side = "top";
    }
    let desk = desk.filter(|desk| desk.areas.iter().any(|area| area.id == id));
    let live: Vec<BarPreview> = windows
        .iter()
        .filter(|display| display.id == id)
        .cloned()
        .map(BarPreview::of)
        .collect();
    let planned = |saved: &BarSettings| -> Vec<BarPreview> {
        desk.map(|desk| {
            super::screens::as_shown(desk, saved, catalogue, ai_configured, workspaces)
                .into_iter()
                .filter(|screen| screen.display.id == id)
                .map(|screen| BarPreview::of(screen.display))
                .collect()
        })
        .unwrap_or_default()
    };
    let bars = if saved.enabled && !live.is_empty() {
        live
    } else {
        planned(saved)
    };
    let previews = desk
        .map(|desk| {
            summaries
                .iter()
                .map(|summary| {
                    let bars = super::screens::preview(
                        desk,
                        saved,
                        catalogue,
                        ai_configured,
                        workspaces,
                        id,
                        &summary.id,
                    );
                    (
                        summary.id.clone(),
                        bars.into_iter()
                            .map(|screen| BarPreview::of(screen.display))
                            .collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    DisplayParts {
        built_in: place.built_in,
        size: [place.size.0, place.size.1],
        described,
        bars,
        previews,
    }
}

pub(super) fn drawn_capsules() -> Vec<&'static str> {
    styles::CAPSULES
        .into_iter()
        .filter(|id| styles::draws(id))
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayStatus {
    pub id: String,
    pub name: String,
    pub notched: bool,
    /// Why the bar shows something other than the choice, if so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// The main display.
    pub main: bool,
    pub built_in: bool,
    pub size: [f64; 2],
    pub kind: &'static str,
    /// The zones this display's preset draws, in bar order.
    pub zones: Vec<styles::Zone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<OwnChoice>,
    pub using: Using,
    pub default_choice: DefaultChoice,
    pub what_shows: Vec<Shows>,
    pub what_shows_differs: bool,
    pub bars: Vec<BarPreview>,
    pub previews: BTreeMap<String, Vec<BarPreview>>,
    /// The bar draws a notch at the top of this display; always false on a
    /// display with a real one.
    pub drawn_notch: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    menu_bar_auto_hide: bool,
    displays: Vec<DisplayStatus>,
    /// Displays that aren't connected but still have saved bar settings.
    kept: Vec<String>,
    top_only: bool,
    presets: Vec<PresetSummary>,
    capsules: Vec<&'static str>,
    palettes: PaletteChoices,
    /// The focus highlight's opacity for each theme on dark, defaults
    /// included.
    focus_opacity: palettes::FocusOpacities,
    /// The same on light, where a theme's palette may draw it stronger.
    focus_opacity_light: palettes::FocusOpacities,
    layout_notice: LayoutNoticeSettings,
    /// The preset files Nimble skipped, with why.
    preset_problems: Vec<PresetProblem>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetProblem {
    file: String,
    message: String,
}

fn problems(catalogue: &Catalogue) -> Vec<PresetProblem> {
    catalogue
        .problems
        .iter()
        .map(|problem| PresetProblem {
            file: problem.file.clone(),
            message: problem.message.clone(),
        })
        .collect()
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DisplayChange {
    id: String,
    widgets: Option<Vec<WidgetSetting>>,
    /// The bar preset for this display, or "" to follow its kind's rule.
    preset: Option<String>,
    position: Option<String>,
    reset_widgets: Option<bool>,
    drawn_notch: Option<bool>,
    #[serde(skip)]
    using: Option<String>,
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
        if let Some(position) = &change.position
            && styles::parse_position(position).is_none()
        {
            return Err("Choose top, bottom, left, right or outer side.".into());
        }
        let Some((_, name, notched)) = connected.iter().find(|(id, _, _)| id == &change.id) else {
            // A display that is not connected keeps its saved settings, which
            // can still change.
            if !self.displays.contains_key(&change.id) {
                return Err("This display is no longer connected.".into());
            }
            self.change(change);
            return Ok(());
        };
        if *notched && change.drawn_notch == Some(true) {
            return Err("This display has a notch of its own.".into());
        }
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
        // A list belongs to the preset the display uses now; choosing
        // another preset in the same request touches no list.
        let using = change.using.unwrap_or_else(|| styles::DEFAULT.into());
        if let Some(widgets) = change.widgets {
            entry.set_widgets_for(&using, widgets);
        }
        if let Some(preset) = change.preset {
            entry.position = None;
            entry.preset = (!preset.is_empty()).then_some(preset);
        }
        if let Some(position) = change.position.as_deref().and_then(styles::parse_position) {
            if entry.preset.is_none() {
                entry.preset = Some(using.clone());
            }
            entry.position = Some(styles::position_name(position).into());
        }
        if change.reset_widgets == Some(true) {
            entry.set_widgets_for(&using, Vec::new());
        }
        if let Some(drawn_notch) = change.drawn_notch {
            entry.drawn_notch = drawn_notch;
        }
    }

    fn make_default(&mut self, key: &str, kind: &str, rule: String) {
        match kind {
            "notched" => self.rules.notched = rule,
            "builtin" => self.rules.builtin = rule,
            "external" => self.rules.external = rule,
            "ultrawide" => self.rules.ultrawide = rule,
            _ => return,
        }
        if let Some(entry) = self.displays.get_mut(key) {
            entry.preset = None;
            entry.position = None;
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
                        || !choice.shows.is_empty()
                        || choice.preset.is_some()
                        || choice.drawn_notch
                        || choice.name.is_some())
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Settings saved by an earlier build, with every retired preset ID in a
    /// rule or a display's choice replaced by the theme that took its
    /// place. Each display keeps its position and the capsules it arranged.
    pub(super) fn upgraded(mut self) -> Self {
        let rules = [
            &mut self.rules.notched,
            &mut self.rules.builtin,
            &mut self.rules.external,
            &mut self.rules.ultrawide,
        ];
        let named: Vec<String> = rules
            .iter()
            .map(|rule| styles::split_rule(rule).0.to_owned())
            .collect();
        for rule in rules {
            upgraded_rule(rule);
        }
        for display in self.displays.values_mut() {
            display.upgrade(&named);
        }
        self
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(super) fn load(app: &tauri::AppHandle) -> BarSettings {
    use tauri::Manager;
    let runtime = app.state::<crate::runtime::RuntimeState>();
    let mut settings = runtime
        .setting("bar")
        .and_then(|value| serde_json::from_value::<BarSettings>(value).ok())
        .unwrap_or_default()
        .upgraded();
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
    forget: Option<String>,
    palette: Option<PaletteChange>,
    focus_opacity: Option<FocusOpacityChange>,
    layout_notice: Option<LayoutNoticeSettings>,
    set_default: Option<String>,
    reveal_presets_folder: Option<bool>,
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
            let desk = super::current_desk(&app)
                .filter(|desk| !desk.areas.is_empty())
                .or_else(super::registry::last_desk);
            let catalogue = bar_presets::current();
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            let ai_configured = super::ai_usage::configured(&app);
            #[cfg(target_os = "windows")]
            let ai_configured = false;
            let place = |id: &str| {
                let notched = connected
                    .iter()
                    .any(|(seen, _, notched)| seen == id && *notched);
                place_of(id, notched, desk.as_ref(), &showing)
            };
            if reveal_presets_folder == Some(true) {
                let folder = app
                    .state::<crate::runtime::RuntimeState>()
                    .store()
                    .folder()
                    .to_path_buf();
                crate::runtime::reveal_folder(&bar_presets::folder(&folder))?;
            }
            if enabled.is_some()
                || set_default.is_some()
                || display.is_some()
                || forget.is_some()
                || palette.is_some()
                || focus_opacity.is_some()
                || layout_notice.is_some()
            {
                let runtime = app.state::<crate::runtime::RuntimeState>();
                let mut settings = load(&app);
                if let Some(enabled) = enabled {
                    settings.enabled = enabled;
                }
                if let Some(display) = display {
                    let mut change: DisplayChange =
                        serde_json::from_value(display).map_err(|e| e.to_string())?;
                    let choice = settings.choice(&change.id, &connected);
                    let described = describe(
                        &choice,
                        &settings,
                        &catalogue,
                        &place(&change.id),
                        ai_configured,
                    );
                    change.using = Some(described.using.preset);
                    settings.change_connected(change, &connected)?;
                }
                if let Some(id) = &set_default {
                    let choice = settings.choice(id, &connected);
                    let described =
                        describe(&choice, &settings, &catalogue, &place(id), ai_configured);
                    let key = settings
                        .saved_key(id, &connected)
                        .map_or_else(|| id.clone(), str::to_owned);
                    settings.make_default(&key, described.kind, described.rule);
                }
                if let Some(id) = &forget {
                    settings.forget(id);
                }
                if let Some(palette) = palette {
                    settings.theme.palettes.choose(palette)?;
                }
                if let Some(change) = focus_opacity {
                    settings.theme.focus_opacity.set(change)?;
                }
                if let Some(layout_notice) = layout_notice {
                    settings.layout_notice = layout_notice;
                }
                let revision = runtime.set_setting(
                    "bar",
                    serde_json::to_value(settings).map_err(|e| e.to_string())?,
                )?;
                crate::runtime::announce_change(&app, &revision);
            }
            let saved = load(&app);
            Ok(build_status(&StatusInputs {
                saved: &saved,
                connected: &connected,
                showing: &showing,
                desk: desk.as_ref(),
                windows: &super::registry::windows(&app),
                workspaces: &super::registry::workspaces(&app),
                catalogue: &bar_presets::current(),
                ai_configured,
                #[cfg(target_os = "macos")]
                menu_bar_auto_hide: menu_bar_auto_hide(),
                #[cfg(not(target_os = "macos"))]
                menu_bar_auto_hide: false,
            }))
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
            forget,
            palette,
            focus_opacity,
            layout_notice,
            set_default,
            reveal_presets_folder,
        );
        Ok(unavailable())
    }
}

pub(super) struct StatusInputs<'a> {
    pub saved: &'a BarSettings,
    pub connected: &'a [(String, String, bool)],
    pub showing: &'a [super::registry::Showing],
    pub desk: Option<&'a super::registry::Desk>,
    pub windows: &'a [super::Display],
    pub workspaces: &'a super::Workspaces,
    pub catalogue: &'a Catalogue,
    pub ai_configured: bool,
    pub menu_bar_auto_hide: bool,
}

pub(super) fn build_status(inputs: &StatusInputs<'_>) -> Status {
    let StatusInputs {
        saved,
        connected,
        showing,
        desk,
        windows,
        workspaces,
        catalogue,
        ai_configured,
        menu_bar_auto_hide,
        ..
    } = *inputs;
    let top_only = desk.is_some_and(|desk| desk.top_only);
    let summaries = preset_summaries(catalogue, top_only);
    let ids: Vec<&str> = connected
        .iter()
        .filter_map(|(id, _, _)| saved.saved_key(id, connected))
        .collect();
    let kept = saved.kept(&ids);
    let displays = connected
        .iter()
        .map(|(id, name, notched)| {
            let shown = showing.iter().find(|shown| &shown.id == id);
            let parts = display_parts(&Inputs {
                id,
                connected,
                place: place_of(id, *notched, desk, showing),
                saved,
                catalogue,
                desk,
                windows,
                workspaces,
                summaries: &summaries,
                ai_configured,
            });
            DisplayStatus {
                id: id.clone(),
                name: name.clone(),
                notched: *notched,
                fallback: parts
                    .bars
                    .first()
                    .and_then(|bar| bar.display.fallback.clone())
                    .or_else(|| shown.and_then(|shown| shown.fallback.clone())),
                main: shown.is_some_and(|shown| shown.main)
                    || desk.is_some_and(|desk| {
                        desk.areas.iter().any(|area| &area.id == id && area.primary)
                    }),
                built_in: parts.built_in,
                size: parts.size,
                kind: parts.described.kind,
                zones: parts.described.zones,
                own: parts.described.own,
                using: parts.described.using,
                default_choice: parts.described.default_choice,
                what_shows: parts.described.what_shows,
                what_shows_differs: parts.described.differs,
                bars: parts.bars,
                previews: parts.previews,
                drawn_notch: !*notched && saved.choice(id, connected).drawn_notch,
            }
        })
        .collect();
    Status {
        enabled: saved.enabled,
        menu_bar_auto_hide,
        displays,
        kept,
        top_only,
        presets: summaries,
        capsules: drawn_capsules(),
        palettes: saved.theme.palettes.clone(),
        focus_opacity: saved
            .theme
            .focus_opacity
            .effective(&saved.theme.palettes, true),
        focus_opacity_light: saved
            .theme
            .focus_opacity
            .effective(&saved.theme.palettes, false),
        layout_notice: saved.layout_notice.clone(),
        preset_problems: problems(catalogue),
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
        top_only: false,
        presets: Vec::new(),
        capsules: drawn_capsules(),
        palettes: PaletteChoices::default(),
        focus_opacity: FocusOpacity::default().effective(&PaletteChoices::default(), true),
        focus_opacity_light: FocusOpacity::default().effective(&PaletteChoices::default(), false),
        layout_notice: LayoutNoticeSettings::default(),
        preset_problems: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BarSettings, Described, DisplayChange, DisplayKind, DisplaySettings, Resolved,
        WidgetSetting, bar_presets, describe, place_of, preset_summaries, resolve_display,
        what_shows, with_ai_default,
    };
    use crate::bar::bar_presets::{Catalogue, Edge, Entry};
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

    fn upgraded(saved: serde_json::Value) -> BarSettings {
        serde_json::from_value::<BarSettings>(saved)
            .unwrap()
            .upgraded()
    }

    fn widget(id: &str, enabled: bool) -> serde_json::Value {
        json!({ "id": id, "enabled": enabled })
    }

    #[test]
    fn a_layout_saved_on_main_becomes_monolith_on_the_same_side_with_its_capsules() {
        let capsules = vec![widget("cpu", false), widget("clock", true)];
        let saved = upgraded(json!({
            "displays": {
                "top": { "layout": "full", "widgets": capsules },
                "wing": { "layout": "centre-wing" },
                "left": { "layout": "rail-left" },
                "right": { "layout": "rail-right" },
                "auto": { "layout": "auto", "widgets": capsules },
            }
        }));
        let choice = |id: &str| {
            let display = &saved.displays[id];
            (
                display.preset.as_deref(),
                display.position.as_deref(),
                display.layout.as_str(),
            )
        };
        assert_eq!(choice("top"), (Some("monolith"), Some("top"), ""));
        assert_eq!(choice("wing"), (Some("monolith"), Some("top"), ""));
        assert_eq!(choice("left"), (Some("monolith"), Some("left"), ""));
        assert_eq!(choice("right"), (Some("monolith"), Some("right"), ""));
        assert_eq!(choice("auto"), (None, None, ""), "no layout, no choice");
        for id in ["top", "auto"] {
            let display = &saved.displays[id];
            assert!(display.widgets.is_empty(), "{id}");
            assert_eq!(
                serde_json::to_value(display.widgets_for("monolith")).unwrap(),
                json!(capsules),
                "{id} keeps the capsules it arranged for Nimble"
            );
        }
        let written = serde_json::to_value(&saved).unwrap();
        for gone in ["layout", "widgets"] {
            assert!(written["displays"]["top"].get(gone).is_none(), "{gone}");
        }
    }

    #[test]
    fn a_retired_preset_becomes_its_theme_and_keeps_the_position_and_capsules() {
        let mine = vec![widget("ai", true), widget("cpu", false)];
        let others = vec![widget("clock", false)];
        let saved = upgraded(json!({
            "rules": {
                "notched": "nimble",
                "builtin": "rail:left",
                "external": "strip:bottom",
                "ultrawide": "studio"
            },
            "displays": {
                "card": { "preset": "card", "position": "bottom", "shows": { "card": mine } },
                "rail": { "preset": "rail", "shows": { "rail": mine, "islands": others } },
                "outer": { "preset": "outer-rail", "position": "right" },
                "strip": { "preset": "strip", "shows": { "strip": mine, "ember": others } },
                "pill": { "preset": "centre-pill", "shows": { "pill": mine } },
                "kept": { "preset": "ember", "position": "left", "shows": { "ember": others } },
                "follows": { "shows": { "strip": mine } },
            }
        }));
        assert_eq!(
            [
                saved.rules.notched.as_str(),
                &saved.rules.builtin,
                &saved.rules.external,
                &saved.rules.ultrawide
            ],
            ["monolith", "monolith:left", "ember:bottom", "studio"],
            "a rule naming a file stays"
        );
        let choice = |id: &str| {
            let display = &saved.displays[id];
            (display.preset.as_deref(), display.position.as_deref())
        };
        assert_eq!(choice("card"), (Some("monolith"), Some("bottom")));
        assert_eq!(
            choice("rail"),
            (Some("monolith"), Some("outer")),
            "Rail stood on the outer side unless the display chose one"
        );
        assert_eq!(choice("outer"), (Some("monolith"), Some("right")));
        assert_eq!(choice("strip"), (Some("ember"), None));
        assert_eq!(choice("pill"), (Some("monolith"), None));
        assert_eq!(choice("kept"), (Some("ember"), Some("left")));
        let shows = |id: &str| serde_json::to_value(&saved.displays[id].shows).unwrap();
        assert_eq!(shows("card"), json!({ "monolith": mine }));
        assert_eq!(
            shows("rail"),
            json!({ "monolith": mine }),
            "the list of the preset in use wins"
        );
        assert_eq!(
            shows("strip"),
            json!({ "ember": others }),
            "a theme's own list is never replaced"
        );
        assert_eq!(shows("pill"), json!({ "monolith": mine }));
        assert_eq!(
            shows("follows"),
            json!({ "ember": mine }),
            "a display that follows a rule keeps that preset's capsules"
        );
        assert_eq!(upgraded(json!({})), BarSettings::default());
        assert_eq!(
            saved.clone().upgraded(),
            saved,
            "upgrading twice changes nothing"
        );
    }

    #[test]
    fn every_display_kind_defaults_to_monolith_at_the_top() {
        let rules = bar_presets::Rules::default();
        for rule in [
            &rules.notched,
            &rules.builtin,
            &rules.external,
            &rules.ultrawide,
        ] {
            assert_eq!(rule, "monolith");
        }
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
                ("monolith".into(), Edge::Top, false),
                "{choice}"
            );
        }
        bar.rules.external = "outer-rail".into();
        bar.rules.ultrawide = "islands".into();
        let (kind, size) = EXTERNAL;
        let external = resolved(&bar, &catalogue, json!({}), kind, size);
        assert_eq!(
            named(&external),
            ("monolith".into(), Edge::Outer, false),
            "a rule that names a retired preset draws its theme before settings upgrade"
        );
        let wide = resolved(&bar, &catalogue, json!({}), kind, (5120.0, 1440.0));
        assert_eq!(named(&wide), ("monolith".into(), Edge::Top, false));
        bar.rules.ultrawide = "neon".into();
        let wide = resolved(&bar, &catalogue, json!({}), kind, (5120.0, 1440.0));
        assert_eq!(
            named(&wide),
            ("monolith".into(), Edge::Outer, false),
            "an unknown preset falls through to the external rule"
        );
        bar.rules.external = "ember:bottom".into();
        let ember = resolved(&bar, &catalogue, json!({}), kind, size);
        assert_eq!(named(&ember), ("ember".into(), Edge::Bottom, false));
        bar.rules.external = "deleted".into();
        let missing = resolved(&bar, &catalogue, json!({}), kind, size);
        assert_eq!(named(&missing), ("monolith".into(), Edge::Top, false));
    }

    #[test]
    fn a_chosen_preset_and_position_win_and_old_ids_are_read_as_aliases() {
        let bar = BarSettings::default();
        let catalogue = Catalogue {
            presets: vec![Entry {
                id: "studio".into(),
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
            pick(json!({"preset": "ember", "position": "right"})),
            ("ember".into(), Edge::Right, true)
        );
        assert_eq!(
            pick(json!({"preset": "monolith", "position": "outer"})),
            ("monolith".into(), Edge::Outer, true)
        );
        assert_eq!(
            pick(json!({"preset": "ember", "position": "sideways"})),
            ("ember".into(), Edge::Top, true),
            "an unknown position gives the theme's default"
        );
        assert_eq!(
            pick(json!({"preset": "outer-rail"})),
            ("monolith".into(), Edge::Outer, true)
        );
        assert_eq!(
            pick(json!({"preset": "left-rail", "position": "right"})),
            ("monolith".into(), Edge::Right, true)
        );
        assert_eq!(
            pick(json!({"preset": "strip", "position": "bottom"})),
            ("ember".into(), Edge::Bottom, true)
        );
        assert_eq!(
            pick(json!({"preset": "bottom-bar"})),
            ("ember".into(), Edge::Bottom, true)
        );
        assert_eq!(
            pick(json!({"preset": "studio", "position": "top"})),
            ("studio".into(), Edge::Bottom, true),
            "a file sets its own position"
        );
        assert_eq!(
            pick(json!({"preset": "neon", "layout": ""})),
            ("monolith".into(), Edge::Top, false),
            "a preset that does not exist follows the default"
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
                "shared": {
                    "aiUsage": { "intervalMinutes": 2, "display": "lowest" },
                    "clock": { "seconds": true }
                },
                "rules": { "external": "outer-rail", "ultrawide": "islands" },
                "displays": {
                    "built-in": {
                        "layout": "capsules",
                        "builtIn": true,
                        "kind": "notched",
                        "used": ["strip", "outer-rail"],
                        "position": 3
                    },
                    "dell": {
                        "preset": "outer-rail",
                        "kind": "external",
                        "used": ["outer-rail"]
                    }
                }
            }),
        )
        .unwrap();
        let value = settings::resolve(&store, "bar").unwrap();
        assert!(settings::check_settings(&json!({ "bar": value.clone() })).is_ok());
        let loaded = serde_json::from_value::<BarSettings>(value)
            .unwrap()
            .upgraded();
        assert!(loaded.enabled);
        assert_eq!(loaded.displays["built-in"].layout, "");
        assert_eq!(
            loaded.displays["built-in"].preset.as_deref(),
            Some("monolith")
        );
        assert_eq!(loaded.rules.external, "monolith:outer");
        assert_eq!(loaded.rules.ultrawide, "monolith");
        let catalogue = Catalogue::default();
        let (kind, size) = EXTERNAL;
        let dell = resolve_display(
            &loaded.displays["dell"],
            kind,
            size,
            &loaded.rules,
            &catalogue,
        );
        assert_eq!(named(&dell), ("monolith".into(), Edge::Outer, true));
        let saved = serde_json::to_value(&loaded).unwrap();
        assert!(saved.get("shared").is_none(), "shared settings are dropped");
        for gone in ["builtIn", "kind", "used", "layout"] {
            assert!(saved["displays"]["built-in"].get(gone).is_none(), "{gone}");
        }
        assert!(
            settings::check_settings(&json!({ "bar": saved })).is_ok(),
            "the upgraded settings save"
        );
    }

    #[test]
    fn choosing_a_preset_replaces_the_position_and_the_default_clears_it_but_keeps_capsules() {
        let mut bar = BarSettings::default();
        let catalogue = Catalogue::default();
        bar.change(DisplayChange {
            id: "dell".into(),
            widgets: Some(vec![WidgetSetting {
                id: "cpu".into(),
                enabled: false,
                zone: None,
            }]),
            ..DisplayChange::default()
        });
        bar.displays.get_mut("dell").unwrap().position = Some("right".into());
        bar.change(DisplayChange {
            id: "dell".into(),
            preset: Some("ember".into()),
            ..DisplayChange::default()
        });
        let dell = &bar.displays["dell"];
        assert_eq!(dell.preset.as_deref(), Some("ember"));
        assert_eq!(dell.position, None);
        let (kind, size) = EXTERNAL;
        let used = resolve_display(dell, kind, size, &bar.rules, &catalogue);
        assert_eq!(named(&used), ("ember".into(), Edge::Top, true));
        bar.change(DisplayChange {
            id: "dell".into(),
            preset: Some(String::new()),
            ..DisplayChange::default()
        });
        let dell = &bar.displays["dell"];
        assert_eq!(dell.preset, None);
        assert_eq!(dell.widgets_for("monolith").len(), 1, "What shows stays");
        let used = resolve_display(dell, kind, size, &bar.rules, &catalogue);
        assert_eq!(named(&used), ("monolith".into(), Edge::Top, false));
    }

    #[test]
    fn what_shows_keeps_the_display_s_order_and_fills_in_the_preset_s_choice() {
        let strip = styles::get("ember").unwrap();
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
                zone: None,
            },
            WidgetSetting {
                id: "cpu".into(),
                enabled: false,
                zone: None,
            },
            WidgetSetting {
                id: "network".into(),
                enabled: true,
                zone: None,
            },
        ];
        let listed = ids(what_shows(&own, strip, false));
        assert_eq!(listed[0], ("clock".into(), true));
        assert_eq!(listed[1], ("cpu".into(), false));
        assert!(!listed.iter().any(|(id, _)| id == "network"), "not drawn");
        if styles::draws("ai") {
            assert!(
                listed.contains(&("ai".into(), false)),
                "Ember leaves AI usage off"
            );
        }
        assert!(listed.contains(&("memory".into(), true)));
        assert_eq!(
            ids(what_shows(&[], strip, true)).contains(&("ai".into(), true)),
            styles::draws("ai"),
            "AI usage shows once providers are added, where the bar draws it"
        );
    }

    fn owner_bar() -> BarSettings {
        serde_json::from_value(json!({
            "enabled": true,
            "preset": "",
            "displays": {
                MACBOOK: {
                    "layout": "capsules",
                    "name": "Built-in Retina Display",
                    "builtIn": true,
                    "kind": "notched",
                    "widgets": [
                        { "enabled": true, "id": "cpu" },
                        { "enabled": true, "id": "workspaces" },
                        { "enabled": true, "id": "frontApp" },
                        { "enabled": true, "id": "memory" },
                        { "enabled": true, "id": "ai" },
                        { "enabled": true, "id": "battery" },
                        { "enabled": true, "id": "volume" },
                        { "enabled": true, "id": "clock" }
                    ]
                },
                HISENSE: { "layout": "auto", "widgets": [], "name": "HISENSE" }
            }
        }))
        .map(BarSettings::upgraded)
        .unwrap()
    }

    const MACBOOK: &str = "37D8832A-2D66-02CA-B9F7-8F30A301B230";
    const HISENSE: &str = "151BBE7A-68EF-486A-B31D-04D4DAAE1B2E";

    fn owner_desk() -> crate::bar::registry::Desk {
        use crate::bar::layout::Frame;
        use crate::bar::window::DisplayArea;
        let frame = |x: f64, width: f64, height: f64| Frame {
            x,
            y: 0.0,
            width,
            height,
        };
        let area = |id: &str, full: Frame, notch: bool| DisplayArea {
            id: id.into(),
            name: id.into(),
            full,
            visible: full,
            notch_height: if notch { 32.0 } else { 0.0 },
            notch_left: if notch { 650.0 } else { 0.0 },
            notch_right: if notch { 670.0 } else { 0.0 },
            primary: notch,
            full_screen: false,
            built_in: notch,
        };
        crate::bar::registry::Desk {
            areas: vec![
                area(MACBOOK, frame(0.0, 1512.0, 982.0), true),
                area(HISENSE, frame(1512.0, 3840.0, 2160.0), false),
            ],
            desktop_top: 982.0,
            top_only: false,
        }
    }

    fn described(bar: &BarSettings, id: &str, desk: &crate::bar::registry::Desk) -> Described {
        let connected: Vec<_> = desk
            .areas
            .iter()
            .map(|area| (area.id.clone(), area.name.clone(), area.notch_height > 0.0))
            .collect();
        let place = place_of(id, false, Some(desk), &[]);
        describe(
            &bar.choice(id, &connected),
            bar,
            &Catalogue::default(),
            &place,
            true,
        )
    }

    #[test]
    fn the_page_reads_the_owner_s_displays_as_monolith_at_the_top() {
        let bar = owner_bar();
        let desk = owner_desk();
        let macbook = described(&bar, MACBOOK, &desk);
        assert_eq!(
            serde_json::to_value(&macbook.own).unwrap(),
            json!({ "preset": "monolith", "position": "top" })
        );
        assert_eq!(
            serde_json::to_value(&macbook.using).unwrap(),
            json!({ "preset": "monolith", "position": "top", "side": "top", "explicit": true })
        );
        assert_eq!(macbook.kind, "notched");
        let order: Vec<_> = macbook
            .what_shows
            .iter()
            .map(|shown| shown.id.as_str())
            .collect();
        let chosen = styles::drawn(&[
            "frontApp",
            "ai",
            "workspaces",
            "cpu",
            "memory",
            "battery",
            "volume",
            "clock",
        ]);
        assert_eq!(
            &order[..chosen.len()],
            chosen,
            "zone by zone, in the order the bar draws them"
        );
        assert!(macbook.what_shows.iter().all(|shown| shown.enabled));
        assert!(
            !macbook.differs,
            "the MacBook's list draws the same bar as Monolith's own capsules"
        );
        assert_eq!(
            macbook.zones,
            [styles::Zone::Start, styles::Zone::End],
            "no middle under the camera"
        );
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(hisense.own, None);
        assert_eq!(
            serde_json::to_value(&hisense.using).unwrap(),
            json!({ "preset": "monolith", "position": "top", "side": "top", "explicit": false })
        );
        assert_eq!(
            serde_json::to_value(&hisense.default_choice).unwrap(),
            json!({ "preset": "monolith", "position": "top" })
        );
        assert_eq!(hisense.kind, "external");
        assert!(!hisense.differs);
        let zones: Vec<_> = hisense
            .what_shows
            .iter()
            .filter(|shown| shown.enabled)
            .map(|shown| (shown.id.as_str(), shown.zone))
            .collect();
        assert!(zones.contains(&("workspaces", styles::Zone::Centre)));
        assert_eq!(
            zones.contains(&("ai", styles::Zone::Start)),
            styles::draws("ai")
        );
    }

    #[test]
    fn a_drawn_notch_lists_capsules_as_round_a_camera_only_at_the_top() {
        let mut bar = owner_bar();
        let desk = owner_desk();
        let zone_of = |described: &Described, id: &str| {
            described
                .what_shows
                .iter()
                .find(|shown| shown.id == id)
                .map(|shown| shown.zone)
        };
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(zone_of(&hisense, "workspaces"), Some(styles::Zone::Centre));
        let display = bar.displays.entry(HISENSE.into()).or_default();
        display.drawn_notch = true;
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(hisense.zones, [styles::Zone::Start, styles::Zone::End]);
        assert_eq!(
            zone_of(&hisense, "workspaces"),
            Some(styles::Zone::End),
            "listed beside the notch, as on the MacBook"
        );
        bar.displays.get_mut(HISENSE).unwrap().position = Some("bottom".into());
        bar.displays.get_mut(HISENSE).unwrap().preset = Some("ember".into());
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(
            hisense.zones,
            styles::ZONES,
            "a notch is drawn only at the top"
        );
    }

    #[test]
    fn a_capsule_s_zone_loads_leniently_and_a_list_without_zones_saves_unchanged() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        settings::save(
            &store,
            "bar",
            json!({
                "enabled": true,
                "displays": { "dell": { "widgets": [
                    { "id": "clock", "enabled": true, "zone": "start" },
                    { "id": "cpu", "enabled": true, "zone": 7 },
                    { "id": "memory", "enabled": true, "zone": "sideways" },
                    { "id": "battery", "enabled": true, "zone": { "side": "left" } },
                    { "id": "volume", "enabled": false, "zone": " Center " },
                    { "id": "frontApp", "enabled": true }
                ] } }
            }),
        )
        .unwrap();
        let value = settings::resolve(&store, "bar").unwrap();
        assert!(settings::check_settings(&json!({ "bar": value.clone() })).is_ok());
        let loaded: BarSettings = serde_json::from_value(value).unwrap();
        assert!(
            loaded.enabled,
            "a zone Nimble cannot read never turns the bar off"
        );
        let zones: Vec<_> = loaded.displays["dell"]
            .widgets
            .iter()
            .map(|widget| (widget.id.as_str(), widget.zone))
            .collect();
        assert_eq!(
            zones,
            [
                ("clock", Some(styles::Zone::Start)),
                ("cpu", None),
                ("memory", None),
                ("battery", None),
                ("volume", Some(styles::Zone::Centre)),
                ("frontApp", None),
            ]
        );
        let old = json!([{ "id": "cpu", "enabled": true }, { "id": "ai", "enabled": false }]);
        let widgets: Vec<WidgetSetting> = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(serde_json::to_value(&widgets).unwrap(), old);
        let moved = json!([{ "id": "clock", "enabled": true, "zone": "end" }]);
        let widgets: Vec<WidgetSetting> = serde_json::from_value(moved.clone()).unwrap();
        assert_eq!(serde_json::to_value(&widgets).unwrap(), moved);
    }

    fn zones_of(described: &Described) -> Vec<(&str, styles::Zone, Vec<styles::Zone>)> {
        described
            .what_shows
            .iter()
            .map(|shown| (shown.id.as_str(), shown.zone, shown.zones.clone()))
            .collect()
    }

    /// Moves capsules in the list of the preset the display chose.
    fn moved(bar: &mut BarSettings, id: &str, moves: &[(&str, styles::Zone)]) {
        let display = bar.displays.entry(id.into()).or_default();
        let preset = display
            .preset
            .clone()
            .unwrap_or_else(|| styles::DEFAULT.into());
        let list = display.shows.entry(preset).or_default();
        for (capsule, zone) in moves {
            if let Some(widget) = list.iter_mut().find(|w| w.id == *capsule) {
                widget.zone = Some(*zone);
            } else {
                list.push(WidgetSetting {
                    id: (*capsule).into(),
                    enabled: true,
                    zone: Some(*zone),
                });
            }
        }
    }

    #[test]
    fn the_page_learns_which_zones_each_theme_has_and_which_each_capsule_may_take() {
        use styles::Zone::{Centre, End, Start};
        let mut bar = owner_bar();
        let desk = owner_desk();
        for (preset, position, macbook_zones, hisense_zones) in [
            (
                "monolith",
                "top",
                vec![Start, End],
                vec![Start, Centre, End],
            ),
            ("ember", "top", vec![Start, End], vec![Start, Centre, End]),
            (
                "monolith",
                "left",
                vec![Start, Centre, End],
                vec![Start, Centre, End],
            ),
            (
                "ember",
                "bottom",
                vec![Start, Centre, End],
                vec![Start, Centre, End],
            ),
        ] {
            for (id, wanted) in [(MACBOOK, &macbook_zones), (HISENSE, &hisense_zones)] {
                let display = bar.displays.entry(id.into()).or_default();
                display.preset = Some(preset.into());
                display.position = Some(position.into());
                let described = described(&bar, id, &desk);
                assert_eq!(&described.zones, wanted, "{preset} {position} on {id}");
                for (capsule, _, zones) in zones_of(&described) {
                    assert_eq!(&zones, wanted, "{preset} {capsule} on {id}");
                }
            }
        }
    }

    #[test]
    fn a_moved_capsule_is_listed_where_it_now_sits_and_a_zone_it_cannot_take_falls_back() {
        use styles::Zone::{Centre, End, Start};
        let mut bar = owner_bar();
        let desk = owner_desk();
        moved(&mut bar, HISENSE, &[("clock", Centre), ("cpu", Start)]);
        let hisense = described(&bar, HISENSE, &desk);
        let zone = |described: &Described, id: &str| {
            described
                .what_shows
                .iter()
                .find(|shown| shown.id == id)
                .map(|shown| shown.zone)
        };
        assert_eq!(zone(&hisense, "cpu"), Some(Start));
        assert_eq!(zone(&hisense, "clock"), Some(Centre));
        assert!(
            hisense.differs,
            "a moved capsule is not Monolith's own place"
        );
        moved(&mut bar, MACBOOK, &[("clock", Centre), ("cpu", Start)]);
        let macbook = described(&bar, MACBOOK, &desk);
        assert_eq!(zone(&macbook, "cpu"), Some(Start));
        assert_eq!(
            zone(&macbook, "clock"),
            Some(End),
            "no middle under the camera: the clock keeps its own place, beside it"
        );
    }

    #[test]
    fn choosing_a_position_on_a_display_that_follows_the_default_gives_it_its_own_choice() {
        let mut bar = owner_bar();
        let connected = [(HISENSE.to_string(), "HISENSE".to_string(), false)];
        let change: DisplayChange = serde_json::from_value(json!({
            "id": HISENSE, "position": "left"
        }))
        .unwrap();
        bar.change_connected(
            DisplayChange {
                using: Some("monolith".into()),
                ..change
            },
            &connected,
        )
        .unwrap();
        let hisense = &bar.displays[HISENSE];
        assert_eq!(hisense.preset.as_deref(), Some("monolith"));
        assert_eq!(hisense.position.as_deref(), Some("left"));
        let sideways: DisplayChange =
            serde_json::from_value(json!({ "id": HISENSE, "position": "sideways" })).unwrap();
        assert!(bar.change_connected(sideways, &connected).is_err());
        let ember: DisplayChange = serde_json::from_value(
            json!({ "id": HISENSE, "preset": "ember", "position": "right" }),
        )
        .unwrap();
        bar.change_connected(ember, &connected).unwrap();
        assert_eq!(bar.displays[HISENSE].preset.as_deref(), Some("ember"));
        assert_eq!(bar.displays[HISENSE].position.as_deref(), Some("right"));
    }

    #[test]
    fn resetting_capsules_clears_the_display_s_list() {
        let mut bar = owner_bar();
        let reset: DisplayChange =
            serde_json::from_value(json!({ "id": MACBOOK, "resetWidgets": true })).unwrap();
        bar.change(reset);
        assert!(bar.displays[MACBOOK].widgets_for("monolith").is_empty());
        assert_eq!(
            bar.displays[MACBOOK].preset.as_deref(),
            Some("monolith"),
            "the choice stays"
        );
    }

    fn ask(bar: &mut BarSettings, using: &str, request: serde_json::Value) {
        let mut change: DisplayChange = serde_json::from_value(request).unwrap();
        change.using = Some(using.into());
        bar.change(change);
    }

    #[test]
    fn each_preset_keeps_its_own_arrangement_when_the_display_tries_another() {
        let mut bar = owner_bar();
        let monolith = bar.displays[MACBOOK].widgets_for("monolith").to_vec();
        assert!(!monolith.is_empty());
        ask(
            &mut bar,
            "monolith",
            json!({ "id": MACBOOK, "preset": "ember" }),
        );
        assert_eq!(
            bar.displays[MACBOOK].widgets_for("monolith"),
            monolith,
            "choosing touches no list"
        );
        ask(
            &mut bar,
            "ember",
            json!({ "id": MACBOOK, "widgets": [{ "id": "clock", "enabled": true, "zone": "start" }] }),
        );
        assert_eq!(bar.displays[MACBOOK].widgets_for("monolith"), monolith);
        ask(
            &mut bar,
            "ember",
            json!({ "id": MACBOOK, "preset": "monolith" }),
        );
        ask(
            &mut bar,
            "monolith",
            json!({ "id": MACBOOK, "preset": "ember" }),
        );
        let display = &bar.displays[MACBOOK];
        assert_eq!(display.widgets_for("monolith"), monolith);
        assert_eq!(
            serde_json::to_value(display.widgets_for("ember")).unwrap(),
            json!([{ "id": "clock", "enabled": true, "zone": "start" }])
        );
        let ember = described(&bar, MACBOOK, &owner_desk());
        assert_eq!(ember.using.preset, "ember");
        let clock = ember
            .what_shows
            .iter()
            .find(|shown| shown.id == "clock")
            .unwrap();
        assert_eq!(clock.zone, styles::Zone::Start);
        assert!(ember.differs);
        ask(
            &mut bar,
            "ember",
            json!({ "id": MACBOOK, "resetWidgets": true }),
        );
        assert!(bar.displays[MACBOOK].widgets_for("ember").is_empty());
        assert_eq!(
            bar.displays[MACBOOK].widgets_for("monolith"),
            monolith,
            "reset clears only Ember's list"
        );
    }

    #[test]
    fn a_shows_table_nimble_cannot_read_loads_and_keeps_the_bar_on() {
        for shows in [
            json!("pill"),
            json!(7),
            json!({ "nonsense": [{ "id": "clock" }], "ember": 3, "monolith": [{ "id": "cpu", "enabled": "no" }, { "id": "clock", "zone": "end" }] }),
        ] {
            let loaded: BarSettings = serde_json::from_value(json!({
                "enabled": true,
                "displays": { "d": { "preset": "ember", "shows": shows } }
            }))
            .unwrap();
            assert!(loaded.enabled);
            assert!(loaded.displays["d"].widgets_for("ember").is_empty());
        }
        let loaded: BarSettings = serde_json::from_value(json!({
            "displays": { "d": { "shows": { "monolith": [{ "id": "cpu", "enabled": "no" }, { "id": "clock", "zone": "end" }] } } }
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(loaded.displays["d"].widgets_for("monolith")).unwrap(),
            json!([{ "id": "clock", "enabled": true, "zone": "end" }])
        );
        assert_eq!(
            serde_json::to_value(&loaded.displays["d"]).unwrap(),
            json!({ "shows": { "monolith": [{ "id": "clock", "enabled": true, "zone": "end" }] } })
        );
    }

    #[test]
    fn the_page_saves_each_capsule_s_zone_with_the_list_and_resetting_clears_them() {
        let mut bar = owner_bar();
        let save: DisplayChange = serde_json::from_value(json!({
            "id": MACBOOK,
            "widgets": [
                { "id": "clock", "enabled": true, "zone": "start" },
                { "id": "frontApp", "enabled": true },
                { "id": "workspaces", "enabled": true, "zone": "end" }
            ]
        }))
        .unwrap();
        bar.change(save);
        assert_eq!(
            serde_json::to_value(bar.displays[MACBOOK].widgets_for("monolith")).unwrap(),
            json!([
                { "id": "clock", "enabled": true, "zone": "start" },
                { "id": "frontApp", "enabled": true },
                { "id": "workspaces", "enabled": true, "zone": "end" }
            ])
        );
        let reset: DisplayChange =
            serde_json::from_value(json!({ "id": MACBOOK, "resetWidgets": true })).unwrap();
        bar.change(reset);
        assert!(bar.displays[MACBOOK].widgets_for("monolith").is_empty());
    }

    #[test]
    fn a_display_without_a_notch_saves_a_drawn_one_and_a_notched_display_refuses_it() {
        let mut bar = owner_bar();
        let desk = owner_desk();
        let connected: Vec<_> = desk
            .areas
            .iter()
            .map(|area| (area.id.clone(), area.name.clone(), area.notch_height > 0.0))
            .collect();
        let send = |bar: &mut BarSettings, request: serde_json::Value| {
            let change: DisplayChange = serde_json::from_value(request).unwrap();
            bar.change_connected(change, &connected)
        };
        send(&mut bar, json!({ "id": HISENSE, "drawnNotch": true })).unwrap();
        assert!(bar.displays[HISENSE].drawn_notch);
        assert_eq!(bar.displays[HISENSE].preset, None, "the choice stays");
        let saved = serde_json::to_value(&bar).unwrap();
        assert_eq!(saved["displays"][HISENSE]["drawnNotch"], true);
        assert!(saved["displays"][MACBOOK].get("drawnNotch").is_none());
        assert!(send(&mut bar, json!({ "id": MACBOOK, "drawnNotch": true })).is_err());
        assert!(!bar.displays[MACBOOK].drawn_notch);
        send(&mut bar, json!({ "id": HISENSE, "drawnNotch": false })).unwrap();
        assert!(!bar.displays[HISENSE].drawn_notch);
        let loaded: BarSettings = serde_json::from_value(json!({
            "enabled": true,
            "displays": { "d": { "drawnNotch": "yes" } }
        }))
        .unwrap();
        assert!(
            loaded.enabled,
            "a hand-edited flag that is not true or false"
        );
        assert!(!loaded.displays["d"].drawn_notch);
    }

    #[test]
    fn the_page_reads_each_theme_s_focus_opacity_and_each_display_s_drawn_notch() {
        let mut bar = owner_bar();
        bar.displays.entry(HISENSE.into()).or_default().drawn_notch = true;
        bar.displays.get_mut(MACBOOK).unwrap().drawn_notch = true;
        let status = owner_status(&bar);
        assert_eq!(
            status["focusOpacity"],
            json!({ "monolith": 90, "ember": 55, "halo": 50 })
        );
        assert_eq!(
            status["focusOpacityLight"],
            json!({ "monolith": 90, "ember": 55, "halo": 75 }),
            "Halo draws its focus stronger on light"
        );
        assert_eq!(status["displays"][0]["drawnNotch"], false, "a real notch");
        assert_eq!(status["displays"][1]["drawnNotch"], true);
        let hisense = &status["displays"][1]["bars"][0]["display"];
        assert_eq!(hisense["drawnNotch"], true);
        assert_eq!(hisense["notchWidth"], 185.0);
        bar.theme
            .focus_opacity
            .set(serde_json::from_value(json!({ "skin": "ember", "opacity": 40 })).unwrap())
            .unwrap();
        assert_eq!(
            owner_status(&bar)["focusOpacity"],
            json!({ "monolith": 90, "ember": 40, "halo": 50 })
        );
        let saved = serde_json::to_value(&bar).unwrap();
        assert_eq!(saved["theme"]["focusOpacity"], json!({ "ember": 40 }));
    }

    #[test]
    fn setting_a_default_writes_the_rule_and_returns_the_display_to_it() {
        let mut bar = owner_bar();
        bar.displays.insert(
            "studio".into(),
            DisplaySettings {
                name: Some("Studio".into()),
                ..DisplaySettings::default()
            },
        );
        bar.change(DisplayChange {
            id: HISENSE.into(),
            preset: Some("ember".into()),
            position: Some("right".into()),
            ..DisplayChange::default()
        });
        let desk = owner_desk();
        let before = described(&bar, HISENSE, &desk);
        bar.make_default(HISENSE, before.kind, before.rule.clone());
        assert_eq!(bar.rules.external, "ember:right");
        let hisense = &bar.displays[HISENSE];
        assert_eq!(
            (hisense.preset.as_ref(), hisense.position.as_ref()),
            (None, None)
        );
        let after = described(&bar, HISENSE, &desk);
        assert_eq!(after.own, None);
        assert_eq!(
            (
                after.using.preset.as_str(),
                after.using.position,
                after.using.explicit
            ),
            ("ember", "right", false)
        );
        assert_eq!(after.default_choice.preset, "ember");
        let saved = serde_json::to_value(&bar).unwrap();
        assert_eq!(saved["rules"]["external"], "ember:right");
        assert_eq!(bar.rules.notched, "monolith", "other kinds keep theirs");
    }

    #[test]
    fn the_gallery_lists_shipped_presets_then_files_with_what_each_can_do() {
        let catalogue = Catalogue {
            presets: vec![Entry {
                id: "studio".into(),
                preset: bar_presets::BarPreset {
                    name: "Studio".into(),
                    bars: vec![bar_presets::Bar {
                        edge: Edge::Left,
                        start: vec!["workspaces".into()],
                        end: vec!["aiUsage".into(), "clock".into()],
                        ..bar_presets::Bar::default()
                    }],
                    ..bar_presets::BarPreset::default()
                },
            }],
            problems: Vec::new(),
        };
        let all = preset_summaries(&catalogue, false);
        let ids: Vec<_> = all.iter().map(|summary| summary.id.as_str()).collect();
        assert_eq!(ids, ["monolith", "ember", "halo", "studio"]);
        let value = serde_json::to_value(&all[0]).unwrap();
        assert_eq!(value["name"], "Monolith");
        assert_eq!(
            value["positions"],
            json!(["top", "bottom", "left", "right", "outer"])
        );
        assert_eq!(value["defaultPosition"], "top");
        assert_eq!(value["source"], "shipped");
        assert_eq!(value["fixedPosition"], false);
        assert_eq!(value["placeable"]["left"], json!({ "ok": true }));
        let ember = serde_json::to_value(&all[1]).unwrap();
        assert_eq!(
            ember["positions"],
            json!(["top", "bottom", "left", "right", "outer"])
        );
        assert_eq!(ember["name"], "Ember");
        assert_eq!(ember["blurb"], "Warm slanted segments");
        let halo = serde_json::to_value(&all[2]).unwrap();
        assert_eq!(
            (halo["name"].as_str(), halo["source"].as_str()),
            (Some("Halo"), Some("shipped"))
        );
        let studio = serde_json::to_value(&all[3]).unwrap();
        assert_eq!(studio["source"], "file");
        assert_eq!(studio["fixedPosition"], true);
        assert_eq!(studio["positions"], json!(["left"]));
        assert_eq!(
            studio["defaultCapsules"],
            json!(styles::drawn(&["workspaces", "ai", "clock"]))
        );
        let gnome = preset_summaries(&catalogue, true);
        assert!(gnome[0].placeable["top"].ok);
        assert!(!gnome[0].placeable["left"].ok);
        assert!(gnome[3].placeable["left"].reason.is_some());
    }

    fn parts_for(
        bar: &BarSettings,
        id: &str,
        desk: &crate::bar::registry::Desk,
        windows: &[crate::bar::Display],
    ) -> super::DisplayParts {
        let connected: Vec<_> = desk
            .areas
            .iter()
            .map(|area| (area.id.clone(), area.name.clone(), area.notch_height > 0.0))
            .collect();
        let catalogue = Catalogue::default();
        let summaries = preset_summaries(&catalogue, desk.top_only);
        super::display_parts(&super::Inputs {
            id,
            connected: &connected,
            place: place_of(id, false, Some(desk), &[]),
            saved: bar,
            catalogue: &catalogue,
            desk: Some(desk),
            windows,
            workspaces: &crate::bar::Workspaces::default(),
            summaries: &summaries,
            ai_configured: true,
        })
    }

    #[test]
    fn with_the_bar_off_the_page_still_gets_each_display_s_bar_and_previews() {
        let mut bar = owner_bar();
        bar.enabled = false;
        let desk = owner_desk();
        for id in [MACBOOK, HISENSE] {
            let parts = parts_for(&bar, id, &desk, &[]);
            assert!(!parts.bars.is_empty(), "{id}");
            assert_eq!(parts.bars[0].display.layout, "capsules");
            assert_eq!(parts.bars[0].display.bar_preset, "monolith");
            let ids: Vec<_> = parts.previews.keys().map(String::as_str).collect();
            assert_eq!(ids, ["ember", "halo", "monolith"], "{id}");
            assert!(parts.previews.values().all(|bars| !bars.is_empty()), "{id}");
            assert!(parts.size[0] > 0.0 && parts.size[1] > 0.0);
        }
        let ember = &parts_for(&bar, HISENSE, &desk, &[]).previews["ember"][0];
        assert_eq!(ember.display.shape.as_ref().unwrap().side, "top");
        assert_eq!(ember.display.layout, "full");
    }

    #[test]
    fn the_status_before_any_bar_is_drawn_matches_the_status_once_it_is() {
        let mut off = owner_bar();
        off.enabled = false;
        let on = owner_bar();
        let desk = owner_desk();
        let drawn: Vec<crate::bar::Display> = crate::bar::screens::as_shown(
            &desk,
            &on,
            &Catalogue::default(),
            true,
            &crate::bar::Workspaces::default(),
        )
        .into_iter()
        .map(|screen| screen.display)
        .collect();
        for id in [MACBOOK, HISENSE] {
            let before = parts_for(&off, id, &desk, &[]);
            let after = parts_for(&on, id, &desk, &drawn);
            assert_eq!(before.bars, after.bars, "{id}");
            assert_eq!(before.previews, after.previews, "{id}");
            assert_eq!(before.size, after.size);
            assert_eq!(before.built_in, after.built_in);
            assert_eq!(before.described.using, after.described.using);
            assert_eq!(before.described.kind, after.described.kind);
        }
        assert!(parts_for(&off, MACBOOK, &desk, &[]).built_in);
        assert!(!parts_for(&off, HISENSE, &desk, &[]).built_in);
    }

    fn owner_status(bar: &BarSettings) -> serde_json::Value {
        let desk = owner_desk();
        let catalogue = Catalogue::default();
        let workspaces = crate::bar::Workspaces::default();
        let windows: Vec<crate::bar::Display> =
            crate::bar::screens::as_shown(&desk, bar, &catalogue, true, &workspaces)
                .into_iter()
                .map(|screen| screen.display)
                .collect();
        let showing = crate::bar::registry::showing_of(windows.iter());
        let connected = [
            (
                MACBOOK.to_string(),
                "Built-in Retina Display".to_string(),
                true,
            ),
            (HISENSE.to_string(), "HISENSE".to_string(), false),
        ];
        let status = super::build_status(&super::StatusInputs {
            saved: bar,
            connected: &connected,
            showing: &showing,
            desk: Some(&desk),
            windows: &windows,
            workspaces: &workspaces,
            catalogue: &catalogue,
            ai_configured: true,
            menu_bar_auto_hide: true,
        });
        serde_json::to_value(&status).unwrap()
    }

    #[test]
    fn the_owner_s_status_matches_the_page_s_fixture() {
        let value = owner_status(&owner_bar());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/test/fixtures/bar-status-owner.json");
        if std::env::var_os("NIMBLE_UPDATE_BAR_FIXTURE").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let text = serde_json::to_string_pretty(&value).unwrap();
            std::fs::write(&path, text + "\n").unwrap();
        }
        assert_eq!(
            value["displays"][0]["own"],
            json!({ "preset": "monolith", "position": "top" })
        );
        assert!(value["displays"][1].get("own").is_none());
        // The fixture is the owner's Mac; a platform that draws no AI usage
        // lists fewer capsules.
        if styles::draws("ai") {
            let saved: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert!(
                value == saved,
                "the bar status no longer matches {}; rerun with NIMBLE_UPDATE_BAR_FIXTURE=1 and check the page tests",
                path.display()
            );
        }
    }

    #[test]
    fn a_preset_and_position_apply_together_and_undo_restores_the_choice_before() {
        let mut bar = owner_bar();
        let desk = owner_desk();
        let connected: Vec<_> = desk
            .areas
            .iter()
            .map(|area| (area.id.clone(), area.name.clone(), area.notch_height > 0.0))
            .collect();
        let send = |bar: &mut BarSettings, request: serde_json::Value| {
            let change: DisplayChange = serde_json::from_value(request).unwrap();
            bar.change_connected(change, &connected).unwrap();
        };
        for id in [MACBOOK, HISENSE] {
            let before = described(&bar, id, &desk);
            send(
                &mut bar,
                json!({ "id": id, "preset": "ember", "position": "right" }),
            );
            let after = described(&bar, id, &desk);
            assert_eq!(
                serde_json::to_value(&after.own).unwrap(),
                json!({ "preset": "ember", "position": "right" })
            );
            assert_eq!((after.using.side, after.using.explicit), ("right", true));
            let undo = match &before.own {
                Some(own) => json!({ "id": id, "preset": own.preset, "position": own.position }),
                None => json!({ "id": id, "preset": "" }),
            };
            send(&mut bar, undo);
            let restored = described(&bar, id, &desk);
            assert_eq!(restored.own, before.own, "{id}");
            assert_eq!(restored.using, before.using, "{id}");
            assert_eq!(restored.what_shows, before.what_shows, "{id}");
        }
    }

    #[test]
    fn the_page_lists_each_skipped_preset_file() {
        let catalogue = Catalogue {
            presets: Vec::new(),
            problems: vec![crate::bar::bar_presets::Problem {
                file: "notch.toml".into(),
                message: "Reserved".into(),
            }],
        };
        let problems = super::problems(&catalogue);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].file, "notch.toml");
        assert_eq!(problems[0].message, "Reserved");
    }

    #[test]
    fn rules_and_display_presets_are_saved_only_when_chosen() {
        let saved = serde_json::to_value(BarSettings::default()).unwrap();
        assert!(saved.get("rules").is_none());
        let settings: BarSettings = serde_json::from_value(json!({
            "rules": { "external": "ember:left" },
            "displays": { "a": { "preset": "ember" } }
        }))
        .unwrap();
        assert_eq!(settings.rules.external, "ember:left");
        assert_eq!(settings.rules.notched, "monolith");
        let saved = serde_json::to_value(&settings).unwrap();
        assert_eq!(saved["displays"]["a"], json!({ "preset": "ember" }));
        assert_eq!(saved["rules"]["external"], "ember:left");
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
            zone: None,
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
            preset: Some("ember".into()),
            widgets: Some(vec![
                WidgetSetting {
                    id: "clock".into(),
                    enabled: false,
                    zone: None,
                },
                WidgetSetting {
                    id: "workspaces".into(),
                    enabled: true,
                    zone: None,
                },
            ]),
            ..DisplayChange::default()
        });
        bar.change(DisplayChange {
            id: "external".into(),
            position: Some("right".into()),
            ..DisplayChange::default()
        });
        bar.change(DisplayChange {
            id: "built-in".into(),
            ..DisplayChange::default()
        });
        settings::save(&store, "bar", serde_json::to_value(&bar).unwrap()).unwrap();
        let loaded: BarSettings =
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap();
        assert_eq!(loaded, bar);
        assert_eq!(loaded.displays["external"].preset.as_deref(), Some("ember"));
        assert_eq!(
            loaded.displays["external"].position.as_deref(),
            Some("right")
        );
        assert_eq!(loaded.displays["external"].widgets_for("monolith").len(), 2);
        assert_eq!(loaded.displays["built-in"], DisplaySettings::default());
        assert!(
            settings::check_settings(&json!({"bar": {"displays": {"x": {"layout": 3}}}})).is_err()
        );
    }

    #[test]
    fn a_hand_edited_preset_or_rule_that_is_not_text_leaves_the_bar_on() {
        let loaded: BarSettings = serde_json::from_value(json!({
            "enabled": true,
            "displays": { "d": { "preset": 1, "position": "left" } },
            "rules": { "external": 3, "notched": "rail" }
        }))
        .unwrap();
        assert!(loaded.enabled);
        assert_eq!(loaded.displays["d"].preset, None);
        assert_eq!(loaded.displays["d"].position.as_deref(), Some("left"));
        assert_eq!(loaded.rules.external, styles::DEFAULT);
        assert_eq!(loaded.rules.notched, "rail");
    }

    #[test]
    fn a_unique_name_recovers_bar_settings_after_the_display_id_changes() {
        let mut bar = BarSettings::default();
        let change = |id: &str, position: &str| DisplayChange {
            id: id.into(),
            preset: Some("rail".into()),
            position: Some(position.into()),
            ..DisplayChange::default()
        };
        bar.change_connected(
            change("old", "left"),
            &[("old".into(), "Studio".into(), false)],
        )
        .unwrap();
        let screens = [
            ("new".into(), "Studio".into(), false),
            ("other".into(), "Studio".into(), false),
        ];
        assert!(bar.saved_key("new", &screens).is_none());
        assert_eq!(
            bar.choice("new", &screens[..1]).position.as_deref(),
            Some("left")
        );
        bar.change_connected(change("new", "right"), &screens[..1])
            .unwrap();
        assert!(!bar.displays.contains_key("old"));
        assert_eq!(
            bar.choice("new", &screens).position.as_deref(),
            Some("right")
        );
        assert!(
            bar.change_connected(change("old", "left"), &screens)
                .is_err()
        );
    }

    #[test]
    fn a_display_that_is_not_connected_can_still_change_its_preset() {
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
                preset: (id != "plain").then(|| "rail".into()),
                ..DisplayChange::default()
            });
        }
        assert_eq!(bar.kept(&["built-in"]), ["external"]);
        bar.forget("external");
        assert!(!bar.displays.contains_key("external"));
        assert!(bar.kept(&["built-in"]).is_empty());
        assert!(bar.displays.contains_key("built-in"));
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
        let choice_at_launch = || {
            let runtime = open();
            let saved: BarSettings = runtime
                .setting("bar")
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default();
            assert!(saved.enabled);
            let choice = saved.choice(id, &connected);
            let capsules = choice.widgets_for("monolith").len() + choice.widgets_for("ember").len();
            (choice.preset, choice.position, capsules)
        };
        assert_eq!(choice_at_launch(), (None, None, 0));
        for (layout, theme, position) in [
            (Layout::Full, "ember", "top"),
            (Layout::RailLeft, "monolith", "left"),
            (Layout::Capsules, "monolith", "top"),
        ] {
            let current = std::fs::read_to_string(&path).unwrap();
            let next = crate::test_build::bar_layout_settings(&current, id, layout.name()).unwrap();
            std::fs::write(&path, next).unwrap();
            assert_eq!(
                choice_at_launch(),
                (Some(theme.into()), Some(position.into()), 1),
                "{layout:?}"
            );
        }
        let current = std::fs::read_to_string(&path).unwrap();
        assert!(
            crate::test_build::bar_layout_settings(&current, id, Layout::CentreWing.name())
                .is_err()
        );
    }

    #[test]
    fn shared_theme_matches_focus_and_keeps_unspecified_preset_colours() {
        let saved: BarSettings =
            toml::from_str("[theme.dark]\naccent = '#72e3cc'\n[theme.light]\naccent = 'invalid'")
                .unwrap();
        let mut look = super::Preset::default();
        look.light.insert("accent".into(), "#204050".into());
        saved.theme.apply(&mut look);
        assert_eq!(saved.theme.accent(true), Some(look.dark["accent"].as_str()));
        assert_eq!(look.dark["accent"], "#72e3cc");
        assert_eq!(look.light["accent"], "#204050");
        assert_eq!(saved.theme.accent(false), None);
    }
}
