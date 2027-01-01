#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::bar_presets::{self, Catalogue, DisplayKind, Edge, Entry, Rules};
use super::migrate;
use super::notice::LayoutNoticeSettings;
use super::preset::Preset;
use super::styles::{self, Style};
use super::theme::{self, FocusChange, PaletteChange, Source, ThemeFocus, ThemeSettings};
use super::widget_displays::{self, Connected, Homes, OnlyOn};
use crate::runtime::known_displays::display_label;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct BarSettings {
    pub theme: ThemeSettings,
    pub enabled: bool,
    pub displays: BTreeMap<String, DisplaySettings>,
    pub preset: String,
    pub presets: BTreeMap<String, Preset>,
    pub layout_notice: LayoutNoticeSettings,
    /// Shows the % numbers in the bar; off, its readings are icons and rings.
    /// The starting choice for every widget without its own in
    /// `widget_percentages`.
    pub show_percentages: bool,
    /// Each number widget's own choice, by widget ID, for every display.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub widget_percentages: BTreeMap<String, bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_names"
    )]
    #[schemars(with = "Option<BTreeMap<String, String>>")]
    pub widget_displays: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Rules::is_default")]
    #[schemars(skip)]
    pub rules: Rules,
    #[serde(skip)]
    pub top_only: bool,
}

impl Default for BarSettings {
    fn default() -> Self {
        Self {
            theme: ThemeSettings::default(),
            enabled: false,
            displays: BTreeMap::new(),
            preset: String::new(),
            presets: BTreeMap::new(),
            layout_notice: LayoutNoticeSettings::default(),
            show_percentages: true,
            widget_percentages: BTreeMap::new(),
            widget_displays: None,
            rules: Rules::default(),
            top_only: false,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum NotchChoice {
    #[default]
    Automatic,
    Notch,
    None,
}

impl NotchChoice {
    pub fn shows_one(self, real: bool) -> bool {
        match self {
            Self::Automatic => real,
            Self::Notch => true,
            Self::None => false,
        }
    }

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn is_automatic(&self) -> bool {
        *self == Self::Automatic
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaySettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_text"
    )]
    #[schemars(with = "Option<String>")]
    pub position: Option<String>,
    #[serde(
        skip_serializing_if = "NotchChoice::is_automatic",
        deserialize_with = "lenient"
    )]
    #[schemars(with = "NotchChoice")]
    pub notch: NotchChoice,
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lenient_list"
    )]
    #[schemars(with = "Vec<WidgetSetting>")]
    pub widgets: Vec<WidgetSetting>,
}

fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    Ok(serde_json::from_value(serde_json::Value::deserialize(deserializer)?).unwrap_or_default())
}

fn lenient_list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let serde_json::Value::Array(items) = serde_json::Value::deserialize(deserializer)? else {
        return Ok(Vec::new());
    };
    Ok(items
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect())
}

fn lenient_names<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<BTreeMap<String, String>>, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Object(names) => Some(
            names
                .into_iter()
                .filter_map(|(widget, display)| match display {
                    serde_json::Value::String(display) => Some((widget, display)),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    })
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
pub(super) struct Resolved<'a> {
    pub source: Source<'a>,
    pub position: Edge,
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

pub(super) fn resolve_display<'a>(
    choice: &DisplaySettings,
    kind: DisplayKind,
    size: (f64, f64),
    saved: &BarSettings,
    catalogue: &'a Catalogue,
) -> Resolved<'a> {
    let source = saved.theme.source(catalogue);
    if matches!(source, Source::File(_)) {
        return Resolved {
            source,
            position: source.edge(None),
        };
    }
    let wanted = choice
        .position
        .as_deref()
        .and_then(styles::parse_position)
        .or_else(|| {
            saved
                .rules
                .applying(kind, size, catalogue)
                .map(|(_, position)| position)
        });
    Resolved {
        source,
        position: source.edge(wanted),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSetting {
    pub id: String,
    #[serde(default = "shown")]
    pub enabled: bool,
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
    for id in style
        .default_capsules
        .iter()
        .copied()
        .chain(styles::CAPSULES)
    {
        if styles::draws(id) && !shown.iter().any(|seen| seen.id == id) {
            let home = styles::home_zone(id);
            let beside = shown.iter().map(|widget| {
                let here = widget.zone.is_none_or(|zone| zone == home);
                if here { widget.id.as_str() } else { "" }
            });
            let at = styles::opt_in_slot(id, beside).unwrap_or(shown.len());
            shown.insert(
                at,
                WidgetSetting {
                    id: id.into(),
                    enabled: style.shows_by_default(id),
                    zone: None,
                },
            );
        }
    }
    shown
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Using {
    pub position: &'static str,
    pub side: &'static str,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Shows {
    pub id: String,
    pub enabled: bool,
    /// Where it sits now.
    pub zone: styles::Zone,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved: Option<styles::Zone>,
    /// Where it may sit under this preset on this display.
    pub zones: Vec<styles::Zone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only_on: Option<OnlyOn>,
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
    pub zones: Vec<styles::Zone>,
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
    pub top_only: bool,
}

pub(super) struct Described {
    pub kind: &'static str,
    pub zones: Vec<styles::Zone>,
    pub using: Using,
    pub what_shows: Vec<Shows>,
    pub differs: bool,
    pub at_notch: bool,
    pub around_notch: Vec<&'static str>,
}

const TOP_ONLY: &str = "This desktop shows the Workspace bar only at the top.";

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

/// The zone each capsule of `bar` is drawn in on `side`.
fn drawn_zone(drawn: &[Vec<String>; 3], id: &str) -> Option<styles::Zone> {
    styles::ZONES
        .into_iter()
        .zip(drawn)
        .find(|(_, ids)| ids.iter().any(|shown| shown == id))
        .map(|(zone, _)| zone)
}

fn file_shows(
    entry: &Entry,
    widgets: &[WidgetSetting],
    around_notch: &[&str],
    side: super::geometry::Side,
    at_camera: bool,
) -> Vec<Shows> {
    let bars = super::screens::file_bars(&entry.preset.bars, widgets, around_notch, at_camera);
    let stays = |id: &str| at_camera && around_notch.contains(&id);
    let zones = |id: &str| {
        if stays(id) {
            vec![styles::Zone::Centre]
        } else {
            styles::ZONES.to_vec()
        }
    };
    let mut listed: Vec<Listed> = Vec::new();
    for (index, bar) in bars.iter().enumerate() {
        let drawn = (index == 0).then(|| super::screens::drawn(bar, side, at_camera));
        for (given, ids) in [
            (styles::Zone::Start, &bar.start),
            (styles::Zone::Centre, &bar.around_camera),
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
                            zone: if stays(id) {
                                styles::Zone::Centre
                            } else {
                                drawn
                                    .as_ref()
                                    .and_then(|drawn| drawn_zone(drawn, id))
                                    .unwrap_or(given)
                            },
                            saved: saved_zone(widgets, id),
                            zones: zones(id),
                            only_on: None,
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
            let beside = listed.iter().map(|seen| {
                let here = seen.given == given;
                if here { seen.shown.id.as_str() } else { "" }
            });
            let at = styles::opt_in_slot(id, beside).unwrap_or(listed.len());
            let hidden = Listed {
                shown: Shows {
                    id: id.to_owned(),
                    enabled: false,
                    zone: if at_camera && given == styles::Zone::Centre && !stays(id) {
                        styles::Zone::End
                    } else {
                        given
                    },
                    saved: saved_zone(widgets, id),
                    zones: zones(id),
                    only_on: None,
                },
                given,
            };
            listed.insert(at, hidden);
        }
    }
    in_bar_order(listed)
}

fn saved_zone(widgets: &[WidgetSetting], id: &str) -> Option<styles::Zone> {
    widgets
        .iter()
        .find(|widget| widget.id == id)
        .and_then(|widget| widget.zone)
}

fn style_shows(
    widgets: &[WidgetSetting],
    style: &Style,
    ai_configured: bool,
    at_camera: bool,
) -> Vec<Shows> {
    let listed = what_shows(widgets, style, ai_configured)
        .into_iter()
        .map(|widget| {
            let zone = style.place(&widget.id, widget.zone, at_camera);
            let given = if style.steps_aside(&widget.id, widget.zone, at_camera) {
                styles::Zone::Centre
            } else {
                zone
            };
            Listed {
                shown: Shows {
                    zones: style.zones_for(&widget.id, at_camera),
                    zone,
                    saved: widget.zone,
                    id: widget.id,
                    enabled: widget.enabled,
                    only_on: None,
                },
                given,
            }
        })
        .collect();
    in_bar_order(listed)
}

pub(super) fn own_widgets(
    widgets: &[WidgetSetting],
    source: Source<'_>,
    ai_configured: bool,
    homes: &Homes,
    display: &str,
) -> Vec<WidgetSetting> {
    if homes.is_empty() {
        return widgets.to_vec();
    }
    let listed = match source {
        Source::Shipped(style) if widgets.is_empty() => what_shows(&[], style, ai_configured),
        _ => widgets.to_vec(),
    };
    homes.apply(listed, display)
}

pub(super) fn describe(
    choice: &DisplaySettings,
    saved: &BarSettings,
    catalogue: &Catalogue,
    place: &Place,
    ai_configured: bool,
    (homes, display): (&Homes, &str),
) -> Described {
    let kind = display_kind(place.built_in, place.notched);
    let Resolved { source, position } = resolve_display(choice, kind, place.size, saved, catalogue);
    let side = if place.top_only {
        super::geometry::Side::Top
    } else {
        super::geometry::resolve_side(
            position,
            source.fallback(position),
            place.screen,
            &place.others,
        )
    };
    let at_notch = side == super::geometry::Side::Top && choice.notch.shows_one(place.notched);
    let own = choice.widgets.as_slice();
    let homed = own_widgets(own, source, ai_configured, homes, display);
    let theme_widgets = own_widgets(&[], source, ai_configured, homes, display);
    let (zones, mut what_shows, defaults) = match source {
        Source::Shipped(style) => (
            style.zones.to_vec(),
            style_shows(&homed, style, ai_configured, at_notch),
            style_shows(&theme_widgets, style, ai_configured, at_notch),
        ),
        Source::File(entry) => (
            styles::ZONES.to_vec(),
            file_shows(entry, &homed, source.around_notch(), side, at_notch),
            file_shows(entry, &theme_widgets, source.around_notch(), side, at_notch),
        ),
    };
    for shown in &mut what_shows {
        shown.only_on = homes.only_on(&shown.id).cloned();
    }
    let differs = !own.is_empty() && enabled_places(&what_shows) != enabled_places(&defaults);
    Described {
        kind: display_kind_name(kind, place.size),
        zones,
        using: Using {
            position: styles::position_name(position),
            side: side_name(side),
        },
        what_shows,
        differs,
        at_notch,
        around_notch: if at_notch {
            source.around_notch().to_vec()
        } else {
            Vec::new()
        },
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
            zones: style.zones.to_vec(),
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
                &[],
                super::geometry::Side::Top,
                false,
            ))
            .into_iter()
            .map(str::to_owned)
            .collect(),
            placeable: placeable(&[edge], top_only),
            fixed_position: true,
            zones: styles::ZONES.to_vec(),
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
            top_only: desk.top_only,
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
        top_only: desk.is_some_and(|desk| desk.top_only),
    }
}

