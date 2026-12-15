#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::bar_presets::{self, Catalogue, DisplayKind, Edge, Entry, Rules};
use super::layout::Layout;
use super::notice::LayoutNoticeSettings;
use super::palettes::{PaletteChange, PaletteChoices};
use super::preset::{self, Preset};
use super::styles::{self, Style};
use crate::runtime::known_displays::display_label;

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeColours {
    #[serde(skip_serializing_if = "PaletteChoices::empty")]
    pub palettes: PaletteChoices,
    pub dark: BTreeMap<String, String>,
    pub light: BTreeMap<String, String>,
}

impl ThemeColours {
    fn empty(&self) -> bool {
        self.dark.is_empty() && self.light.is_empty() && self.palettes.empty()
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
            .or_else(|| self.palettes.get(&self.palettes.focus)?.accent(dark))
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
    pub layout: String,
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
    /// What this display shows under `preset`, as it arranged it: `widgets`
    /// for Nimble, else that preset's own entry, empty when it has none.
    pub fn widgets_for(&self, preset: &str) -> &[WidgetSetting] {
        if preset == styles::NIMBLE {
            &self.widgets
        } else {
            self.shows.get(preset).map_or(&[], Vec::as_slice)
        }
    }

    fn set_widgets_for(&mut self, preset: &str, widgets: Vec<WidgetSetting>) {
        if preset == styles::NIMBLE {
            self.widgets = widgets;
        } else if widgets.is_empty() {
            self.shows.remove(preset);
        } else {
            self.shows.insert(preset.to_owned(), widgets);
        }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrangement: Option<&'static str>,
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
    main_layout(&choice.layout).map(|layout| OwnChoice {
        preset: styles::NIMBLE.into(),
        position: Some(match layout {
            Layout::RailLeft => "left",
            Layout::RailRight => "right",
            _ => "top",
        }),
    })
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
    notched: bool,
) -> Vec<Shows> {
    let at_camera = notched && side == super::geometry::Side::Top;
    let bars = super::screens::file_bars(&entry.preset.bars, widgets, at_camera);
    let zones = file_zones(at_camera);
    let mut listed: Vec<Listed> = Vec::new();
    for (index, bar) in bars.iter().enumerate() {
        let drawn = (index == 0).then(|| super::screens::drawn(bar, side, notched));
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
            let given = styles::nimble().zone(id);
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

/// Where Nimble draws the Workspaces when the display has not moved them:
/// leading the left when its look says so (`Left`, or `Left if no notch` on
/// a display without one) in a top bar, else at the notch, or in the tab
/// beside a rail.
fn nimble_workspaces(look: &Preset, layout: Layout, notched: bool) -> styles::Zone {
    let leads = layout == Layout::Capsules
        && (look.ws_place == "left" || (look.ws_place == "auto" && !notched));
    if leads {
        styles::Zone::Start
    } else {
        styles::Zone::Centre
    }
}

fn nimble_shows(
    widgets: &[WidgetSetting],
    style: &Style,
    ai_configured: bool,
    workspaces: styles::Zone,
) -> Vec<Shows> {
    let listed = what_shows(widgets, style, ai_configured)
        .into_iter()
        .map(|widget| {
            let given = if widget.id == "workspaces" {
                widget
                    .zone
                    .filter(|zone| style.zones_for(&widget.id, false).contains(zone))
                    .unwrap_or(workspaces)
            } else {
                style.place(&widget.id, widget.zone, false)
            };
            Listed {
                shown: Shows {
                    zones: style.zones_for(&widget.id, false).to_vec(),
                    zone: given,
                    id: widget.id,
                    enabled: widget.enabled,
                },
                given,
            }
        })
        .collect();
    in_bar_order(listed)
}

fn style_shows(
    widgets: &[WidgetSetting],
    style: &Style,
    ai_configured: bool,
    (position, side, notched): (Edge, super::geometry::Side, bool),
) -> Vec<Shows> {
    let at_camera = notched && side == super::geometry::Side::Top;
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
    let drawn = super::screens::drawn(&style.bar_placed(position, &placed), side, notched);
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
                    zones: style.zones_for(&widget.id, at_camera).to_vec(),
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
        Source::Shipped(style) if style.renderer == styles::Renderer::Surface => {
            style.bar(resolved.position, &[]).fallback
        }
        Source::File(entry) => entry
            .preset
            .bars
            .first()
            .map_or(bar_presets::Fallback::Left, |bar| bar.fallback),
        Source::Shipped(_) => bar_presets::Fallback::Left,
    };
    let side =
        super::geometry::resolve_side(resolved.position, fallback, place.screen, &place.others);
    let own = choice.widgets_for(resolved.source.id());
    let (zones, what_shows, defaults) = match resolved.source {
        Source::Shipped(style) if style.renderer == styles::Renderer::Nimble => {
            let layout = resolved.arrangement.unwrap_or(match side {
                super::geometry::Side::Left => Layout::RailLeft,
                super::geometry::Side::Right => Layout::RailRight,
                _ => Layout::Capsules,
            });
            let workspaces =
                nimble_workspaces(&style.look(&saved.active_preset()), layout, place.notched);
            (
                style.zones(false).to_vec(),
                nimble_shows(own, style, ai_configured, workspaces),
                nimble_shows(&[], style, ai_configured, workspaces),
            )
        }
        Source::Shipped(style) => {
            let here = (resolved.position, side, place.notched);
            (
                style
                    .zones(place.notched && side == super::geometry::Side::Top)
                    .to_vec(),
                style_shows(own, style, ai_configured, here),
                style_shows(&[], style, ai_configured, here),
            )
        }
        Source::File(entry) => (
            file_zones(place.notched && side == super::geometry::Side::Top),
            file_shows(entry, own, side, place.notched),
            file_shows(entry, &[], side, place.notched),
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
            arrangement: resolved.arrangement.map(Layout::name),
        },
        default_choice: DefaultChoice {
            preset: default_source.id().to_owned(),
            position: styles::position_name(default_position),
        },
        what_shows,
        differs,
    }
}

const POSITIONS: [Edge; 5] = [
    Edge::Top,
    Edge::Bottom,
    Edge::Left,
    Edge::Right,
    Edge::Outer,
];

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
        let positions: Vec<Edge> = POSITIONS
            .into_iter()
            .filter(|position| style.offers(*position))
            .collect();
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
    layout: Option<String>,
    reset_widgets: Option<bool>,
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
        if let Some(layout) = &change.layout
            && !matches!(main_layout(layout), Some(Layout::Full | Layout::CentreWing))
        {
            return Err("Choose the full or centre-wing layout.".into());
        }
        let Some((_, name, _)) = connected.iter().find(|(id, _, _)| id == &change.id) else {
            // A display that is not connected keeps its saved settings, which
            // can still change.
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
        // A list belongs to the preset the display uses now; choosing
        // another preset in the same request touches no list.
        let using = change.using.unwrap_or_else(|| styles::NIMBLE.into());
        if let Some(widgets) = change.widgets {
            entry.set_widgets_for(&using, widgets);
        }
        if let Some(preset) = change.preset {
            entry.layout.clear();
            entry.position = None;
            entry.preset = (!preset.is_empty()).then_some(preset);
        }
        if let Some(position) = change.position.as_deref().and_then(styles::parse_position) {
            if entry.preset.is_none() {
                entry.preset = Some(using.clone());
            }
            entry.layout.clear();
            entry.position = Some(styles::position_name(position).into());
        }
        if let Some(layout) = change.layout {
            entry.preset = None;
            entry.position = None;
            entry.layout = layout;
        }
        if change.reset_widgets == Some(true) {
            entry.set_widgets_for(&using, Vec::new());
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
            entry.layout.clear();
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
                        || choice.name.is_some())
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn active_preset(&self) -> Preset {
        preset::active(&self.preset, &self.presets)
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
    forget: Option<String>,
    palette: Option<PaletteChange>,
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
        assert_eq!(named(&wide), ("islands".into(), Edge::Top, false));
        bar.rules.ultrawide = "centre-pill".into();
        let wide = resolved(&bar, &catalogue, json!({}), kind, (5120.0, 1440.0));
        assert_eq!(
            named(&wide),
            ("pill".into(), Edge::Top, false),
            "the old Centre pill is Pill at the top"
        );
        bar.rules.ultrawide = "neon".into();
        let wide = resolved(&bar, &catalogue, json!({}), kind, (5120.0, 1440.0));
        assert_eq!(
            named(&wide),
            ("rail".into(), Edge::Outer, false),
            "an unknown preset falls through to the external rule"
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
            pick(json!({"preset": "centre-pill", "layout": ""})),
            ("pill".into(), Edge::Top, true),
            "the old Centre pill is Pill at the top"
        );
        assert_eq!(
            pick(json!({"preset": "neon", "layout": ""})),
            ("nimble".into(), Edge::Top, false),
            "a preset that does not exist follows the default"
        );
        assert_eq!(
            pick(json!({"preset": "bottom-bar"})),
            ("card".into(), Edge::Bottom, true)
        );
        assert_eq!(
            pick(json!({"preset": "floating-bar", "position": "bottom"})),
            ("card".into(), Edge::Bottom, true)
        );
        assert_eq!(
            pick(json!({"preset": "islands"})),
            ("islands".into(), Edge::Top, true)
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
        let loaded: BarSettings = serde_json::from_value(value).unwrap();
        assert!(loaded.enabled);
        assert_eq!(loaded.displays["built-in"].layout, "capsules");
        assert_eq!(loaded.displays["built-in"].position, None);
        assert_eq!(loaded.rules.external, "outer-rail");
        let catalogue = Catalogue::default();
        let (kind, size) = EXTERNAL;
        let dell = resolve_display(
            &loaded.displays["dell"],
            kind,
            size,
            &loaded.rules,
            &catalogue,
        );
        assert_eq!(named(&dell), ("rail".into(), Edge::Outer, true));
        let wide = resolve_display(
            &DisplaySettings::default(),
            kind,
            (5120.0, 1440.0),
            &loaded.rules,
            &catalogue,
        );
        assert_eq!(named(&wide), ("islands".into(), Edge::Top, false));
        let saved = serde_json::to_value(&loaded).unwrap();
        assert!(saved.get("shared").is_none(), "shared settings are dropped");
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
            widgets: Some(vec![WidgetSetting {
                id: "cpu".into(),
                enabled: false,
                zone: None,
            }]),
            ..DisplayChange::default()
        });
        let dell = bar.displays.get_mut("dell").unwrap();
        dell.layout = "rail-left".into();
        dell.position = Some("right".into());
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
        assert!(
            listed.contains(&("battery".into(), false)),
            "Strip leaves battery off"
        );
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
    fn the_page_reads_the_owner_s_displays_as_nimble_at_the_top() {
        let bar = owner_bar();
        let desk = owner_desk();
        let macbook = described(&bar, MACBOOK, &desk);
        assert_eq!(
            serde_json::to_value(&macbook.own).unwrap(),
            json!({ "preset": "nimble", "position": "top" })
        );
        assert_eq!(
            serde_json::to_value(&macbook.using).unwrap(),
            json!({ "preset": "nimble", "position": "top", "side": "top", "explicit": true })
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
            "the MacBook's list draws the same bar as Nimble's own capsules"
        );
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(hisense.own, None);
        assert_eq!(
            serde_json::to_value(&hisense.using).unwrap(),
            json!({ "preset": "nimble", "position": "top", "side": "top", "explicit": false })
        );
        assert_eq!(
            serde_json::to_value(&hisense.default_choice).unwrap(),
            json!({ "preset": "nimble", "position": "top" })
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
    fn islands_at_a_notch_lists_its_clock_on_the_right_where_the_bar_draws_it() {
        let mut bar = owner_bar();
        let desk = owner_desk();
        let macbook = bar.displays.get_mut(MACBOOK).unwrap();
        macbook.preset = Some("islands".into());
        macbook.layout.clear();
        let zone_of = |described: &Described| {
            described
                .what_shows
                .iter()
                .find(|shown| shown.id == "clock")
                .map(|shown| shown.zone)
        };
        assert_eq!(
            zone_of(&described(&bar, MACBOOK, &desk)),
            Some(styles::Zone::End)
        );
        bar.displays.get_mut(HISENSE).unwrap().preset = Some("islands".into());
        assert_eq!(
            zone_of(&described(&bar, HISENSE, &desk)),
            Some(styles::Zone::Centre),
            "without a notch the clock keeps the middle island"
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
        let preset = display.preset.clone().unwrap_or_else(|| "nimble".into());
        let list = if preset == "nimble" {
            &mut display.widgets
        } else {
            display.shows.entry(preset).or_default()
        };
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
    fn the_page_learns_which_zones_each_preset_has_and_which_each_capsule_may_take() {
        use styles::Zone::{Centre, End, Start};
        let mut bar = owner_bar();
        let desk = owner_desk();
        let macbook = described(&bar, MACBOOK, &desk);
        assert_eq!(
            macbook.zones,
            [Start, Centre, End],
            "Nimble's middle is the notch"
        );
        for (id, zone, zones) in zones_of(&macbook) {
            if id == "workspaces" {
                assert_eq!((zone, zones), (Centre, vec![Start, Centre, End]));
            } else {
                assert_eq!(
                    zones,
                    [Start, End],
                    "only the Workspaces sit at the notch: {id}"
                );
            }
        }
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(
            hisense.zones,
            [Start, Centre, End],
            "the sleeve stands in for a notch"
        );
        bar.displays.get_mut(MACBOOK).unwrap().layout = "rail-left".into();
        let rail = described(&bar, MACBOOK, &desk);
        assert_eq!(rail.zones, [Start, Centre, End], "top, the tab, and bottom");
        for (preset, macbook_zones, hisense_zones) in [
            ("strip", vec![Start, End], vec![Start, Centre, End]),
            ("card", vec![Start, End], vec![Start, Centre, End]),
            ("islands", vec![Start, End], vec![Start, Centre, End]),
            ("pill", vec![Start, End], vec![Start, Centre, End]),
        ] {
            for (id, wanted) in [(MACBOOK, &macbook_zones), (HISENSE, &hisense_zones)] {
                let display = bar.displays.entry(id.into()).or_default();
                display.preset = Some(preset.into());
                display.layout.clear();
                let described = described(&bar, id, &desk);
                assert_eq!(&described.zones, wanted, "{preset} on {id}");
                for (capsule, _, zones) in zones_of(&described) {
                    assert_eq!(&zones, wanted, "{preset} {capsule} on {id}");
                }
            }
        }
        let display = bar.displays.get_mut(HISENSE).unwrap();
        display.preset = Some("rail".into());
        assert_eq!(described(&bar, HISENSE, &desk).zones, [Start, Centre, End]);
    }

    #[test]
    fn a_moved_capsule_is_listed_where_it_now_sits_and_a_zone_it_cannot_take_falls_back() {
        use styles::Zone::{Centre, End, Start};
        let mut bar = owner_bar();
        let desk = owner_desk();
        moved(
            &mut bar,
            MACBOOK,
            &[("clock", Start), ("frontApp", End), ("cpu", Centre)],
        );
        let macbook = described(&bar, MACBOOK, &desk);
        let places: Vec<_> = zones_of(&macbook)
            .into_iter()
            .filter(|(id, _, _)| styles::draws(id))
            .map(|(id, zone, _)| (id, zone))
            .collect();
        assert_eq!(
            places,
            styles::drawn(&[
                "ai",
                "clock",
                "workspaces",
                "cpu",
                "frontApp",
                "memory",
                "battery",
                "volume",
            ])
            .into_iter()
            .map(|id| (
                id,
                match id {
                    "ai" | "clock" => Start,
                    "workspaces" => Centre,
                    _ => End,
                }
            ))
            .collect::<Vec<_>>(),
            "zone by zone in the display's order; CPU cannot sit at the notch"
        );
        assert!(macbook.differs, "a moved capsule is not Nimble's own place");
        let display = bar.displays.get_mut(MACBOOK).unwrap();
        display.preset = Some("islands".into());
        display.layout.clear();
        moved(&mut bar, MACBOOK, &[("clock", Centre), ("cpu", Start)]);
        let islands = described(&bar, MACBOOK, &desk);
        let zone = |id: &str| {
            islands
                .what_shows
                .iter()
                .find(|shown| shown.id == id)
                .map(|shown| shown.zone)
        };
        assert_eq!(zone("cpu"), Some(Start));
        assert_eq!(
            zone("clock"),
            Some(End),
            "no middle island under the camera: the clock keeps Islands' place, beside it"
        );
        assert_eq!(described(&bar, HISENSE, &desk).zones, [Start, Centre, End]);
    }

    #[test]
    fn a_layout_saved_on_main_reads_as_its_own_nimble_choice() {
        let mut bar = owner_bar();
        bar.displays.get_mut(HISENSE).unwrap().layout = "full".into();
        let hisense = described(&bar, HISENSE, &owner_desk());
        assert_eq!(
            serde_json::to_value(&hisense.own).unwrap(),
            json!({ "preset": "nimble", "position": "top" })
        );
        assert_eq!(hisense.using.arrangement, Some("full"));
        bar.displays.get_mut(HISENSE).unwrap().layout = "rail-right".into();
        let hisense = described(&bar, HISENSE, &owner_desk());
        assert_eq!(hisense.using.side, "right");
        assert_eq!(hisense.own.unwrap().position, Some("right"));
    }

    #[test]
    fn undoing_a_preset_choice_brings_back_a_full_or_centre_wing_layout_from_main() {
        let connected = [(HISENSE.to_string(), "HISENSE".to_string(), false)];
        for layout in ["full", "centre-wing"] {
            let mut bar = owner_bar();
            bar.displays.get_mut(HISENSE).unwrap().layout = layout.into();
            let before = bar.displays[HISENSE].clone();
            let drawn = described(&bar, HISENSE, &owner_desk()).using;
            let strip: DisplayChange =
                serde_json::from_value(json!({ "id": HISENSE, "preset": "strip" })).unwrap();
            bar.change_connected(strip, &connected).unwrap();
            assert_eq!(
                described(&bar, HISENSE, &owner_desk()).using.arrangement,
                None
            );
            let undo: DisplayChange =
                serde_json::from_value(json!({ "id": HISENSE, "layout": layout })).unwrap();
            bar.change_connected(undo, &connected).unwrap();
            assert_eq!(bar.displays[HISENSE], before);
            assert_eq!(described(&bar, HISENSE, &owner_desk()).using, drawn);
        }
        let mut bar = owner_bar();
        let rail: DisplayChange =
            serde_json::from_value(json!({ "id": HISENSE, "layout": "rail-left" })).unwrap();
        assert!(bar.change_connected(rail, &connected).is_err());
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
                using: Some("nimble".into()),
                ..change
            },
            &connected,
        )
        .unwrap();
        let hisense = &bar.displays[HISENSE];
        assert_eq!(hisense.preset.as_deref(), Some("nimble"));
        assert_eq!(hisense.position.as_deref(), Some("left"));
        assert_eq!(hisense.layout, "");
        let sideways: DisplayChange =
            serde_json::from_value(json!({ "id": HISENSE, "position": "sideways" })).unwrap();
        assert!(bar.change_connected(sideways, &connected).is_err());
        let rail: DisplayChange =
            serde_json::from_value(json!({ "id": HISENSE, "preset": "rail", "position": "right" }))
                .unwrap();
        bar.change_connected(rail, &connected).unwrap();
        assert_eq!(bar.displays[HISENSE].preset.as_deref(), Some("rail"));
        assert_eq!(bar.displays[HISENSE].position.as_deref(), Some("right"));
    }

    #[test]
    fn resetting_capsules_clears_the_display_s_list() {
        let mut bar = owner_bar();
        let reset: DisplayChange =
            serde_json::from_value(json!({ "id": MACBOOK, "resetWidgets": true })).unwrap();
        bar.change(reset);
        assert!(bar.displays[MACBOOK].widgets.is_empty());
        assert_eq!(bar.displays[MACBOOK].layout, "capsules", "the choice stays");
    }

    fn ask(bar: &mut BarSettings, using: &str, request: serde_json::Value) {
        let mut change: DisplayChange = serde_json::from_value(request).unwrap();
        change.using = Some(using.into());
        bar.change(change);
    }

    #[test]
    fn each_preset_keeps_its_own_arrangement_when_the_display_tries_another() {
        let mut bar = owner_bar();
        let nimble = bar.displays[MACBOOK].widgets.clone();
        ask(
            &mut bar,
            "nimble",
            json!({ "id": MACBOOK, "preset": "strip" }),
        );
        assert_eq!(
            bar.displays[MACBOOK].widgets, nimble,
            "choosing touches no list"
        );
        ask(
            &mut bar,
            "strip",
            json!({ "id": MACBOOK, "widgets": [{ "id": "clock", "enabled": true, "zone": "start" }] }),
        );
        assert_eq!(bar.displays[MACBOOK].widgets, nimble);
        ask(
            &mut bar,
            "strip",
            json!({ "id": MACBOOK, "preset": "nimble" }),
        );
        ask(
            &mut bar,
            "nimble",
            json!({ "id": MACBOOK, "preset": "strip" }),
        );
        let display = &bar.displays[MACBOOK];
        assert_eq!(display.widgets, nimble);
        assert_eq!(
            serde_json::to_value(display.widgets_for("strip")).unwrap(),
            json!([{ "id": "clock", "enabled": true, "zone": "start" }])
        );
        let strip = described(&bar, MACBOOK, &owner_desk());
        assert_eq!(strip.using.preset, "strip");
        let clock = strip
            .what_shows
            .iter()
            .find(|shown| shown.id == "clock")
            .unwrap();
        assert_eq!(clock.zone, styles::Zone::Start);
        assert!(strip.differs);
        ask(
            &mut bar,
            "strip",
            json!({ "id": MACBOOK, "resetWidgets": true }),
        );
        assert!(bar.displays[MACBOOK].widgets_for("strip").is_empty());
        assert_eq!(
            bar.displays[MACBOOK].widgets, nimble,
            "reset clears only Strip's list"
        );
        ask(
            &mut bar,
            "nimble",
            json!({ "id": MACBOOK, "preset": "nimble" }),
        );
        ask(
            &mut bar,
            "nimble",
            json!({ "id": MACBOOK, "resetWidgets": true }),
        );
        assert!(bar.displays[MACBOOK].widgets.is_empty());
    }

    #[test]
    fn a_shows_table_nimble_cannot_read_loads_and_keeps_the_bar_on() {
        for shows in [
            json!("pill"),
            json!(7),
            json!({ "nonsense": [{ "id": "clock" }], "pill": 3, "card": [{ "id": "cpu", "enabled": "no" }, { "id": "clock", "zone": "end" }] }),
        ] {
            let loaded: BarSettings = serde_json::from_value(json!({
                "enabled": true,
                "displays": { "d": { "layout": "rail-left", "widgets": [{ "id": "cpu", "enabled": false }], "shows": shows } }
            }))
            .unwrap();
            assert!(loaded.enabled);
            let display = &loaded.displays["d"];
            assert_eq!(display.widgets.len(), 1, "main's list is Nimble's");
            assert!(display.widgets_for("pill").is_empty());
        }
        let loaded: BarSettings = serde_json::from_value(json!({
            "displays": { "d": { "shows": { "card": [{ "id": "cpu", "enabled": "no" }, { "id": "clock", "zone": "end" }] } } }
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(loaded.displays["d"].widgets_for("card")).unwrap(),
            json!([{ "id": "clock", "enabled": true, "zone": "end" }])
        );
        assert_eq!(
            serde_json::to_value(&loaded.displays["d"]).unwrap(),
            json!({ "layout": "", "widgets": [], "shows": { "card": [{ "id": "clock", "enabled": true, "zone": "end" }] } })
        );
        let old: BarSettings = serde_json::from_value(json!({
            "displays": { "d": { "layout": "capsules", "widgets": [{ "id": "cpu", "enabled": true }] } }
        }))
        .unwrap();
        assert!(
            !serde_json::to_value(&old).unwrap()["displays"]["d"]
                .as_object()
                .unwrap()
                .contains_key("shows"),
            "a file from main saves without a shows table"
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
            serde_json::to_value(&bar.displays[MACBOOK].widgets).unwrap(),
            json!([
                { "id": "clock", "enabled": true, "zone": "start" },
                { "id": "frontApp", "enabled": true },
                { "id": "workspaces", "enabled": true, "zone": "end" }
            ])
        );
        let reset: DisplayChange =
            serde_json::from_value(json!({ "id": MACBOOK, "resetWidgets": true })).unwrap();
        bar.change(reset);
        assert!(bar.displays[MACBOOK].widgets.is_empty());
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
            preset: Some("rail".into()),
            position: Some("right".into()),
            ..DisplayChange::default()
        });
        let desk = owner_desk();
        let before = described(&bar, HISENSE, &desk);
        bar.make_default(HISENSE, before.kind, before.rule.clone());
        assert_eq!(bar.rules.external, "rail:right");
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
            ("rail", "right", false)
        );
        assert_eq!(after.default_choice.preset, "rail");
        let saved = serde_json::to_value(&bar).unwrap();
        assert_eq!(saved["rules"]["external"], "rail:right");
        assert_eq!(bar.rules.notched, "nimble", "other kinds keep theirs");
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
        assert_eq!(
            ids,
            [
                "nimble", "strip", "rail", "card", "islands", "pill", "monolith", "ember", "studio"
            ]
        );
        let value = serde_json::to_value(&all[2]).unwrap();
        assert_eq!(value["positions"], json!(["left", "right", "outer"]));
        assert_eq!(value["defaultPosition"], "outer");
        assert_eq!(value["source"], "shipped");
        assert_eq!(value["fixedPosition"], false);
        assert_eq!(value["placeable"]["left"], json!({ "ok": true }));
        let card = serde_json::to_value(&all[3]).unwrap();
        assert_eq!(card["positions"], json!(["top", "bottom"]));
        assert_eq!(card["blurb"], "One floating glass card");
        let pill = serde_json::to_value(&all[5]).unwrap();
        assert_eq!(pill["blurb"], "One small pill");
        assert_eq!(pill["defaultPosition"], "top");
        let ember = serde_json::to_value(&all[7]).unwrap();
        assert_eq!(
            ember["positions"],
            json!(["top", "bottom", "left", "right"])
        );
        assert_eq!(ember["name"], "Ember");
        let studio = serde_json::to_value(&all[8]).unwrap();
        assert_eq!(studio["source"], "file");
        assert_eq!(studio["fixedPosition"], true);
        assert_eq!(studio["positions"], json!(["left"]));
        assert_eq!(
            studio["defaultCapsules"],
            json!(styles::drawn(&["workspaces", "ai", "clock"]))
        );
        let gnome = preset_summaries(&catalogue, true);
        assert!(gnome[0].placeable["top"].ok);
        assert!(!gnome[2].placeable["left"].ok);
        assert!(gnome[2].placeable["left"].reason.is_some());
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
            assert_eq!(parts.bars[0].display.bar_preset, "nimble");
            let ids: Vec<_> = parts.previews.keys().map(String::as_str).collect();
            assert_eq!(
                ids,
                [
                    "card", "ember", "islands", "monolith", "nimble", "pill", "rail", "strip"
                ],
                "{id}"
            );
            assert!(parts.previews.values().all(|bars| !bars.is_empty()), "{id}");
            assert!(parts.size[0] > 0.0 && parts.size[1] > 0.0);
        }
        let rail = &parts_for(&bar, HISENSE, &desk, &[]).previews["rail"][0];
        assert_eq!(rail.display.shape.as_ref().unwrap().side, "right");
        assert_eq!(rail.frame[0] + rail.frame[2], 3840.0, "on the outer edge");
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
            json!({ "preset": "nimble", "position": "top" })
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
                json!({ "id": id, "preset": "rail", "position": "right" }),
            );
            let after = described(&bar, id, &desk);
            assert_eq!(
                serde_json::to_value(&after.own).unwrap(),
                json!({ "preset": "rail", "position": "right" })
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
            preset: Some("rail".into()),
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
        assert_eq!(loaded.displays["external"].preset.as_deref(), Some("rail"));
        assert_eq!(
            loaded.displays["external"].position.as_deref(),
            Some("right")
        );
        assert_eq!(loaded.displays["external"].widgets.len(), 2);
        assert_eq!(loaded.displays["built-in"].layout, "");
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
        assert_eq!(loaded.rules.external, styles::NIMBLE);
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
    fn a_look_saved_on_main_still_drives_nimble() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path());
        assert_eq!(
            BarSettings::default().active_preset(),
            crate::bar::preset::Preset::default()
        );
        settings::save(
            &store,
            "bar",
            json!({"preset": "Night", "presets": {"Night": {"theme": "black"}}}),
        )
        .unwrap();
        let loaded: BarSettings =
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap();
        assert_eq!(loaded.active_preset().theme, "black");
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
