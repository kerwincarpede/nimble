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
    pub zone: styles::Zone,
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

fn file_shows(entry: &Entry, widgets: &[WidgetSetting]) -> Vec<Shows> {
    let bars = super::screens::file_bars(&entry.preset.bars, widgets);
    let mut shows: Vec<Shows> = Vec::new();
    for bar in &bars {
        for (zone, ids) in [
            (styles::Zone::Start, &bar.start),
            (styles::Zone::Centre, &bar.centre),
            (styles::Zone::End, &bar.end),
        ] {
            for id in ids {
                let id = super::screens::window_id(id);
                if styles::draws(id) && !shows.iter().any(|shown| shown.id == id) {
                    shows.push(Shows {
                        id: id.to_owned(),
                        enabled: true,
                        zone,
                    });
                }
            }
        }
    }
    for id in styles::CAPSULES {
        if styles::draws(id) && !shows.iter().any(|shown| shown.id == id) {
            shows.push(Shows {
                id: id.to_owned(),
                enabled: false,
                zone: styles::nimble().zone(id),
            });
        }
    }
    shows
}

fn style_shows(widgets: &[WidgetSetting], style: &Style, ai_configured: bool) -> Vec<Shows> {
    what_shows(widgets, style, ai_configured)
        .into_iter()
        .map(|widget| Shows {
            zone: style.zone(&widget.id),
            id: widget.id,
            enabled: widget.enabled,
        })
        .collect()
}

fn rule_value(source: &Source<'_>, position: Edge) -> String {
    match source {
        Source::Shipped(style) => format!("{}:{}", style.id, styles::position_name(position)),
        Source::File(entry) => entry.id.clone(),
    }
}