pub(super) type Previews = BTreeMap<String, Vec<super::screens::Screen>>;

pub(super) fn previews(inputs: &StatusInputs<'_>) -> Previews {
    inputs.desk.map_or_else(Previews::new, |desk| {
        theme::gallery(inputs.catalogue)
            .map(|source| {
                let mut saved = inputs.saved.clone();
                source.id().clone_into(&mut saved.theme.id);
                let screens = super::screens::as_shown(
                    desk,
                    &saved,
                    inputs.catalogue,
                    inputs.ai_configured,
                    inputs.workspaces,
                );
                (source.id().to_owned(), screens)
            })
            .collect()
    })
}

fn bars_on<'a>(
    id: &str,
    displays: impl IntoIterator<Item = &'a super::Display>,
) -> Vec<BarPreview> {
    displays
        .into_iter()
        .filter(|display| display.id == id)
        .cloned()
        .map(BarPreview::of)
        .collect()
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
    pub zones: Vec<styles::Zone>,
    pub using: Using,
    pub what_shows: Vec<Shows>,
    pub what_shows_differs: bool,
    pub bars: Vec<BarPreview>,
    pub previews: BTreeMap<String, Vec<BarPreview>>,
    pub notch: NotchChoice,
    pub at_notch: bool,
    pub around_notch: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    theme: String,
    palettes: BTreeMap<String, String>,
    focus: BTreeMap<String, ThemeFocus>,
    enabled: bool,
    menu_bar_auto_hide: bool,
    /// Nimble hid the menu bar, so it can offer to show it again.
    menu_bar_hidden_by_nimble: bool,
    displays: Vec<DisplayStatus>,
    /// Displays that aren't connected but still have saved bar settings.
    kept: Vec<String>,
    top_only: bool,
    presets: Vec<PresetSummary>,
    capsules: Vec<&'static str>,
    layout_notice: LayoutNoticeSettings,
    /// Whether each number widget shows its % number, for every display.
    widget_percentages: BTreeMap<&'static str, bool>,
    /// Whether each display's own widget list has each widget on. Undo sends
    /// this back.
    widget_lists: BTreeMap<String, BTreeMap<String, bool>>,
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
pub struct DisplayChange {
    id: String,
    widgets: Option<Vec<WidgetSetting>>,
    position: Option<String>,
    reset_widgets: Option<bool>,
    notch: Option<NotchChoice>,
    widget_display: Option<WidgetDisplay>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetDisplay {
    widget: String,
    display: Option<String>,
    /// For Undo: whether each display's own list had the widget on, from
    /// `widget_lists`. A display left out had no list of its own.
    lists: Option<BTreeMap<String, BTreeMap<String, bool>>>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetPercentages {
    widget: String,
    shown: bool,
}

#[derive(Default)]
struct Change {
    theme: Option<String>,
    palette: Option<PaletteChange>,
    focus: Option<FocusChange>,
    enabled: Option<bool>,
    layout_notice: Option<LayoutNoticeSettings>,
    widget_percentages: Option<WidgetPercentages>,
    forget: Option<String>,
    display: Option<DisplayChange>,
    main: Option<String>,
}

impl Change {
    fn asks(&self) -> bool {
        self.theme.is_some()
            || self.palette.is_some()
            || self.focus.is_some()
            || self.enabled.is_some()
            || self.layout_notice.is_some()
            || self.widget_percentages.is_some()
            || self.forget.is_some()
            || self.display.is_some()
    }
}

/// The widgets that show a % number, each with its own Percentages choice.
pub const PERCENTAGE_WIDGETS: [&str; 5] = ["cpu", "memory", "ai", "battery", "volume"];

impl BarSettings {
    /// Whether this widget shows its % number: its own choice, or the old
    /// single setting until it has one.
    pub fn shows_percentages(&self, widget: &str) -> bool {
        self.widget_percentages
            .get(widget)
            .copied()
            .unwrap_or(self.show_percentages)
    }

    /// The number widgets whose % numbers are hidden.
    pub fn hidden_percentages(&self) -> Vec<&'static str> {
        PERCENTAGE_WIDGETS
            .into_iter()
            .filter(|id| !self.shows_percentages(id))
            .collect()
    }

    fn accept(
        &mut self,
        change: Change,
        connected: &[(String, String, bool)],
        catalogue: &Catalogue,
    ) -> Result<(), String> {
        if let Some(id) = &change.theme {
            self.theme.choose(id, catalogue)?;
        }
        if let Some(palette) = change.palette {
            self.theme.choose_palette(palette, catalogue)?;
        }
        if let Some(focus) = change.focus {
            self.theme.change_focus(focus, catalogue)?;
        }
        if let Some(enabled) = change.enabled {
            self.enabled = enabled;
        }
        if let Some(layout_notice) = change.layout_notice {
            self.layout_notice = layout_notice;
        }
        if let Some(WidgetPercentages { widget, shown }) = change.widget_percentages {
            let Some(&id) = PERCENTAGE_WIDGETS.iter().find(|id| **id == widget) else {
                return Err(format!("{widget} shows no percentages."));
            };
            self.widget_percentages.insert(id.to_owned(), shown);
        }
        if let Some(display) = change.display {
            let everywhere = display
                .widget_display
                .as_ref()
                .filter(|choice| choice.display.is_none() && choice.lists.is_none())
                .map(|choice| choice.widget.clone());
            let before = display.widget_display.as_ref().and_then(|choice| {
                let lists = choice.lists.clone()?;
                Some((choice.widget.clone(), lists))
            });
            self.change_connected(display, connected, change.main.as_deref())?;
            if let Some((widget, lists)) = before {
                self.restore_lists(&widget, &lists, connected, catalogue);
            }
            if let Some(widget) = everywhere {
                self.show_where_the_theme_hides_it(&widget, connected, catalogue);
            }
        }
        if let Some(id) = &change.forget {
            self.forget(id, connected, change.main.as_deref());
        }
        Ok(())
    }

    /// Whether each display's own widget list has each widget on, by the
    /// display's ID while it is connected.
    fn widget_lists(
        &self,
        connected: &[(String, String, bool)],
    ) -> BTreeMap<String, BTreeMap<String, bool>> {
        self.displays
            .iter()
            .filter(|(_, choice)| !choice.widgets.is_empty())
            .map(|(key, choice)| {
                let listed = choice
                    .widgets
                    .iter()
                    .map(|widget| (widget.id.clone(), widget.enabled))
                    .collect();
                (self.connected_id(key, connected).to_owned(), listed)
            })
            .collect()
    }

    fn connected_id<'a>(&self, key: &'a str, connected: &'a [(String, String, bool)]) -> &'a str {
        connected
            .iter()
            .find(|(id, _, _)| self.saved_key(id, connected) == Some(key))
            .map_or(key, |(id, _, _)| id)
    }

    /// Puts one widget back as every display's own list had it, and drops a
    /// list that is left with only what the theme shows anyway.
    fn restore_lists(
        &mut self,
        widget: &str,
        before: &BTreeMap<String, BTreeMap<String, bool>>,
        connected: &[(String, String, bool)],
        catalogue: &Catalogue,
    ) {
        let theme: Option<Vec<WidgetSetting>> = match self.theme.source(catalogue) {
            Source::Shipped(style) => Some(
                what_shows(&[], style, false)
                    .into_iter()
                    .filter(|shown| shown.enabled)
                    .collect(),
            ),
            _ => None,
        };
        let earlier: Vec<_> = self
            .displays
            .iter()
            .filter(|(_, choice)| !choice.widgets.is_empty())
            .map(|(key, _)| {
                let list = before.get(self.connected_id(key, connected));
                (key.clone(), list)
            })
            .collect();
        for (key, list) in earlier {
            let Some(choice) = self.displays.get_mut(&key) else {
                continue;
            };
            match list.and_then(|list| list.get(widget)) {
                Some(on) => {
                    for shown in &mut choice.widgets {
                        if shown.id == widget {
                            shown.enabled = *on;
                        }
                    }
                }
                None => choice.widgets.retain(|shown| shown.id != widget),
            }
            if list.is_none()
                && theme.as_ref().is_some_and(|theme| {
                    let others = theme.iter().filter(|shown| shown.id != widget);
                    choice
                        .widgets
                        .iter()
                        .filter(|shown| shown.id != widget)
                        .eq(others)
                })
            {
                choice.widgets.clear();
            }
        }
    }

    fn show_where_the_theme_hides_it(
        &mut self,
        widget: &str,
        connected: &[(String, String, bool)],
        catalogue: &Catalogue,
    ) {
        let Source::Shipped(style) = self.theme.source(catalogue) else {
            return;
        };
        if style.shows_by_default(widget) {
            return;
        }
        let mut widgets = what_shows(&[], style, false);
        widgets.retain_mut(|shown| {
            shown.enabled |= shown.id == widget;
            shown.enabled
        });
        for (id, name, _) in connected {
            if !self.choice(id, connected).widgets.is_empty() {
                continue;
            }
            let key = self.saved_key(id, connected).unwrap_or(id).to_owned();
            let choice = self.displays.entry(key).or_default();
            choice.name.get_or_insert_with(|| name.clone());
            choice.widgets.clone_from(&widgets);
        }
    }

    fn forget(&mut self, id: &str, connected: &[(String, String, bool)], main: Option<&str>) {
        use crate::runtime::known_displays::display_label;
        let label = self
            .displays
            .remove(id)
            .and_then(|choice| choice.name)
            .map(|name| display_label(&name))
            .filter(|label| !label.is_empty())
            .filter(|label| {
                !self.displays.values().any(|choice| {
                    choice
                        .name
                        .as_deref()
                        .is_some_and(|name| display_label(name) == *label)
                })
            });
        let belongs = |value: &str| {
            value == id
                || label
                    .as_deref()
                    .is_some_and(|label| display_label(value) == label)
        };
        let Some(kept) = self.widget_displays.as_mut() else {
            return;
        };
        match main.map(|main| widget_displays::value_for(main, connected)) {
            Some(main) => {
                for value in kept.values_mut().filter(|value| belongs(value)) {
                    value.clone_from(&main);
                }
            }
            None => kept.retain(|_, value| !belongs(value)),
        }
    }

    fn connected_with<'a>(
        connected: &'a [(String, String, bool)],
        main: Option<&str>,
    ) -> Vec<Connected<'a>> {
        connected
            .iter()
            .map(|(id, name, _)| Connected {
                id,
                name,
                main: main == Some(id.as_str()),
            })
            .collect()
    }

    fn keep_widget_displays(
        &mut self,
        id: &str,
        widgets: &mut [WidgetSetting],
        connected: &[(String, String, bool)],
        main: Option<&str>,
    ) {
        let homes = Homes::of(self, &Self::connected_with(connected, main));
        if homes.is_empty() {
            return;
        }
        let before = self.choice(id, connected).widgets;
        let mut freed = Vec::new();
        for widget in widgets.iter_mut() {
            let Some(here) = homes.shows_on(&widget.id, id) else {
                continue;
            };
            if widget.enabled == here {
                let own = homes
                    .only_on(&widget.id)
                    .is_some_and(|only| only.id.as_deref() == Some(id));
                widget.enabled = before
                    .iter()
                    .find(|saved| saved.id == widget.id)
                    .map_or(own, |saved| saved.enabled);
            } else {
                freed.push(widget.id.clone());
            }
        }
        if let Some(kept) = self.widget_displays.as_mut() {
            for widget in freed {
                kept.remove(&widget);
            }
        }
    }

    fn choose_widget_display(
        &mut self,
        change: WidgetDisplay,
        connected: &[(String, String, bool)],
    ) -> Result<(), String> {
        if !styles::CAPSULES.contains(&change.widget.as_str()) {
            return Err("Nimble doesn’t know that widget.".into());
        }
        let kept = self.widget_displays.get_or_insert_with(BTreeMap::new);
        match change.display.filter(|display| !display.trim().is_empty()) {
            Some(display) => {
                kept.insert(
                    change.widget,
                    widget_displays::value_for(&display, connected),
                );
            }
            None if change.lists.is_some() => {
                kept.remove(&change.widget);
            }
            None => {
                kept.remove(&change.widget);
                for choice in self
                    .displays
                    .values_mut()
                    .filter(|choice| !choice.widgets.is_empty())
                {
                    match choice
                        .widgets
                        .iter_mut()
                        .find(|widget| widget.id == change.widget)
                    {
                        Some(widget) => widget.enabled = true,
                        None => choice.widgets.push(WidgetSetting {
                            id: change.widget.clone(),
                            enabled: true,
                            zone: None,
                        }),
                    }
                }
            }
        }
        Ok(())
    }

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
        mut change: DisplayChange,
        connected: &[(String, String, bool)],
        main: Option<&str>,
    ) -> Result<(), String> {
        if let Some(position) = &change.position
            && styles::parse_position(position).is_none()
        {
            return Err("Choose top, bottom, left, right or outer side.".into());
        }
        if let Some(choice) = change.widget_display.take() {
            self.choose_widget_display(choice, connected)?;
        }
        if let Some(widgets) = change.widgets.as_mut()
            && connected.iter().any(|(id, _, _)| id == &change.id)
        {
            self.keep_widget_displays(&change.id, widgets, connected, main);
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
        let named = self
            .saved_key(&change.id, connected)
            .filter(|key| *key != change.id)
            .map(str::to_owned);
        if let Some(key) = named {
            change.id = key;
        } else {
            self.displays.entry(change.id.clone()).or_default().name = Some(name.clone());
        }
        self.change(change);
        Ok(())
    }

    fn change(&mut self, change: DisplayChange) {
        let entry = self.displays.entry(change.id).or_default();
        if let Some(widgets) = change.widgets {
            entry.widgets = widgets;
        }
        if change.reset_widgets == Some(true) {
            entry.widgets.clear();
        }
        if let Some(position) = change.position.as_deref().and_then(styles::parse_position) {
            entry.position = Some(styles::position_name(position).into());
        }
        if let Some(notch) = change.notch {
            entry.notch = notch;
        }
    }

    /// Saved displays missing from `connected`.
    fn kept(&self, connected: &[&str]) -> Vec<String> {
        self.displays
            .iter()
            .filter(|(id, choice)| {
                !connected.contains(&id.as_str()) && **choice != DisplaySettings::default()
            })
            .map(|(id, _)| id.clone())
            .collect()
    }
}

fn stored(store: &crate::runtime::config::ConfigStore) -> BarSettings {
    crate::runtime::settings::resolve(store, "bar")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn save_change(
    store: &crate::runtime::config::ConfigStore,
    loaded: BarSettings,
    changed: &BarSettings,
) -> Result<String, String> {
    let before = if loaded.displays == changed.displays {
        loaded
    } else {
        stored(store)
    };
    let value = |settings: &BarSettings| serde_json::to_value(settings).map_err(|e| e.to_string());
    crate::runtime::settings::change_bar(store, &value(&before)?, value(changed)?)
        .map_err(|e| e.to_string())
}

pub(super) fn load(app: &tauri::AppHandle) -> BarSettings {
    use tauri::Manager;
    let runtime = app.state::<crate::runtime::RuntimeState>();
    let mut settings = stored(&runtime.store());
    if settings
        .displays
        .values()
        .any(|choice| choice.name.is_none())
    {
        for known in runtime.known_displays() {
            for id in std::iter::once(&known.id).chain(&known.other_ids) {
                if let Some(choice) = settings.displays.get_mut(id) {
                    choice.name.get_or_insert_with(|| known.name.clone());
                }
            }
        }
    }
    if settings.widget_displays.is_none() {
        settings.widget_displays = Some(widget_displays::from_lists(&settings.displays));
    }
    settings
}

fn settle_theme(app: &tauri::AppHandle) {
    use tauri::Manager;
    if !super::window::support().shows_bar {
        return;
    }
    let catalogue = bar_presets::current();
    let store = app.state::<crate::runtime::RuntimeState>().store();
    let settled = crate::runtime::settings::settle_theme(&store, |bar| {
        if !migrate::unsettled(bar, &catalogue) {
            return None;
        }
        let desk = super::current_desk(app)?;
        let main = desk
            .areas
            .iter()
            .find(|area| area.primary)
            .or_else(|| desk.areas.first())?;
        let saved = load(app);
        Some(migrate::theme_of_the_main_display(
            bar,
            &migrate::MainDisplay {
                key: saved.saved_key(&main.id, &super::screens::connected(&desk)),
                kind: display_kind(main.built_in, main.notch_height > 0.0),
                size: (main.full.width, main.full.height),
            },
            &catalogue,
        ))
    });
    match settled {
        Ok(Some(revision)) => crate::runtime::announce_change(app, &revision),
        Ok(None) => {}
        Err(error) => eprintln!("Nimble could not save the Workspace bar theme: {error}"),
    }
}

pub(super) fn settle_theme_in_background(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || settle_theme(&app));
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn bar_settings(
    window: tauri::WebviewWindow,
    theme: Option<String>,
    palette: Option<PaletteChange>,
    focus: Option<FocusChange>,
    enabled: Option<bool>,
    open_menu_bar_settings: Option<bool>,
    hide_menu_bar: Option<bool>,
    layout_notice: Option<LayoutNoticeSettings>,
    widget_percentages: Option<WidgetPercentages>,
    forget: Option<String>,
    display: Option<DisplayChange>,
    reveal_presets_folder: Option<bool>,
) -> Result<Status, String> {
    use tauri::Manager;
    if window.label() != crate::background::MAIN {
        return Err("Open Nimble Settings to change the Workspace bar.".into());
    }
    let app = window.app_handle().clone();
    let mut change = Change {
        theme,
        palette,
        focus,
        enabled,
        layout_notice,
        widget_percentages,
        forget,
        display,
        main: None,
    };
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(not(target_os = "macos"))]
        let _ = (open_menu_bar_settings, hide_menu_bar);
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
        let shows_bar = super::window::support().shows_bar;
        let connected = if shows_bar {
            super::connected_displays(&app)
        } else {
            Vec::new()
        };
        if reveal_presets_folder == Some(true) {
            let folder = app
                .state::<crate::runtime::RuntimeState>()
                .store()
                .folder()
                .to_path_buf();
            crate::runtime::reveal_folder(&bar_presets::folder(&folder))?;
        }
        settle_theme(&app);
        let desk = shows_bar
            .then(|| super::current_desk(&app))
            .flatten()
            .filter(|desk| !desk.areas.is_empty())
            .or_else(super::registry::last_desk);
        change.main = desk.as_ref().and_then(|desk| {
            desk.areas
                .iter()
                .find(|area| area.primary)
                .map(|area| area.id.clone())
        });
        if change.asks() {
            let loaded = load(&app);
            let mut settings = loaded.clone();
            settings.accept(change, &connected, &bar_presets::current())?;
            let store = app.state::<crate::runtime::RuntimeState>().store();
            let revision = save_change(&store, loaded, &settings)?;
            crate::runtime::announce_change(&app, &revision);
        }
        #[cfg(target_os = "macos")]
        if let Some(hidden) = hide_menu_bar {
            let runtime = app.state::<crate::runtime::RuntimeState>();
            super::menu_bar::set_hidden(hidden, runtime.workspace_data())?;
            super::macos::redraw(&app);
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let ai_configured = super::ai_usage::configured(&app);
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let ai_configured = false;
        let mut status = build_status(&StatusInputs {
            saved: &load(&app),
            connected: &connected,
            showing: &super::registry::showing(&app),
            desk: desk.as_ref(),
            windows: &super::registry::windows(&app),
            workspaces: &super::registry::workspaces(&app),
            catalogue: &bar_presets::current(),
            ai_configured,
            #[cfg(target_os = "macos")]
            menu_bar_auto_hide: super::menu_bar::always_hides(),
            #[cfg(not(target_os = "macos"))]
            menu_bar_auto_hide: false,
            #[cfg(target_os = "macos")]
            menu_bar_hidden_by_nimble: super::menu_bar::hidden_by_nimble(
                app.state::<crate::runtime::RuntimeState>().workspace_data(),
            ),
            #[cfg(not(target_os = "macos"))]
            menu_bar_hidden_by_nimble: false,
        });
        if !shows_bar {
            status.kept.clear();
        }
        Ok(status)
    })
    .await
    .map_err(|error| error.to_string())?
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
    pub menu_bar_hidden_by_nimble: bool,
}