pub(super) fn describe(
    choice: &DisplaySettings,
    rules: &Rules,
    catalogue: &Catalogue,
    place: &Place,
    ai_configured: bool,
) -> Described {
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
    let (what_shows, defaults) = match resolved.source {
        Source::Shipped(style) => (
            style_shows(&choice.widgets, style, ai_configured),
            style_shows(&[], style, ai_configured),
        ),
        Source::File(entry) => (file_shows(entry, &choice.widgets), file_shows(entry, &[])),
    };
    let differs = !choice.widgets.is_empty() && enabled_ids(&what_shows) != enabled_ids(&defaults);
    let (default_source, default_position) = default_for(kind, place.size, rules, catalogue);
    Described {
        kind: display_kind_name(kind, place.size),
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
    let files = catalogue
        .presets
        .iter()
        .filter(|entry| !entry.built_in)
        .map(|entry| {
            let edge = entry.preset.bars.first().map_or(Edge::Top, |bar| bar.edge);
            PresetSummary {
                id: entry.id.clone(),
                name: entry.preset.name.clone(),
                blurb: String::new(),
                source: "file",
                positions: vec![styles::position_name(edge)],
                default_position: styles::position_name(edge),
                default_capsules: enabled_ids(&file_shows(entry, &[]))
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
    let mut described = describe(&choice, &saved.rules, catalogue, place, ai_configured);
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
    pub built_in: bool,
    pub size: [f64; 2],
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<OwnChoice>,
    pub using: Using,
    pub default_choice: DefaultChoice,
    pub what_shows: Vec<Shows>,
    pub what_shows_differs: bool,
    pub bars: Vec<BarPreview>,
    pub previews: BTreeMap<String, Vec<BarPreview>>,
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
    looks: Vec<preset::Entry>,
    top_only: bool,
    presets: Vec<PresetSummary>,
    capsules: Vec<&'static str>,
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
    position: Option<String>,
    reset_widgets: Option<bool>,
    #[serde(skip)]
    using: Option<String>,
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
        if let Some(position) = &change.position
            && styles::parse_position(position).is_none()
        {
            return Err("Choose top, bottom, left, right or outer side.".into());
        }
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
        if let Some(position) = change.position.as_deref().and_then(styles::parse_position) {
            if entry.preset.is_none() {
                entry.preset = Some(change.using.unwrap_or_else(|| styles::NIMBLE.into()));
            }
            entry.layout.clear();
            entry.position = Some(styles::position_name(position).into());
        }
        if change.reset_widgets == Some(true) {
            entry.widgets.clear();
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
                    let mut change: DisplayChange =
                        serde_json::from_value(display).map_err(|e| e.to_string())?;
                    let choice = settings.choice(&change.id, &connected);
                    let described = describe(
                        &choice,
                        &settings.rules,
                        &catalogue,
                        &place(&change.id),
                        ai_configured,
                    );
                    change.using = Some(described.using.preset);
                    settings.change_connected(change, &connected)?;
                }
                if let Some(id) = &set_default {
                    let choice = settings.choice(id, &connected);
                    let described = describe(
                        &choice,
                        &settings.rules,
                        &catalogue,
                        &place(id),
                        ai_configured,
                    );
                    let key = settings
                        .saved_key(id, &connected)
                        .map_or_else(|| id.clone(), str::to_owned);
                    settings.make_default(&key, described.kind, described.rule);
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
                created,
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
            preset,
            forget,
            layout_notice,
            rules,
            preset_file,
            shared,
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
    pub created: Option<String>,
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
            let choice = saved.choice(id, connected);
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
                layout: stored_layout(&choice.layout).into(),
                widgets: with_ai_default(choice.widgets, ai_configured),
                preset: choice.preset,
                showing: shown
                    .map(|shown| shown.preset.clone())
                    .filter(|preset| !preset.is_empty()),
                area: shown
                    .and_then(|shown| Area::from_frame(shown.area, cfg!(target_os = "macos"))),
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
                own: parts.described.own,
                using: parts.described.using,
                default_choice: parts.described.default_choice,
                what_shows: parts.described.what_shows,
                what_shows_differs: parts.described.differs,
                bars: parts.bars,
                previews: parts.previews,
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
    let (bar_presets, preset_problems) = catalogue_status(catalogue);
    Status {
        enabled: saved.enabled,
        menu_bar_auto_hide,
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
        looks: preset::entries(&saved.presets),
        top_only,
        presets: summaries,
        capsules: drawn_capsules(),
        layout_notice: saved.layout_notice.clone(),
        bar_presets,
        preset_problems,
        rules: saved.rules.clone(),
        shared: saved.shared.clone(),
        created: inputs.created.clone(),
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
        looks: preset::entries(&BTreeMap::new()),
        top_only: false,
        presets: Vec::new(),
        capsules: drawn_capsules(),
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
        BarSettings, Described, DisplayChange, DisplayKind, DisplaySettings, Resolved,
        WidgetSetting, bar_presets, describe, place_of, preset_summaries, resolve_display,
        stored_layout, what_shows, with_ai_default,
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
            &bar.rules,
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
        assert_eq!(
            &order[..8],
            [
                "cpu",
                "workspaces",
                "frontApp",
                "memory",
                "ai",
                "battery",
                "volume",
                "clock"
            ]
        );
        assert!(macbook.what_shows.iter().all(|shown| shown.enabled));
        assert!(macbook.differs, "the MacBook switched AI usage on");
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
        assert!(zones.contains(&("ai", styles::Zone::Start)));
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
                built_in: false,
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
        assert_eq!(ids, ["nimble", "strip", "rail", "studio"]);
        let value = serde_json::to_value(&all[2]).unwrap();
        assert_eq!(value["positions"], json!(["left", "right", "outer"]));
        assert_eq!(value["defaultPosition"], "outer");
        assert_eq!(value["source"], "shipped");
        assert_eq!(value["fixedPosition"], false);
        assert_eq!(value["placeable"]["left"], json!({ "ok": true }));
        let studio = serde_json::to_value(&all[3]).unwrap();
        assert_eq!(studio["source"], "file");
        assert_eq!(studio["fixedPosition"], true);
        assert_eq!(studio["positions"], json!(["left"]));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(
            studio["defaultCapsules"],
            json!(["workspaces", "ai", "clock"])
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
            assert_eq!(ids, ["nimble", "rail", "strip"], "{id}");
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
            created: None,
        });
        let mut value = serde_json::to_value(&status).unwrap();
        for display in value["displays"].as_array_mut().unwrap() {
            display.as_object_mut().unwrap().remove("area");
        }
        value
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
        #[cfg(not(target_os = "windows"))]
        {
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
            ..DisplayChange::default()
        });
        bar.change(DisplayChange {
            id: "external".into(),
            layout: Some("centre-wing".into()),
            widgets: None,
            preset: None,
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
            ..DisplayChange::default()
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