pub(super) fn build_status(inputs: &StatusInputs<'_>) -> Status {
    let StatusInputs {
        saved,
        connected,
        showing,
        desk,
        windows,
        catalogue,
        ai_configured,
        menu_bar_auto_hide,
        menu_bar_hidden_by_nimble,
        ..
    } = *inputs;
    let top_only = desk.is_some_and(|desk| desk.top_only);
    let ids: Vec<&str> = connected
        .iter()
        .filter_map(|(id, _, _)| saved.saved_key(id, connected))
        .collect();
    let kept = saved.kept(&ids);
    let previews = previews(inputs);
    let theme = saved.theme.source(catalogue).id();
    let main_of = |id: &str| {
        showing.iter().any(|shown| shown.id == id && shown.main)
            || desk.is_some_and(|desk| desk.areas.iter().any(|area| area.id == id && area.primary))
    };
    let homes = Homes::of(
        saved,
        &connected
            .iter()
            .map(|(id, name, _)| Connected {
                id,
                name,
                main: main_of(id),
            })
            .collect::<Vec<_>>(),
    );
    let displays = connected
        .iter()
        .map(|(id, name, notched)| {
            let shown = showing.iter().find(|shown| &shown.id == id);
            let place = place_of(id, *notched, desk, showing);
            let choice = saved.choice(id, connected);
            let described = describe(
                &choice,
                saved,
                catalogue,
                &place,
                ai_configured,
                (&homes, id),
            );
            let previews: BTreeMap<String, Vec<BarPreview>> = previews
                .iter()
                .map(|(theme, screens)| {
                    let bars = bars_on(id, screens.iter().map(|screen| &screen.display));
                    (theme.clone(), bars)
                })
                .collect();
            let live = if saved.enabled {
                bars_on(id, windows)
            } else {
                Vec::new()
            };
            let bars = if live.is_empty() {
                previews.get(theme).cloned().unwrap_or_default()
            } else {
                live
            };
            DisplayStatus {
                id: id.clone(),
                name: name.clone(),
                notched: *notched,
                fallback: bars
                    .first()
                    .and_then(|bar| bar.display.fallback.clone())
                    .or_else(|| shown.and_then(|shown| shown.fallback.clone())),
                main: main_of(id),
                built_in: place.built_in,
                size: [place.size.0, place.size.1],
                kind: described.kind,
                zones: described.zones,
                using: described.using,
                what_shows: described.what_shows,
                what_shows_differs: described.differs,
                bars,
                previews,
                notch: choice.notch,
                at_notch: described.at_notch,
                around_notch: described.around_notch,
            }
        })
        .collect();
    Status {
        theme: theme.to_owned(),
        palettes: saved.theme.palettes.clone(),
        focus: theme::gallery(catalogue)
            .map(|source| (source.id().to_owned(), saved.theme.focus_of(&source)))
            .collect(),
        enabled: saved.enabled,
        menu_bar_auto_hide,
        menu_bar_hidden_by_nimble,
        displays,
        kept,
        top_only,
        presets: preset_summaries(catalogue, top_only),
        capsules: drawn_capsules(),
        layout_notice: saved.layout_notice.clone(),
        widget_lists: saved.widget_lists(connected),
        widget_percentages: PERCENTAGE_WIDGETS
            .into_iter()
            .map(|id| (id, saved.shows_percentages(id)))
            .collect(),
        preset_problems: problems(catalogue),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BTreeMap, BarSettings, Change, Connected, Described, DisplayChange, DisplayKind,
        DisplaySettings, Homes, NotchChoice, OnlyOn, WidgetSetting, bar_presets, describe,
        place_of, preset_summaries, resolve_display, style_shows, what_shows, with_ai_default,
    };
    use crate::bar::bar_presets::{Catalogue, Edge, Entry};
    use crate::bar::styles;
    use crate::runtime::{config::ConfigStore, settings};
    use serde_json::json;

    fn resolved(
        settings: &BarSettings,
        catalogue: &Catalogue,
        choice: serde_json::Value,
        kind: DisplayKind,
        size: (f64, f64),
    ) -> (String, Edge) {
        let choice: DisplaySettings = serde_json::from_value(choice).unwrap();
        let used = resolve_display(&choice, kind, size, settings, catalogue);
        (used.source.id().to_string(), used.position)
    }

    const EXTERNAL: (DisplayKind, (f64, f64)) = (DisplayKind::External, (3840.0, 2160.0));

    fn saved(value: serde_json::Value) -> BarSettings {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn every_display_shows_the_one_theme_and_only_its_side_differs() {
        let catalogue = Catalogue::default();
        let (kind, size) = EXTERNAL;
        let pick = |bar: &BarSettings, choice| resolved(bar, &catalogue, choice, kind, size);
        let mut bar = BarSettings::default();
        assert_eq!(pick(&bar, json!({})), ("monolith".into(), Edge::Top));
        bar.theme.id = "ember".into();
        for (choice, edge) in [
            (json!({}), Edge::Top),
            (json!({ "position": "outer" }), Edge::Outer),
            (json!({ "position": " Right " }), Edge::Right),
            (json!({ "position": "sideways" }), Edge::Top),
            (json!({ "position": 3 }), Edge::Top),
        ] {
            assert_eq!(
                pick(&bar, choice.clone()),
                ("ember".into(), edge),
                "{choice}"
            );
        }
        bar.theme.id = "deleted".into();
        assert_eq!(
            pick(&bar, json!({ "position": "left" })),
            ("monolith".into(), Edge::Left),
            "a theme file that is gone gives way to Monolith"
        );
    }

    #[test]
    fn a_side_an_earlier_build_gave_a_kind_of_display_still_places_its_bar() {
        let mut bar = saved(json!({
            "theme": { "id": "monolith" },
            "rules": { "external": "ember:bottom", "ultrawide": "outer-rail", "notched": 4 }
        }));
        let catalogue = Catalogue::default();
        let (external, size) = EXTERNAL;
        let edge =
            |bar: &BarSettings, choice, kind, size| resolved(bar, &catalogue, choice, kind, size).1;
        assert_eq!(edge(&bar, json!({}), external, size), Edge::Bottom);
        assert_eq!(
            edge(&bar, json!({ "position": "left" }), external, size),
            Edge::Left,
            "the display's own side wins"
        );
        let wide = (5120.0, 1440.0);
        assert_eq!(edge(&bar, json!({}), external, wide), Edge::Outer);
        assert_eq!(
            edge(
                &bar,
                json!({}),
                DisplayKind::NotchedBuiltIn,
                (1512.0, 982.0)
            ),
            Edge::Top
        );
        bar.rules.ultrawide = "deleted".into();
        assert_eq!(
            edge(&bar, json!({}), external, wide),
            Edge::Bottom,
            "a rule Nimble cannot use gives way to the external one"
        );
    }

    #[test]
    fn a_theme_file_keeps_its_own_side() {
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
        let bar = saved(json!({ "theme": { "id": "studio" } }));
        let (kind, size) = EXTERNAL;
        assert_eq!(
            resolved(&bar, &catalogue, json!({ "position": "top" }), kind, size),
            ("studio".into(), Edge::Bottom)
        );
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
                id: "weather".into(),
                enabled: true,
                zone: None,
            },
        ];
        let listed = ids(what_shows(&own, strip, false));
        assert_eq!(
            listed[0],
            ("network".into(), false),
            "a new widget waits, switched off, ahead of the ones it starts before"
        );
        assert_eq!(listed[1], ("bluetooth".into(), false));
        assert_eq!(listed[2], ("teams".into(), false));
        assert_eq!(listed[3], ("github".into(), false));
        assert_eq!(listed[4], ("clock".into(), true));
        assert_eq!(listed[5], ("cpu".into(), false));
        assert!(!listed.iter().any(|(id, _)| id == "weather"), "not drawn");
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
        saved(json!({
            "enabled": true,
            "theme": { "id": "monolith" },
            "displays": {
                MACBOOK: {
                    "name": "Built-in Retina Display",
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
                HISENSE: { "name": "HISENSE" }
            }
        }))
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
            bar_area: None,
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
        let homes = Homes::of(
            bar,
            &desk
                .areas
                .iter()
                .map(|area| Connected {
                    id: &area.id,
                    name: &area.name,
                    main: area.primary,
                })
                .collect::<Vec<_>>(),
        );
        describe(
            &bar.choice(id, &connected),
            bar,
            &Catalogue::default(),
            &place,
            true,
            (&homes, id),
        )
    }

    #[test]
    fn the_page_reads_the_owner_s_displays_as_monolith_at_the_top() {
        let bar = owner_bar();
        let desk = owner_desk();
        let macbook = described(&bar, MACBOOK, &desk);
        assert_eq!(
            serde_json::to_value(&macbook.using).unwrap(),
            json!({ "position": "top", "side": "top" })
        );
        assert_eq!(macbook.kind, "notched");
        assert!(macbook.at_notch);
        assert_eq!(macbook.around_notch, ["workspaces"]);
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
            "network",
            "bluetooth",
            "teams",
            "github",
            "battery",
            "volume",
            "clock",
        ]);
        assert_eq!(
            &order[..chosen.len()],
            chosen,
            "zone by zone, in the order the bar draws them"
        );
        let hidden: Vec<_> = macbook
            .what_shows
            .iter()
            .filter(|shown| !shown.enabled)
            .map(|shown| shown.id.as_str())
            .collect();
        assert_eq!(
            hidden,
            ["network", "bluetooth", "teams", "github"],
            "new widgets wait to be added"
        );
        assert!(
            !macbook.differs,
            "the MacBook's list draws the same bar as Monolith's own capsules"
        );
        assert_eq!(macbook.zones, styles::ZONES);
        let hisense = described(&bar, HISENSE, &desk);
        assert!(!hisense.at_notch);
        assert!(hisense.around_notch.is_empty());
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
        display.notch = NotchChoice::Notch;
        let hisense = described(&bar, HISENSE, &desk);
        assert_eq!(hisense.zones, styles::ZONES);
        assert_eq!(
            zone_of(&hisense, "workspaces"),
            Some(styles::Zone::Centre),
            "listed round the notch, as on the MacBook"
        );
        assert!(hisense.at_notch);
        bar.displays.get_mut(HISENSE).unwrap().position = Some("bottom".into());
        bar.theme.id = "ember".into();
        let hisense = described(&bar, HISENSE, &desk);
        assert!(!hisense.at_notch);
        assert_eq!(
            hisense.zones,
            styles::ZONES,
            "a notch is drawn only at the top"
        );
    }

    #[test]
    fn a_capsule_s_zone_loads_leniently_and_a_list_without_zones_saves_unchanged() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path()).upgraded();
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

    #[test]
    fn a_display_that_only_moved_one_capsule_keeps_the_theme_s_own_order() {
        let orchid = styles::get("orchid").unwrap();
        let own = [WidgetSetting {
            id: "clock".into(),
            enabled: true,
            zone: Some(styles::Zone::End),
        }];
        let order: Vec<_> = what_shows(&own, orchid, false)
            .into_iter()
            .filter(|widget| widget.enabled)
            .map(|widget| widget.id)
            .collect();
        assert_eq!(
            order,
            [
                "clock",
                "workspaces",
                "frontApp",
                "cpu",
                "memory",
                "battery",
                "volume"
            ],
            "the Workspaces still lead the front app"
        );
    }

    fn zones_of(described: &Described) -> Vec<(&str, styles::Zone, Vec<styles::Zone>)> {
        described
            .what_shows
            .iter()
            .map(|shown| (shown.id.as_str(), shown.zone, shown.zones.clone()))
            .collect()
    }

    fn moved(bar: &mut BarSettings, id: &str, moves: &[(&str, styles::Zone)]) {
        let list = &mut bar.displays.entry(id.into()).or_default().widgets;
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
        let mut bar = owner_bar();
        let desk = owner_desk();
        for style in styles::shipped() {
            bar.theme.id = style.id.into();
            for position in ["top", "bottom", "left"] {
                for id in [MACBOOK, HISENSE] {
                    let display = bar.displays.entry(id.into()).or_default();
                    display.position = Some(position.into());
                    let described = described(&bar, id, &desk);
                    let name = format!("{} {position} on {id}", style.id);
                    assert_eq!(described.zones, styles::ZONES, "{name}");
                    let round_notch = id == MACBOOK && position == "top";
                    for (capsule, zone, zones) in zones_of(&described) {
                        if round_notch && style.around_notch.contains(&capsule) {
                            assert_eq!(zone, styles::Zone::Centre, "{name} {capsule}");
                            assert_eq!(zones, [styles::Zone::Centre], "{name} {capsule}");
                        } else {
                            assert_eq!(zones, styles::ZONES, "{name} {capsule}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_moved_capsule_is_listed_where_it_now_sits_on_a_notched_display_too() {
        use styles::Zone::{Centre, Start};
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
            Some(Centre),
            "the middle is the room next to the camera"
        );
    }

    #[test]
    fn a_theme_with_one_column_lists_and_places_every_widget_there() {
        let spine = styles::spine();
        let widgets: Vec<WidgetSetting> = serde_json::from_value(json!([
            { "id": "clock", "enabled": true, "zone": "end" },
            { "id": "cpu", "enabled": true },
            { "id": "battery", "enabled": false, "zone": "start" }
        ]))
        .unwrap();
        for at_notch in [false, true] {
            let shows = style_shows(&widgets, &spine, false, at_notch);
            assert_eq!(shows.len(), styles::drawn(&styles::CAPSULES).len());
            for shown in shows {
                assert_eq!(shown.zones, [styles::Zone::Centre], "{}", shown.id);
                assert_eq!(shown.zone, styles::Zone::Centre, "{}", shown.id);
            }
        }
    }

    fn connected() -> [(String, String, bool); 2] {
        [
            (MACBOOK.into(), "Built-in Retina Display".into(), true),
            (HISENSE.into(), "HISENSE".into(), false),
        ]
    }

    fn send(bar: &mut BarSettings, request: serde_json::Value) -> Result<(), String> {
        let change: DisplayChange = serde_json::from_value(request).unwrap();
        bar.change_connected(change, &connected(), None)
    }

    fn readings_on_the_hisense() -> BarSettings {
        let mut bar = owner_bar();
        bar.displays.get_mut(MACBOOK).unwrap().widgets = vec![
            WidgetSetting {
                id: "workspaces".into(),
                enabled: true,
                zone: None,
            },
            WidgetSetting {
                id: "cpu".into(),
                enabled: false,
                zone: None,
            },
        ];
        bar.displays.get_mut(HISENSE).unwrap().widgets = vec![WidgetSetting {
            id: "cpu".into(),
            enabled: true,
            zone: None,
        }];
        bar
    }

    fn cpu_on(bar: &BarSettings, id: &str) -> Option<bool> {
        bar.displays[id]
            .widgets
            .iter()
            .find(|widget| widget.id == "cpu")
            .map(|widget| widget.enabled)
    }

    #[test]
    fn a_widget_kept_to_a_display_is_saved_by_name_and_every_display_shows_it_again() {
        let mut bar = readings_on_the_hisense();
        let only_hisense =
            json!({ "id": MACBOOK, "widgetDisplay": { "widget": "cpu", "display": HISENSE } });
        send(&mut bar, only_hisense).unwrap();
        assert_eq!(
            bar.widget_displays,
            Some(BTreeMap::from([("cpu".into(), "HISENSE".into())]))
        );
        let mut desk = owner_desk();
        for area in &mut desk.areas {
            if let Some((_, name, _)) = connected().into_iter().find(|(id, _, _)| *id == area.id) {
                area.name = name;
            }
        }
        let on_laptop = described(&bar, MACBOOK, &desk);
        let cpu = on_laptop
            .what_shows
            .iter()
            .find(|shown| shown.id == "cpu")
            .unwrap();
        assert!(!cpu.enabled);
        assert_eq!(
            cpu.only_on,
            Some(OnlyOn {
                value: "HISENSE".into(),
                name: "HISENSE".into(),
                id: Some(HISENSE.into()),
            })
        );

        let every = json!({ "id": MACBOOK, "widgetDisplay": { "widget": "cpu", "display": null } });
        send(&mut bar, every).unwrap();
        assert_eq!(bar.widget_displays, Some(BTreeMap::new()));
        assert_eq!(cpu_on(&bar, MACBOOK), Some(true));
        assert_eq!(cpu_on(&bar, HISENSE), Some(true));

        let unknown =
            json!({ "id": MACBOOK, "widgetDisplay": { "widget": "weather", "display": null } });
        assert_eq!(
            send(&mut bar, unknown).unwrap_err(),
            "Nimble doesn’t know that widget."
        );
    }

    #[test]
    fn undoing_a_hidden_kept_widget_keeps_it_to_its_display_again() {
        let mut bar = readings_on_the_hisense();
        let kept = BTreeMap::from([("cpu".to_owned(), "HISENSE".to_owned())]);
        bar.widget_displays = Some(kept.clone());
        let hide = json!({ "id": HISENSE, "widgets": [{ "id": "cpu", "enabled": false }] });
        send(&mut bar, hide).unwrap();
        assert_eq!(bar.widget_displays, Some(BTreeMap::new()));
        let undo = json!({
            "id": HISENSE,
            "widgetDisplay": { "widget": "cpu", "display": HISENSE },
            "widgets": [{ "id": "cpu", "enabled": true }],
        });
        send(&mut bar, undo).unwrap();
        assert_eq!(bar.widget_displays, Some(kept));
    }

    #[test]
    fn undoing_where_a_hidden_widget_shows_hides_it_on_every_display_again() {
        let ask = |bar: &mut BarSettings, choice: serde_json::Value| {
            let display = json!({ "id": MACBOOK, "widgetDisplay": choice });
            let change = Change {
                display: Some(serde_json::from_value(display).unwrap()),
                ..Change::default()
            };
            bar.accept(change, &connected(), &Catalogue::default())
                .unwrap();
        };
        let saved = |bar: &BarSettings| {
            (
                bar.widget_lists(&connected()),
                bar.widget_displays.clone().unwrap_or_default(),
            )
        };
        let own_lists = readings_on_the_hisense();
        let mut theme_lists = readings_on_the_hisense();
        for choice in theme_lists.displays.values_mut() {
            choice.widgets.clear();
        }
        for start in [own_lists, theme_lists] {
            for widget in ["cpu", "network"] {
                let mut bar = start.clone();
                let hidden = saved(&bar);
                ask(&mut bar, json!({ "widget": widget, "display": HISENSE }));
                let kept = saved(&bar);
                ask(&mut bar, json!({ "widget": widget, "display": null }));
                ask(
                    &mut bar,
                    json!({ "widget": widget, "display": HISENSE, "lists": kept.0 }),
                );
                assert_eq!(saved(&bar), kept, "{widget}");
                ask(
                    &mut bar,
                    json!({ "widget": widget, "display": null, "lists": hidden.0 }),
                );
                assert_eq!(saved(&bar), hidden, "{widget}");
            }
        }
    }

    #[test]
    fn a_widget_the_theme_hides_shows_on_every_display_when_asked() {
        let mut bar = readings_on_the_hisense();
        bar.displays.get_mut(HISENSE).unwrap().widgets.clear();
        let shown = |bar: &BarSettings, id: &str| -> Vec<String> {
            described(bar, id, &owner_desk())
                .what_shows
                .into_iter()
                .filter(|shown| shown.enabled)
                .map(|shown| shown.id)
                .collect()
        };
        let before = shown(&bar, HISENSE);
        assert!(!before.contains(&"network".to_owned()));
        let change = Change {
            display: Some(
                serde_json::from_value(json!({
                    "id": MACBOOK, "widgetDisplay": { "widget": "network", "display": null }
                }))
                .unwrap(),
            ),
            ..Change::default()
        };
        bar.accept(change, &connected(), &Catalogue::default())
            .unwrap();
        assert!(shown(&bar, MACBOOK).contains(&"network".to_owned()));
        let after = shown(&bar, HISENSE);
        assert!(after.contains(&"network".to_owned()), "{after:?}");
        assert!(before.iter().all(|id| after.contains(id)), "{after:?}");
        assert_eq!(after.len(), before.len() + 1);
    }

    #[test]
    fn arranging_keeps_each_display_s_own_list_and_hiding_a_kept_widget_where_it_shows_frees_it() {
        let mut bar = readings_on_the_hisense();
        bar.widget_displays = Some(BTreeMap::from([("cpu".into(), "HISENSE".into())]));
        let laptop_only = [(
            MACBOOK.to_owned(),
            "Built-in Retina Display".to_owned(),
            true,
        )];
        let arrange = |bar: &mut BarSettings, cpu: bool| {
            let change: DisplayChange = serde_json::from_value(json!({
                "id": MACBOOK,
                "widgets": [
                    { "id": "cpu", "enabled": cpu },
                    { "id": "workspaces", "enabled": true, "zone": "end" }
                ]
            }))
            .unwrap();
            bar.change_connected(change, &laptop_only, Some(MACBOOK))
                .unwrap();
        };
        arrange(&mut bar, true);
        assert_eq!(
            cpu_on(&bar, MACBOOK),
            Some(false),
            "the CPU shows on the laptop only while the HISENSE is unplugged"
        );
        assert!(bar.widget_displays.as_ref().unwrap().contains_key("cpu"));

        arrange(&mut bar, false);
        assert_eq!(cpu_on(&bar, MACBOOK), Some(false));
        assert_eq!(bar.widget_displays, Some(BTreeMap::new()));
    }

    #[test]
    fn forgetting_a_display_hands_its_widgets_to_the_main_display() {
        let forget = |main: Option<&str>| {
            let mut bar = readings_on_the_hisense();
            bar.widget_displays = Some(BTreeMap::from([
                ("cpu".into(), "HISENSE".into()),
                ("clock".into(), MACBOOK.into()),
            ]));
            bar.accept(
                Change {
                    forget: Some(HISENSE.into()),
                    main: main.map(str::to_owned),
                    ..Change::default()
                },
                &connected()[..1],
                &Catalogue::default(),
            )
            .unwrap();
            bar.widget_displays.unwrap()
        };
        assert_eq!(
            forget(Some(MACBOOK)),
            BTreeMap::from([
                ("clock".into(), MACBOOK.into()),
                ("cpu".into(), "Built-in Retina Display".into())
            ])
        );
        assert_eq!(
            forget(None),
            BTreeMap::from([("clock".into(), MACBOOK.into())])
        );
    }

    #[test]
    fn the_page_places_a_bar_on_any_side_and_a_side_nimble_lacks_is_refused() {
        let mut bar = owner_bar();
        send(&mut bar, json!({ "id": HISENSE, "position": "left" })).unwrap();
        assert_eq!(bar.displays[HISENSE].position.as_deref(), Some("left"));
        assert_eq!(described(&bar, HISENSE, &owner_desk()).using.side, "left");
        let before = bar.clone();
        assert_eq!(
            send(&mut bar, json!({ "id": HISENSE, "position": "sideways" })).unwrap_err(),
            "Choose top, bottom, left, right or outer side."
        );
        assert_eq!(bar, before);
    }

    #[test]
    fn a_change_of_theme_palette_and_focus_is_saved_once_and_a_wrong_one_changes_nothing() {
        let change = |value: serde_json::Value| Change {
            theme: value["theme"].as_str().map(str::to_owned),
            palette: serde_json::from_value(value["palette"].clone()).ok(),
            focus: serde_json::from_value(value["focus"].clone()).ok(),
            enabled: value["enabled"].as_bool(),
            ..Change::default()
        };
        let catalogue = Catalogue::default();
        let mut bar = owner_bar();
        assert!(!change(json!({})).asks());
        let request = change(json!({
            "theme": "ember",
            "palette": { "theme": "ember", "name": "Garnet" },
            "focus": { "theme": "ember", "overrides": { "opacity": 40, "color": "theme" } },
            "enabled": false
        }));
        assert!(request.asks());
        bar.accept(request, &connected(), &catalogue).unwrap();
        let written = serde_json::to_value(&bar).unwrap();
        assert_eq!(
            written["theme"],
            json!({
                "id": "ember",
                "palettes": { "ember": "Garnet" },
                "focus": { "ember": { "opacity": 40 } }
            })
        );
        assert_eq!(written["enabled"], false);
        assert_eq!(
            bar.accept(
                change(json!({ "theme": "nonexistent" })),
                &connected(),
                &catalogue
            )
            .unwrap_err(),
            "Nimble can’t find that theme."
        );
        assert_eq!(serde_json::to_value(&bar).unwrap(), written);
    }

    #[test]
    fn resetting_widgets_clears_the_display_s_list_and_keeps_its_side() {
        let mut bar = owner_bar();
        send(&mut bar, json!({ "id": MACBOOK, "position": "bottom" })).unwrap();
        send(&mut bar, json!({ "id": MACBOOK, "resetWidgets": true })).unwrap();
        assert!(bar.displays[MACBOOK].widgets.is_empty());
        assert_eq!(bar.displays[MACBOOK].position.as_deref(), Some("bottom"));
    }

    #[test]
    fn a_saved_zone_is_reported_beside_where_the_widget_sits() {
        let mut bar = owner_bar();
        let list = json!([
            { "id": "clock", "enabled": true, "zone": "centre" },
            { "id": "battery", "enabled": true }
        ]);
        send(&mut bar, json!({ "id": MACBOOK, "widgets": list })).unwrap();
        let macbook = described(&bar, MACBOOK, &owner_desk());
        let of = |id: &str| macbook.what_shows.iter().find(|shown| shown.id == id);
        let clock = of("clock").unwrap();
        assert_eq!(clock.zone, styles::Zone::Centre);
        assert_eq!(clock.saved, Some(styles::Zone::Centre));
        assert_eq!(of("battery").unwrap().saved, None);
    }

    #[test]
    fn a_display_s_widgets_stay_with_it_when_the_theme_changes() {
        let mut bar = owner_bar();
        let list = json!([{ "id": "clock", "enabled": true, "zone": "start" }]);
        send(&mut bar, json!({ "id": MACBOOK, "widgets": list })).unwrap();
        for theme in ["monolith", "ember"] {
            bar.theme.id = theme.into();
            let macbook = described(&bar, MACBOOK, &owner_desk());
            let clock = macbook.what_shows.iter().find(|shown| shown.id == "clock");
            assert_eq!(clock.unwrap().zone, styles::Zone::Start, "{theme}");
            assert!(macbook.differs, "{theme}");
        }
        assert_eq!(
            serde_json::to_value(&bar.displays[MACBOOK].widgets).unwrap(),
            list
        );
        assert!(bar.displays[HISENSE].widgets.is_empty());
    }

    #[test]
    fn a_widget_list_nimble_cannot_read_keeps_the_rest_and_the_bar_on() {
        let list = json!([{ "id": "cpu", "enabled": "no" }, 7, { "id": "clock", "zone": "end" }]);
        for (widgets, kept) in [(json!("pill"), 0), (json!({}), 0), (list, 1)] {
            let loaded = saved(json!({
                "enabled": true,
                "displays": { "d": { "widgets": widgets, "notch": "wide" } }
            }));
            assert!(loaded.enabled);
            assert_eq!(loaded.displays["d"].widgets.len(), kept);
            assert_eq!(loaded.displays["d"].notch, NotchChoice::Automatic);
        }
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
    fn each_display_saves_its_notch_choice_and_automatic_is_saved_as_no_choice() {
        let mut bar = owner_bar();
        let desk = owner_desk();
        for (id, choice, at_notch) in [
            (HISENSE, "notch", true),
            (HISENSE, "none", false),
            (HISENSE, "automatic", false),
            (MACBOOK, "notch", true),
            (MACBOOK, "none", false),
            (MACBOOK, "automatic", true),
        ] {
            send(&mut bar, json!({ "id": id, "notch": choice })).unwrap();
            assert_eq!(
                described(&bar, id, &desk).at_notch,
                at_notch,
                "{id} {choice}"
            );
            let saved = serde_json::to_value(&bar).unwrap();
            let wanted = (choice != "automatic").then(|| json!(choice));
            assert_eq!(saved["displays"][id].get("notch"), wanted.as_ref(), "{id}");
        }
        assert!(
            serde_json::from_value::<DisplayChange>(json!({ "id": "d", "notch": "wide" })).is_err()
        );
    }

    #[test]
    fn a_notch_turned_off_lists_the_widgets_as_on_a_plain_display() {
        let mut bar = owner_bar();
        send(&mut bar, json!({ "id": MACBOOK, "notch": "none" })).unwrap();
        let status = owner_status(&bar);
        let macbook = &status["displays"][0];
        assert_eq!(macbook["notched"], true, "the page still offers the choice");
        assert_eq!(macbook["kind"], "notched");
        assert_eq!(macbook["notch"], "none");
        assert_eq!(macbook["atNotch"], false);
        assert_eq!(macbook["aroundNotch"], json!([]));
        assert_eq!(macbook["zones"], json!(["start", "centre", "end"]));
        assert_eq!(macbook["bars"][0]["display"]["notchWidth"], 0.0);
    }

    #[test]
    fn the_page_reads_every_theme_s_focus_style_and_each_display_s_notch() {
        let mut bar = owner_bar();
        send(&mut bar, json!({ "id": HISENSE, "notch": "notch" })).unwrap();
        bar.theme.palettes.insert("ember".into(), "Garnet".into());
        bar.theme.focus = serde_json::from_value(json!({ "ember": { "opacity": 40 } })).unwrap();
        let status = owner_status(&bar);
        assert_eq!(status["theme"], "monolith");
        assert_eq!(status["palettes"], json!({ "ember": "Garnet" }));
        let focus = status["focus"].as_object().unwrap();
        assert_eq!(
            focus.keys().collect::<Vec<_>>(),
            [
                "capsule",
                "ember",
                "folio",
                "halo",
                "monolith",
                "orchid",
                "overdrive",
                "tide",
                "transit"
            ]
        );
        assert_eq!(focus["ember"]["defaults"]["opacity"], 55);
        assert_eq!(focus["ember"]["overrides"], json!({ "opacity": 40 }));
        assert_eq!(focus["monolith"]["overrides"], json!({}));
        assert_eq!(
            focus["monolith"]["accent"],
            json!({ "dark": "#ecedef", "light": "#0e1014" })
        );
        let hisense = &status["displays"][1];
        assert_eq!(hisense["notched"], false);
        assert_eq!(hisense["notch"], "notch");
        assert_eq!(hisense["atNotch"], true);
        assert_eq!(hisense["aroundNotch"], json!(["workspaces"]));
        assert_eq!(hisense["bars"][0]["display"]["drawnNotch"], true);
        assert_eq!(hisense["bars"][0]["display"]["notchWidth"], 185.0);
        assert!(
            status["displays"][0]["bars"][0]["display"]
                .get("drawnNotch")
                .is_none()
        );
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
                "monolith",
                "ember",
                "halo",
                "capsule",
                "overdrive",
                "orchid",
                "folio",
                "transit",
                "tide",
                "studio"
            ]
        );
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
        let capsule = serde_json::to_value(&all[3]).unwrap();
        assert_eq!(
            (capsule["name"].as_str(), capsule["source"].as_str()),
            (Some("Dynamic Capsule"), Some("shipped"))
        );
        let overdrive = serde_json::to_value(&all[4]).unwrap();
        assert_eq!(
            (overdrive["name"].as_str(), overdrive["source"].as_str()),
            (Some("Overdrive"), Some("shipped"))
        );
        let orchid = serde_json::to_value(&all[5]).unwrap();
        assert_eq!(
            (orchid["name"].as_str(), orchid["source"].as_str()),
            (Some("Orchid"), Some("shipped"))
        );
        let studio = serde_json::to_value(&all[9]).unwrap();
        assert_eq!(studio["source"], "file");
        assert_eq!(studio["fixedPosition"], true);
        assert_eq!(studio["positions"], json!(["left"]));
        for theme in [&value, &ember, &studio] {
            assert_eq!(theme["zones"], json!(["start", "centre", "end"]));
        }
        assert_eq!(
            studio["defaultCapsules"],
            json!(styles::drawn(&["workspaces", "ai", "clock"]))
        );
        let gnome = preset_summaries(&catalogue, true);
        assert!(gnome[0].placeable["top"].ok);
        assert!(!gnome[0].placeable["left"].ok);
        assert!(gnome[9].placeable["left"].reason.is_some());
    }

    #[test]
    fn with_the_bar_off_the_page_still_gets_each_display_s_bar_and_previews() {
        let mut bar = owner_bar();
        bar.enabled = false;
        let status = status_of(&bar, &owner_desk(), &[]);
        assert_eq!(status["enabled"], false);
        for (n, size) in [(0, json!([1512.0, 982.0])), (1, json!([3840.0, 2160.0]))] {
            let display = &status["displays"][n];
            assert_eq!(display["size"], size);
            assert_eq!(display["bars"], display["previews"]["monolith"]);
            let shown = &display["bars"][0]["display"];
            assert_eq!(shown["layout"], "capsules");
            assert_eq!(shown["barPreset"], "monolith");
        }
        let ember = &status["displays"][1]["previews"]["ember"][0]["display"];
        assert_eq!(ember["shape"]["side"], "top");
        assert_eq!(ember["layout"], "full");
    }

    #[test]
    fn without_a_display_the_page_still_gets_the_themes_and_their_focus_styles() {
        let status = serde_json::to_value(super::build_status(&super::StatusInputs {
            saved: &owner_bar(),
            connected: &[],
            showing: &[],
            desk: None,
            windows: &[],
            workspaces: &crate::bar::Workspaces::default(),
            catalogue: &Catalogue::default(),
            ai_configured: false,
            menu_bar_auto_hide: false,
            menu_bar_hidden_by_nimble: false,
        }))
        .unwrap();
        assert_eq!(status["displays"], json!([]));
        assert_eq!(status["theme"], "monolith");
        let themes: Vec<_> = status["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|theme| theme["id"].clone())
            .collect();
        assert_eq!(
            themes,
            [
                "monolith",
                "ember",
                "halo",
                "capsule",
                "overdrive",
                "orchid",
                "folio",
                "transit",
                "tide",
            ]
        );
        assert_eq!(status["focus"].as_object().unwrap().len(), 9);
    }

    #[test]
    fn the_status_before_any_bar_is_drawn_matches_the_status_once_it_is() {
        let on = owner_bar();
        let mut off = owner_bar();
        off.enabled = false;
        let after = owner_status(&on);
        let mut before = status_of(&off, &owner_desk(), &[]);
        before["enabled"] = true.into();
        assert_eq!(before, after);
        assert_eq!(after["displays"][0]["builtIn"], true);
        assert_eq!(after["displays"][1]["builtIn"], false);
    }

    fn status_of(
        bar: &BarSettings,
        desk: &crate::bar::registry::Desk,
        windows: &[crate::bar::Display],
    ) -> serde_json::Value {
        let status = super::build_status(&super::StatusInputs {
            saved: bar,
            connected: &connected(),
            showing: &crate::bar::registry::showing_of(windows.iter()),
            desk: Some(desk),
            windows,
            workspaces: &crate::bar::Workspaces::default(),
            catalogue: &Catalogue::default(),
            ai_configured: true,
            menu_bar_auto_hide: true,
            menu_bar_hidden_by_nimble: false,
        });
        serde_json::to_value(&status).unwrap()
    }

    fn owner_status(bar: &BarSettings) -> serde_json::Value {
        let desk = owner_desk();
        let workspaces = crate::bar::Workspaces::default();
        let windows: Vec<crate::bar::Display> =
            crate::bar::screens::as_shown(&desk, bar, &Catalogue::default(), true, &workspaces)
                .into_iter()
                .map(|screen| screen.display)
                .collect();
        status_of(bar, &desk, &windows)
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
    fn the_bar_is_opt_in_and_uses_shared_settings() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path()).upgraded();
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
        let store = ConfigStore::new(folder.path()).upgraded();
        let mut bar = BarSettings::default();
        bar.change(DisplayChange {
            id: "external".into(),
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
        assert_eq!(
            loaded.displays["external"].position.as_deref(),
            Some("right")
        );
        assert_eq!(loaded.displays["external"].widgets.len(), 2);
        assert_eq!(loaded.displays["built-in"], DisplaySettings::default());
        assert!(
            settings::check_settings(&json!({"bar": {"displays": {"x": {"name": 3}}}})).is_err()
        );
    }

    #[test]
    fn a_hand_edited_side_or_rule_that_is_not_text_leaves_the_bar_on() {
        let loaded = saved(json!({
            "enabled": true,
            "displays": { "d": { "position": 1, "notch": "none" } },
            "rules": { "external": 3, "notched": "rail" }
        }));
        assert!(loaded.enabled);
        assert_eq!(loaded.displays["d"].position, None);
        assert_eq!(loaded.displays["d"].notch, NotchChoice::None);
        assert_eq!(loaded.rules.external, styles::DEFAULT);
        assert_eq!(loaded.rules.notched, "rail");
    }

    const MISREAD_BAR: &str = r#"version = 2

[settings.bar]
enabled = true

[settings.bar.displays.studio]
name = "Studio Display"
note = "left"
widgets = [{ id = "cpu" }, { id = "battery", enabled = "no" }]
"#;

    fn change_in(text: &str, change: Change) -> String {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.toml");
        std::fs::write(&file, text).unwrap();
        let store = ConfigStore::new(folder.path());
        let loaded = super::stored(&store);
        let mut settings = loaded.clone();
        settings.accept(change, &[], &Catalogue::default()).unwrap();
        super::save_change(&store, loaded, &settings).unwrap();
        std::fs::read_to_string(file).unwrap()
    }

    #[test]
    fn choosing_a_theme_leaves_what_nimble_cannot_read_and_adds_no_other_setting() {
        let saved = change_in(
            MISREAD_BAR,
            Change {
                theme: Some("ember".into()),
                ..Change::default()
            },
        );
        assert_eq!(
            saved,
            format!("{MISREAD_BAR}\n[settings.bar.theme]\nfocus = {{}}\nid = \"ember\"\n")
        );
    }

    #[test]
    fn changing_a_display_keeps_its_unreadable_widgets_and_notes() {
        let widgets = |ids: &[&str]| {
            let list = ids.iter().map(|id| WidgetSetting {
                id: (*id).into(),
                enabled: true,
                zone: None,
            });
            Change {
                display: Some(DisplayChange {
                    id: "studio".into(),
                    widgets: Some(list.collect()),
                    ..DisplayChange::default()
                }),
                ..Change::default()
            }
        };
        let saved = change_in(MISREAD_BAR, widgets(&["cpu", "clock"]));
        assert!(saved.contains("note = \"left\""), "{saved}");
        assert!(
            saved.contains(r#"{ id = "cpu" }, { id = "battery", enabled = "no" }"#),
            "{saved}"
        );
        assert!(saved.contains(r#"id = "clock""#), "{saved}");
        let forgotten = change_in(
            MISREAD_BAR,
            Change {
                forget: Some("studio".into()),
                ..Change::default()
            },
        );
        assert!(!forgotten.contains("studio"), "{forgotten}");
    }

    #[test]
    fn moving_an_older_bar_to_themes_keeps_its_unreadable_widgets() {
        for widgets in [
            r#"[{ id = "cpu" }, { id = "battery", enabled = "no" }]"#,
            r#"[{ id = "battery", enabled = "no" }]"#,
        ] {
            let text = format!(
                "version = 2\n\n[settings.bar.displays.studio]\nlayout = \"capsules\"\nwidgets = {widgets}\n"
            );
            let saved = change_in(
                &text,
                Change {
                    enabled: Some(true),
                    ..Change::default()
                },
            );
            assert!(saved.contains(&format!("widgets = {widgets}")), "{saved}");
            assert!(!saved.contains("layout ="), "{saved}");
        }
    }

    #[test]
    fn a_change_to_one_window_focus_style_keeps_another_nimble_cannot_read() {
        let text = "version = 2\n\n[settings.bar]\nenabled = false\n\n[settings.bar.theme]\nid = \"ember\"\n\n[settings.bar.theme.focus.ember]\nmark = \"neon\"\nnote = \"mine\"\n";
        let saved = change_in(
            text,
            Change {
                enabled: Some(true),
                ..Change::default()
            },
        );
        assert_eq!(saved, text.replace("false", "true"));
    }

    #[test]
    fn a_unique_name_recovers_bar_settings_after_the_display_id_changes() {
        let mut bar = BarSettings::default();
        let change = |id: &str, position: &str| DisplayChange {
            id: id.into(),
            position: Some(position.into()),
            ..DisplayChange::default()
        };
        bar.change_connected(
            change("old", "left"),
            &[("old".into(), "Studio".into(), false)],
            None,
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
        bar.change_connected(change("new", "right"), &screens[..1], None)
            .unwrap();
        assert!(!bar.displays.contains_key("new"));
        assert_eq!(
            bar.choice("new", &screens[..1]).position.as_deref(),
            Some("right")
        );
    }

    #[test]
    fn changing_a_display_matched_by_name_keeps_its_section_and_comments() {
        let folder = tempfile::tempdir().unwrap();
        let text = "version = 2\n\n# The big one\n[settings.bar.displays.studio]\nname = \"Dell U2723QE\" # On the desk\nposition = \"top\" # For now\n";
        std::fs::write(folder.path().join("settings.toml"), text).unwrap();
        let store = ConfigStore::new(folder.path());
        let mut bar: BarSettings =
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap();
        bar.change_connected(
            DisplayChange {
                id: "DELL.1".into(),
                position: Some("bottom".into()),
                ..DisplayChange::default()
            },
            &[("DELL.1".into(), "DELL U2723QE".into(), false)],
            None,
        )
        .unwrap();
        settings::save(&store, "bar", serde_json::to_value(&bar).unwrap()).unwrap();
        let written = std::fs::read_to_string(folder.path().join("settings.toml")).unwrap();
        for kept in [
            "# The big one\n[settings.bar.displays.studio]\nname = \"Dell U2723QE\" # On the desk\n",
            "position = \"bottom\" # For now\n",
        ] {
            assert!(written.contains(kept), "{written}");
        }
        assert!(!written.contains("DELL.1"), "{written}");
    }

    #[test]
    fn a_display_that_is_not_connected_can_still_change_its_side() {
        let mut bar = BarSettings::default();
        let pick = |id: &str, position: &str| DisplayChange {
            id: id.into(),
            position: Some(position.into()),
            ..DisplayChange::default()
        };
        bar.change_connected(
            pick("macbook", "left"),
            &[("macbook".into(), "MacBook Pro".into(), true)],
            None,
        )
        .unwrap();
        bar.change_connected(pick("macbook", "right"), &[], None)
            .unwrap();
        assert_eq!(bar.displays["macbook"].position.as_deref(), Some("right"));
        assert!(
            bar.change_connected(pick("never-seen", "left"), &[], None)
                .is_err()
        );
    }

    #[test]
    fn forgetting_a_display_deletes_its_bar_settings() {
        let mut bar = BarSettings::default();
        for id in ["external", "built-in", "plain"] {
            bar.change(DisplayChange {
                id: id.into(),
                position: (id != "plain").then(|| "left".into()),
                ..DisplayChange::default()
            });
        }
        assert_eq!(bar.kept(&["built-in"]), ["external"]);
        bar.accept(
            Change {
                forget: Some("external".into()),
                ..Change::default()
            },
            &[],
            &Catalogue::default(),
        )
        .unwrap();
        assert!(!bar.displays.contains_key("external"));
        assert!(bar.kept(&["built-in"]).is_empty());
        assert!(bar.displays.contains_key("built-in"));
    }

    #[test]
    fn a_bar_saved_before_layout_notices_shows_them_and_keeps_a_later_choice() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path()).upgraded();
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
    fn each_number_widget_keeps_its_own_percentages_choice_starting_from_the_old_one() {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path()).upgraded();
        let load = || -> BarSettings {
            serde_json::from_value(settings::resolve(&store, "bar").unwrap()).unwrap()
        };
        assert!(BarSettings::default().hidden_percentages().is_empty());
        settings::save(
            &store,
            "bar",
            json!({"enabled": true, "showPercentages": false}),
        )
        .unwrap();
        let mut bar = load();
        assert_eq!(
            bar.hidden_percentages(),
            ["cpu", "memory", "ai", "battery", "volume"],
            "the old single setting starts every widget"
        );
        for (widget, wanted) in [("cpu", true), ("battery", true), ("cpu", false)] {
            let change = Change {
                widget_percentages: Some(super::WidgetPercentages {
                    widget: widget.into(),
                    shown: wanted,
                }),
                ..Change::default()
            };
            assert!(change.asks());
            bar.accept(change, &[], &Catalogue::default()).unwrap();
            settings::save(&store, "bar", serde_json::to_value(&bar).unwrap()).unwrap();
            assert_eq!(load().shows_percentages(widget), wanted);
        }
        let saved = load();
        assert_eq!(
            saved.hidden_percentages(),
            ["cpu", "memory", "ai", "volume"]
        );
        assert!(!saved.show_percentages, "the old setting stays as it was");

        let refused = Change {
            widget_percentages: Some(super::WidgetPercentages {
                widget: "clock".into(),
                shown: false,
            }),
            ..Change::default()
        };
        assert!(bar.accept(refused, &[], &Catalogue::default()).is_err());
        assert!(settings::check_settings(&json!({"bar": {"showPercentages": "never"}})).is_err());
        assert!(
            settings::check_settings(&json!({"bar": {"widgetPercentages": {"cpu": "never"}}}))
                .is_err()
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
            (saved.theme.id, choice.position, choice.widgets.len())
        };
        assert_eq!(choice_at_launch(), (String::new(), None, 0));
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
                (theme.into(), Some(position.into()), 1),
                "{layout:?}"
            );
        }
        let current = std::fs::read_to_string(&path).unwrap();
        assert!(crate::test_build::bar_layout_settings(&current, id, "centre-wing").is_err());
    }
}
