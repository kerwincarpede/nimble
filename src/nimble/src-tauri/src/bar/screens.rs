//! Turns the displays a backend reports into the bars to show: each bar's
//! layout, frame, reserved space and widgets. The backend only measures its
//! displays; everything else here is shared and tested on every system.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use super::bar_presets::{self, Catalogue, Edge, Fallback, Length};
use super::geometry::{self, Side};
use super::layout::{self, Frame, Geometry, Layout, Reservation};
use super::preset::Preset;
use super::registry::{Desk, display_label_is_bar, has_workspace_tab, label_for};
use super::settings::{self, BarSettings, Resolved, Source};
use super::styles::{self, Renderer};
use super::window::{BarWindows, DisplayArea};
use super::{Display, WindowSides, Workspaces};
use crate::tiling::Rect;

/// One bar window to show, worked out from a display and the settings.
pub(super) struct Screen {
    pub display: Display,
    pub name: String,
    pub full: Frame,
    pub frame: Frame,
    pub visible: Frame,
    pub wing_limit: Option<Frame>,
    pub reservation: Reservation,
    pub full_screen: bool,
}

/// The bars for the displays `backend` reports. `sides` reports how far
/// tiled windows sit from a display's edges.
pub(super) fn bars<B: BarWindows>(
    backend: &mut B,
    saved: &BarSettings,
    ai_configured: bool,
    sides: impl Fn(&str, f64, f64) -> Option<WindowSides>,
) -> Vec<Screen> {
    let (areas, desktop_top) = backend.displays();
    plan(areas, desktop_top, saved, ai_configured, sides)
}

/// The bars for `areas`. `desktop_top` is the height of the primary display,
/// and `sides` reports how far tiled windows sit from a display's edges.
pub(super) fn plan(
    areas: Vec<DisplayArea>,
    desktop_top: f64,
    saved: &BarSettings,
    ai_configured: bool,
    sides: impl Fn(&str, f64, f64) -> Option<WindowSides>,
) -> Vec<Screen> {
    super::registry::keep_desk(Desk {
        areas: areas.clone(),
        desktop_top,
        top_only: saved.top_only,
    });
    plan_in(
        areas,
        desktop_top,
        saved,
        &bar_presets::current(),
        ai_configured,
        sides,
    )
}

pub(super) fn plan_in(
    areas: Vec<DisplayArea>,
    desktop_top: f64,
    saved: &BarSettings,
    catalogue: &Catalogue,
    ai_configured: bool,
    sides: impl Fn(&str, f64, f64) -> Option<WindowSides>,
) -> Vec<Screen> {
    let connected: Vec<_> = areas
        .iter()
        .map(|area| (area.id.clone(), area.name.clone(), false))
        .collect();
    let rects: Vec<(String, Rect)> = areas
        .iter()
        .map(|area| (area.id.clone(), rect(area.full)))
        .collect();
    let mut all: Vec<Screen> = areas
        .into_iter()
        .flat_map(|area| {
            let DisplayArea {
                id,
                name,
                full,
                visible,
                notch_height,
                notch_left,
                notch_right,
                primary,
                full_screen,
                built_in,
            } = area;
            let (notch_width, notch_offset) = if notch_height > 0.0 {
                (
                    (full.width - notch_left - notch_right).max(0.0),
                    (notch_left - notch_right) / 2.0,
                )
            } else {
                (0.0, 0.0)
            };
            let choice = saved.choice(&id, &connected);
            let others: Vec<Rect> = rects
                .iter()
                .filter(|(other, _)| other != &id)
                .map(|(_, r)| *r)
                .collect();
            let chosen = choose(
                saved,
                catalogue,
                &choice,
                (built_in, notch_height),
                rect(full),
                &others,
                ai_configured,
            );
            let chosen = if primary {
                chosen
            } else {
                chosen.away_from_main()
            };
            let capsule_row = chosen.look.capsule_row(notch_height > 0.0).ceil();
            let frame_for = |placed: Placed| {
                let geometry = layout::geometry_with_row(
                    placed.layout,
                    full,
                    visible,
                    notch_height,
                    desktop_top,
                    placed.capsule_row.unwrap_or(capsule_row),
                );
                let Geometry { frame, reservation } = match (placed.side_bar, placed.row) {
                    (Some(rail), _) => layout::fit_rail(geometry, placed.layout, visible, rail),
                    (None, Some(row)) => {
                        layout::fit_full(geometry, full, notch_height, desktop_top, row)
                    }
                    (None, None) => geometry,
                };
                let wing_limit = (placed.layout == Layout::CentreWing)
                    .then(|| layout::centre_wing_limit(frame, visible, notch_offset));
                (frame, reservation, wing_limit)
            };
            let layout = chosen.layout;
            let (frame, reservation, wing_limit) = frame_for(Placed {
                layout,
                side_bar: chosen.side_bar,
                row: chosen.row,
                capsule_row: chosen.capsule_row,
            });
            let window_sides = sides(&id, full.x, full.width);
            let display = Display {
                id,
                notch_width,
                notch_height,
                notch_offset,
                layout: layout.name(),
                wing_limit: wing_limit.map(|limit| limit.width),
                narrow: layout::is_narrow(full.width),
                widgets: chosen.widgets,
                preset: chosen.look,
                bar_preset: chosen.id,
                fallback: chosen.fallback,
                primary,
                window_sides,
                area: [full.x, full.y, full.width, full.height],
                frame: relative(frame, full),
                bar: 0,
                shape: chosen.shape,
                kind: chosen.kind,
            };
            let extras: Vec<Screen> = chosen
                .extras
                .into_iter()
                .map(|extra| {
                    let (frame, reservation, wing_limit) = frame_for(extra.placed);
                    Screen {
                        display: Display {
                            frame: relative(frame, full),
                            layout: extra.placed.layout.name(),
                            wing_limit: wing_limit.map(|limit| limit.width),
                            widgets: extra.capsules,
                            bar: extra.index,
                            shape: extra.shape,
                            ..display.clone()
                        },
                        name: name.clone(),
                        full,
                        frame,
                        visible,
                        wing_limit,
                        reservation,
                        full_screen,
                    }
                })
                .collect();
            std::iter::once(Screen {
                display,
                name,
                full,
                frame,
                visible,
                wing_limit,
                reservation,
                full_screen,
            })
            .chain(extras)
            .collect::<Vec<_>>()
        })
        .collect();
    let tabs: Vec<Screen> = all
        .iter()
        .filter(|screen| has_workspace_tab(&screen.display))
        .map(|screen| {
            let notch_height = screen.display.notch_height;
            let Geometry { frame, reservation } = layout::geometry_with_row(
                Layout::NotchTab,
                screen.full,
                screen.visible,
                notch_height,
                desktop_top,
                screen.display.preset.capsule_row(notch_height > 0.0).ceil(),
            );
            Screen {
                display: Display {
                    frame: relative(frame, screen.full),
                    layout: Layout::NotchTab.name(),
                    wing_limit: None,
                    // The tab is drawn as Nimble's, never as the shape of
                    // the bar it belongs to.
                    shape: None,
                    ..screen.display.clone()
                },
                name: screen.name.clone(),
                full: screen.full,
                frame,
                visible: screen.visible,
                wing_limit: None,
                reservation,
                full_screen: screen.full_screen,
            }
        })
        .collect();
    all.extend(tabs);
    all
}

/// A display's preset and the bar layout that shows it.
pub(super) struct Chosen {
    pub id: String,
    pub layout: Layout,
    pub look: Preset,
    pub fallback: Option<String>,
    /// A side bar's thickness, gap to windows and margin, from the preset.
    pub side_bar: Option<layout::Rail>,
    /// A full-length top bar's thickness from the preset, in points.
    pub row: Option<f64>,
    /// A floating, islands or fit bar's row: margin, thickness and gap.
    pub capsule_row: Option<f64>,
    /// How the bar window draws the first bar from the preset.
    pub shape: Option<Shape>,
    pub widgets: Vec<settings::WidgetSetting>,
    /// The preset's other bars this display shows.
    pub extras: Vec<Extra>,
    /// Readings show only on the main display.
    pub main_display_readings: bool,
    /// The display rule that applies here, as the page names it.
    pub kind: &'static str,
}

/// Capsules that show a reading, which "Readings on main display only"
/// leaves out of bars on other displays.
const READINGS: [&str; 7] = [
    "cpu", "memory", "battery", "volume", "network", "ai", "aiUsage",
];

impl Chosen {
    /// This choice on a display that is not the main one: a preset that keeps
    /// readings to the main display drops them from every bar here.
    pub fn away_from_main(self) -> Self {
        if !self.main_display_readings {
            return self;
        }
        self.without(|id| READINGS.contains(&id.as_str()))
    }

    fn without(mut self, reading: impl Fn(&String) -> bool + Copy) -> Self {
        let hide = |widgets: &mut Vec<settings::WidgetSetting>| {
            for widget in widgets.iter_mut().filter(|widget| reading(&widget.id)) {
                widget.enabled = false;
            }
        };
        hide(&mut self.widgets);
        if let Some(shape) = self.shape.as_mut() {
            shape.drop_readings(reading);
        }
        for extra in &mut self.extras {
            hide(&mut extra.capsules);
            if let Some(shape) = extra.shape.as_mut() {
                shape.drop_readings(reading);
            }
        }
        self
    }
}

/// How the bar window draws one bar of a preset: the edge it sits on, its
/// length mode, size and the capsules in each zone, in order.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Shape {
    pub side: &'static str,
    pub length: Length,
    pub thickness: u32,
    pub margin: u32,
    pub radius: u32,
    pub align: bar_presets::Align,
    pub finish: bar_presets::Finish,
    pub start: Vec<String>,
    pub centre: Vec<String>,
    pub end: Vec<String>,
}

impl Shape {
    /// The shape of `bar` on `side`. At the top of a display with a camera
    /// `notch_height` tall, nothing sits under the camera: the centre's
    /// capsules lead the end, and a full-length bar grows to the camera's
    /// height so the notch sits inside it.
    fn of(bar: &bar_presets::Bar, side: Side, notch_height: f64) -> Option<Self> {
        let ids = |zone: &[String]| -> Vec<String> {
            zone.iter().map(|id| window_id(id).to_owned()).collect()
        };
        let at_camera = notch_height > 0.0 && side == Side::Top;
        let (start, centre, end) = if at_camera && bar.length == Length::Fit {
            // A pill wraps the camera: its first half to the left, the rest to
            // the right.
            let centre = ids(&bar.centre);
            let left = (centre.len() / 2).max(1).min(centre.len());
            (
                ids(&bar.start)
                    .into_iter()
                    .chain(centre[..left].iter().cloned())
                    .collect(),
                Vec::new(),
                centre[left..]
                    .iter()
                    .cloned()
                    .chain(ids(&bar.end))
                    .collect(),
            )
        } else if at_camera {
            (
                ids(&bar.start),
                Vec::new(),
                ids(&bar.centre).into_iter().chain(ids(&bar.end)).collect(),
            )
        } else {
            (ids(&bar.start), ids(&bar.centre), ids(&bar.end))
        };
        // Whole points: a camera is never taller than a few dozen.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let camera = notch_height.ceil() as u32;
        Some(Self {
            side: match side {
                Side::Top => "top",
                Side::Bottom => "bottom",
                Side::Left => "left",
                Side::Right => "right",
            },
            length: bar.length,
            thickness: if at_camera && bar.length == Length::Full {
                bar.thickness.max(camera)
            } else {
                bar.thickness
            },
            margin: if bar.length == Length::Full {
                0
            } else {
                bar.margin
            },
            radius: if bar.length == Length::Full {
                0
            } else {
                bar.radius
            },
            align: bar.align,
            finish: if bar.length == Length::Full {
                bar.finish
            } else {
                bar_presets::Finish::Plain
            },
            start,
            centre,
            end,
        })
    }

    fn drop_readings(&mut self, reading: impl Fn(&String) -> bool) {
        for zone in [&mut self.start, &mut self.centre, &mut self.end] {
            zone.retain(|id| !reading(id));
        }
    }
}

/// A preset capsule's ID as the bar window knows it.
pub(super) fn window_id(id: &str) -> &str {
    match id {
        "aiUsage" => "ai",
        other => other,
    }
}

fn relative(frame: Frame, full: Frame) -> [f64; 4] {
    [
        frame.x - full.x,
        full.y + full.height - frame.y - frame.height,
        frame.width,
        frame.height,
    ]
}

pub(super) fn rect(frame: Frame) -> Rect {
    // Points to whole pixels; only used to compare display positions.
    #[allow(clippy::cast_possible_truncation)]
    let round = |value: f64| value.round() as i32;
    Rect {
        x: round(frame.x),
        y: round(frame.y),
        width: round(frame.width),
        height: round(frame.height),
    }
}

pub(super) fn choose(
    saved: &BarSettings,
    catalogue: &Catalogue,
    choice: &settings::DisplaySettings,
    (built_in, notch_height): (bool, f64),
    screen: Rect,
    others: &[Rect],
    ai_configured: bool,
) -> Chosen {
    let notched = notch_height > 0.0;
    let kind = settings::display_kind(built_in, notched);
    let size = (f64::from(screen.width), f64::from(screen.height));
    let rule_kind = settings::display_kind_name(kind, size);
    let resolved = settings::resolve_display(choice, kind, size, &saved.rules, catalogue);
    let (resolved, fallback) = if saved.top_only {
        at_the_top(resolved, screen, others)
    } else {
        (resolved, None)
    };
    let active = saved.active_preset();
    let display = Here {
        notch_height,
        screen,
        others,
        rule_kind,
        top_only: saved.top_only,
    };
    let mut chosen = match resolved.source {
        Source::Shipped(style) if style.renderer == Renderer::Nimble => Chosen {
            id: style.id.into(),
            layout: nimble_layout(&resolved, screen, others),
            look: style.look(&active),
            fallback: None,
            side_bar: None,
            row: None,
            capsule_row: None,
            shape: None,
            widgets: nimble_widgets(
                settings::with_ai_default(choice.widgets_for(style.id).to_vec(), ai_configured),
                style,
            ),
            extras: Vec::new(),
            main_display_readings: false,
            kind: rule_kind,
        },
        Source::Shipped(style) => {
            let template = style.bar(resolved.position, &[]);
            let at_camera =
                notched && side_of(template.edge, template.fallback, screen, others) == Side::Top;
            let shown: Vec<(String, styles::Zone)> =
                settings::what_shows(choice.widgets_for(style.id), style, ai_configured)
                    .into_iter()
                    .filter(|widget| widget.enabled)
                    .map(|widget| {
                        let zone = style.place(&widget.id, widget.zone, at_camera);
                        (widget.id, zone)
                    })
                    .collect();
            from_bars(
                style.id,
                &[style.bar_placed(resolved.position, &shown)],
                style.look(&active),
                &display,
            )
        }
        Source::File(entry) => {
            let at_camera = notched
                && entry.preset.bars.first().is_some_and(|bar| {
                    side_of(bar.edge, bar.fallback, screen, others) == Side::Top
                });
            from_bars(
                &entry.id,
                &file_bars(&entry.preset.bars, choice.widgets_for(&entry.id), at_camera),
                entry.preset.style.clone(),
                &display,
            )
        }
    };
    saved.theme.apply(&mut chosen.look);
    if fallback.is_some() {
        chosen.fallback = fallback;
    }
    chosen
}

struct Here<'a> {
    notch_height: f64,
    screen: Rect,
    others: &'a [Rect],
    rule_kind: &'static str,
    top_only: bool,
}

fn side_of(position: Edge, fallback: Fallback, screen: Rect, others: &[Rect]) -> Side {
    geometry::resolve_side(position, fallback, screen, others)
}

/// The display's capsules for Nimble's own bar: a zone Nimble cannot hold a
/// capsule in is dropped, so the bar keeps that capsule in its own place.
fn nimble_widgets(
    widgets: Vec<settings::WidgetSetting>,
    style: &styles::Style,
) -> Vec<settings::WidgetSetting> {
    widgets
        .into_iter()
        .map(|mut widget| {
            widget.zone = widget
                .zone
                .filter(|zone| style.zones_for(&widget.id, false).contains(zone));
            widget
        })
        .collect()
}

fn nimble_layout(resolved: &Resolved<'_>, screen: Rect, others: &[Rect]) -> Layout {
    resolved.arrangement.unwrap_or(
        match side_of(resolved.position, Fallback::Left, screen, others) {
            Side::Left => Layout::RailLeft,
            Side::Right => Layout::RailRight,
            Side::Top | Side::Bottom => Layout::Capsules,
        },
    )
}

fn at_the_top<'a>(
    resolved: Resolved<'a>,
    screen: Rect,
    others: &[Rect],
) -> (Resolved<'a>, Option<String>) {
    let (first, fallback) = match resolved.source {
        Source::Shipped(style) => (
            resolved.position,
            if style.renderer == Renderer::Nimble {
                Fallback::Left
            } else {
                style.bar(resolved.position, &[]).fallback
            },
        ),
        Source::File(entry) => entry
            .preset
            .bars
            .first()
            .map_or((Edge::Top, Fallback::Left), |bar| (bar.edge, bar.fallback)),
    };
    if side_of(first, fallback, screen, others) == Side::Top {
        return (resolved, None);
    }
    let style = match resolved.source {
        Source::Shipped(style) if style.offers(Edge::Top) => style,
        _ => styles::nimble(),
    };
    (
        Resolved {
            source: Source::Shipped(style),
            position: Edge::Top,
            arrangement: None,
            explicit: resolved.explicit,
        },
        Some(format!(
            "This desktop shows the Workspace bar only at the top, so this display uses {} at the top.",
            style.name
        )),
    )
}

/// A preset file's bars as a display shows them: without the capsules it
/// switched off, with any other capsule it switched on in the first bar, and
/// with each capsule it moved to a zone the first bar has in that zone.
pub(super) fn file_bars(
    bars: &[bar_presets::Bar],
    widgets: &[settings::WidgetSetting],
    at_camera: bool,
) -> Vec<bar_presets::Bar> {
    let moved: Vec<(String, styles::Zone)> = widgets
        .iter()
        .filter(|widget| widget.enabled && styles::CAPSULES.contains(&widget.id.as_str()))
        .filter_map(|widget| {
            widget
                .zone
                .filter(|zone| styles::surface_zones(at_camera).contains(zone))
                .map(|zone| (widget.id.clone(), zone))
        })
        .collect();
    let off = |id: &String| {
        let id = window_id(id);
        moved.iter().any(|(moved, _)| moved == id)
            || widgets
                .iter()
                .any(|widget| !widget.enabled && widget.id == id)
    };
    let mut bars: Vec<bar_presets::Bar> = bars
        .iter()
        .cloned()
        .map(|mut bar| {
            for zone in [&mut bar.start, &mut bar.centre, &mut bar.end] {
                zone.retain(|id| !off(id));
            }
            bar
        })
        .collect();
    let listed: Vec<String> = bars
        .iter()
        .flat_map(|bar| bar.start.iter().chain(&bar.centre).chain(&bar.end))
        .map(|id| window_id(id).to_owned())
        .collect();
    let added: Vec<String> = widgets
        .iter()
        .filter(|widget| widget.enabled && styles::CAPSULES.contains(&widget.id.as_str()))
        .filter(|widget| !listed.contains(&widget.id))
        .filter(|widget| !moved.iter().any(|(id, _)| id == &widget.id))
        .map(|widget| widget.id.clone())
        .collect();
    if let Some(first) = bars.first_mut() {
        for id in added {
            first.zone_mut(styles::nimble().zone(&id)).push(id);
        }
        for (id, zone) in moved {
            first.zone_mut(zone).push(id);
        }
    }
    bars
}

/// The capsules `bar` draws in each zone on `side`, after the camera of a
/// notched display moves them aside.
pub(super) fn drawn(bar: &bar_presets::Bar, side: Side, notched: bool) -> [Vec<String>; 3] {
    let camera = if notched { 1.0 } else { 0.0 };
    Shape::of(bar, side, camera).map_or_else(
        || [bar.start.clone(), bar.centre.clone(), bar.end.clone()],
        |shape| [shape.start, shape.centre, shape.end],
    )
}

fn from_bars(id: &str, bars: &[bar_presets::Bar], look: Preset, here: &Here<'_>) -> Chosen {
    let Here {
        notch_height,
        screen,
        others,
        rule_kind,
        top_only,
    } = *here;
    let sides: Vec<Side> = bars
        .iter()
        .map(|bar| geometry::resolve_side(bar.edge, bar.fallback, screen, others))
        .collect();
    let unplaced = geometry::unplaced_reason(bars, &sides);
    let beside = across(bars, &sides, screen);
    let first = bars.first().map_or(Placed::capsules(), |bar| {
        place_beside(bar, sides[0], beside)
    });
    let extras: Vec<Extra> = if top_only {
        Vec::new()
    } else {
        bars.iter()
            .zip(&sides)
            .enumerate()
            .skip(1)
            .filter(|(index, (_, side))| !sides[..*index].contains(side))
            .map(|(index, (bar, side))| Extra {
                index,
                placed: place_beside(bar, *side, beside),
                capsules: capsules(bar),
                shape: Shape::of(bar, *side, notch_height),
            })
            .collect()
    };
    let first_bar = bars.first();
    Chosen {
        id: id.into(),
        layout: first.layout,
        look,
        fallback: unplaced,
        side_bar: first.side_bar,
        row: first.row,
        capsule_row: first.capsule_row,
        shape: first_bar.and_then(|bar| Shape::of(bar, sides[0], notch_height)),
        widgets: first_bar.map(capsules).unwrap_or_default(),
        main_display_readings: first_bar.is_some_and(|bar| bar.main_display_readings),
        extras,
        kind: rule_kind,
    }
}

/// How one bar shows: its layout, and a side bar's or full-length bar's
/// size from the preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    pub layout: Layout,
    pub side_bar: Option<layout::Rail>,
    pub row: Option<f64>,
    /// A floating, islands or fit bar's row from the preset: its margin,
    /// thickness and gap to windows.
    pub capsule_row: Option<f64>,
}

impl Placed {
    fn capsules() -> Self {
        Self {
            layout: Layout::Capsules,
            side_bar: None,
            row: None,
            capsule_row: None,
        }
    }
}

/// A bar after a display's first, with its own window.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Extra {
    /// Its place in the preset's bars.
    pub index: usize,
    pub placed: Placed,
    pub capsules: Vec<settings::WidgetSetting>,
    pub shape: Option<Shape>,
}

/// A bar's capsules as the bar window reads them: its own in order, and
/// every other capsule listed as hidden so the window adds none by default.
fn capsules(bar: &bar_presets::Bar) -> Vec<settings::WidgetSetting> {
    let mut shown: Vec<settings::WidgetSetting> = Vec::new();
    for id in bar
        .start
        .iter()
        .chain(&bar.centre)
        .chain(&bar.end)
        .map(|id| window_id(id))
    {
        if !shown.iter().any(|widget| widget.id == id) {
            shown.push(settings::WidgetSetting {
                id: id.to_owned(),
                enabled: true,
                zone: None,
            });
        }
    }
    for id in styles::CAPSULES {
        if !shown.iter().any(|widget| widget.id == id) {
            shown.push(settings::WidgetSetting {
                id: id.into(),
                enabled: false,
                zone: None,
            });
        }
    }
    shown
}

/// The room a preset's top and bottom bars keep on a display, from where
/// `geometry::place` puts them, so its side bars stop short of them.
fn across(bars: &[bar_presets::Bar], sides: &[Side], screen: Rect) -> (f64, f64) {
    let room = |edge: Side| {
        bars.iter()
            .zip(sides)
            .find(|(_, side)| **side == edge)
            .map_or(0.0, |(bar, side)| {
                f64::from(geometry::place(bar, *side, screen, 0, 0).reserve)
            })
    };
    (room(Side::Top), room(Side::Bottom))
}

/// The layout that shows `bar` on `side`: a side bar is a rail on that side
/// that starts `above` points down and ends `below` points up when the preset
/// also has a top or bottom bar, a full-length top bar is the full bar, and
/// the rest draw their own surfaces in a capsule row.
fn place_beside(bar: &bar_presets::Bar, side: Side, (above, below): (f64, f64)) -> Placed {
    let layout = match side {
        Side::Left => Layout::RailLeft,
        Side::Right => Layout::RailRight,
        Side::Bottom => Layout::Bottom,
        Side::Top if bar.length == Length::Full => Layout::Full,
        // Floating, Islands and Fit draw their own surfaces in a row as wide
        // as the display, round the camera on a notched one.
        Side::Top => Layout::Capsules,
    };
    let side_bar = layout.is_rail().then(|| layout::Rail {
        thickness: f64::from(bar.thickness),
        gap: f64::from(bar.gap),
        margin: if bar.length == Length::Full {
            0.0
        } else {
            f64::from(bar.margin)
        },
        above,
        below,
    });
    let row = (layout == Layout::Full || (layout == Layout::Bottom && bar.length == Length::Full))
        .then(|| f64::from(bar.thickness));
    let own_row = matches!(layout, Layout::Bottom | Layout::Capsules) && row.is_none();
    let capsule_row = own_row.then(|| f64::from(bar.margin + bar.thickness + bar.gap));
    Placed {
        layout,
        side_bar,
        row,
        capsule_row,
    }
}

pub(super) fn top_only(saved: &BarSettings) -> BarSettings {
    let mut saved = saved.clone();
    saved.top_only = true;
    for display in saved.displays.values_mut() {
        if Layout::parse(&display.layout).is_some_and(Layout::is_rail) {
            display.layout = Layout::Capsules.name().into();
        }
    }
    saved
}

pub(super) fn as_shown(
    desk: &Desk,
    saved: &BarSettings,
    catalogue: &Catalogue,
    ai_configured: bool,
    workspaces: &Workspaces,
) -> Vec<Screen> {
    let saved = if desk.top_only {
        top_only(saved)
    } else {
        saved.clone()
    };
    let planned = plan_in(
        desk.areas.clone(),
        desk.desktop_top,
        &saved,
        catalogue,
        ai_configured,
        |_, _, _| None,
    );
    if desk.top_only {
        planned
            .into_iter()
            .filter(|screen| display_label_is_bar(&label_for(&screen.display)))
            .collect()
    } else {
        without_empty_tabs(planned, workspaces)
    }
}

pub(super) fn what_if(
    desk: &Desk,
    saved: &BarSettings,
    catalogue: &Catalogue,
    id: &str,
    preset: &str,
) -> BarSettings {
    let connected = connected(desk);
    let mut changed = saved.clone();
    let key = saved
        .saved_key(id, &connected)
        .map_or_else(|| id.to_owned(), str::to_owned);
    let mut choice = saved.choice(id, &connected);
    let position = desk.areas.iter().find(|area| area.id == id).map(|area| {
        let kind = settings::display_kind(area.built_in, area.notch_height > 0.0);
        let size = (area.full.width, area.full.height);
        settings::resolve_display(&choice, kind, size, &saved.rules, catalogue).position
    });
    let offered = styles::get(preset)
        .zip(position)
        .filter(|(style, position)| style.offers(*position))
        .map(|(_, position)| styles::position_name(position).to_owned());
    choice.preset = Some(preset.to_owned());
    choice.position = offered;
    choice.layout.clear();
    changed.displays.insert(key, choice);
    changed
}

pub(super) fn preview(
    desk: &Desk,
    saved: &BarSettings,
    catalogue: &Catalogue,
    ai_configured: bool,
    workspaces: &Workspaces,
    id: &str,
    preset: &str,
) -> Vec<Screen> {
    let changed = what_if(desk, saved, catalogue, id, preset);
    as_shown(desk, &changed, catalogue, ai_configured, workspaces)
        .into_iter()
        .filter(|screen| screen.display.id == id)
        .collect()
}

fn connected(desk: &Desk) -> Vec<(String, String, bool)> {
    desk.areas
        .iter()
        .map(|area| (area.id.clone(), area.name.clone(), false))
        .collect()
}

/// `screens` without a rail's Workspace tab that would show no Workspaces,
/// so its empty strip reserves no space. macOS leaves the tab out itself.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn without_empty_tabs(screens: Vec<Screen>, workspaces: &Workspaces) -> Vec<Screen> {
    screens
        .into_iter()
        .filter(|screen| {
            screen.display.layout != Layout::NotchTab.name()
                || workspaces.has_content(&screen.display)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::window::fake::FakeWindows;

    fn area(id: &str, notch: bool, primary: bool) -> DisplayArea {
        DisplayArea {
            id: id.into(),
            name: format!("Display {id}"),
            full: Frame {
                x: 0.0,
                y: 0.0,
                width: 1512.0,
                height: 982.0,
            },
            visible: Frame {
                x: 0.0,
                y: 0.0,
                width: 1512.0,
                height: 950.0,
            },
            notch_height: if notch { 32.0 } else { 0.0 },
            notch_left: if notch { 650.0 } else { 0.0 },
            notch_right: if notch { 670.0 } else { 0.0 },
            primary,
            full_screen: false,
            built_in: false,
        }
    }

    fn top_bars() -> BarSettings {
        BarSettings::default()
    }

    fn outer_rails() -> BarSettings {
        let mut saved = BarSettings::default();
        saved.rules.external = "outer-rail".into();
        saved
    }

    fn placed(id: &str, name: &str, x: f64, width: f64) -> DisplayArea {
        let frame = Frame {
            x,
            y: 0.0,
            width,
            height: 1440.0,
        };
        DisplayArea {
            id: id.into(),
            name: name.into(),
            full: frame,
            visible: frame,
            notch_height: 0.0,
            notch_left: 0.0,
            notch_right: 0.0,
            primary: id == "left",
            full_screen: false,
            built_in: false,
        }
    }

    fn office() -> Vec<DisplayArea> {
        vec![
            placed("left", "DELL U2723QE", 0.0, 2560.0),
            placed("right", "DELL U2723QE", 2560.0, 2560.0),
            DisplayArea {
                full: Frame {
                    x: 840.0,
                    y: -1440.0,
                    width: 3440.0,
                    height: 1440.0,
                },
                ..placed("wide", "LG 34WN80C", 0.0, 3440.0)
            },
        ]
    }

    fn file(id: &str, bars: Vec<bar_presets::Bar>) -> Catalogue {
        Catalogue {
            presets: vec![bar_presets::Entry {
                id: id.into(),
                preset: bar_presets::BarPreset {
                    name: id.into(),
                    bars,
                    ..bar_presets::BarPreset::default()
                },
            }],
            problems: Vec::new(),
        }
    }

    fn screen_of<'a>(screens: &'a [Screen], id: &str) -> &'a Screen {
        screens
            .iter()
            .find(|screen| {
                screen.display.id == id && screen.display.layout != Layout::NotchTab.name()
            })
            .unwrap()
    }

    fn shown(screen: &Screen) -> Vec<String> {
        screen
            .display
            .widgets
            .iter()
            .filter(|widget| widget.enabled)
            .map(|widget| widget.id.clone())
            .collect()
    }

    #[test]
    fn with_no_setup_every_display_draws_nimble_and_an_outer_rail_rule_draws_rail() {
        let screens = plan_for(office(), &BarSettings::default());
        let bars: Vec<_> = screens
            .iter()
            .map(|screen| {
                (
                    screen.display.id.as_str(),
                    screen.display.bar_preset.as_str(),
                    screen.display.layout,
                    screen.display.shape.is_none(),
                )
            })
            .collect();
        assert_eq!(
            bars,
            [
                ("left", "nimble", Layout::Capsules.name(), true),
                ("right", "nimble", Layout::Capsules.name(), true),
                ("wide", "nimble", Layout::Capsules.name(), true),
            ]
        );
        let screens = plan_for(office(), &outer_rails());
        assert!(
            screens
                .iter()
                .all(|screen| screen.display.layout != Layout::NotchTab.name()),
            "a Rail holds its own Workspace column, so no tab shows"
        );
        let shape = |id: &str| screen_of(&screens, id).display.shape.clone().unwrap();
        let right = shape("right");
        assert_eq!(right.side, "right");
        assert_eq!(right.start, ["workspaces"]);
        assert_eq!(right.centre, ["frontApp"]);
        assert_eq!(
            right.end,
            ["cpu", "memory", "volume", "clock"],
            "Rail's own capsules show on every display"
        );
        assert_eq!(shape("left").side, "left");
        assert_eq!(screens[0].display.preset.tint, 96, "Rail is near-opaque");
        let left = screen_of(&screens, "left");
        assert_eq!(left.frame.width, 44.0, "Rail is 44 px");
        assert_eq!(
            left.reservation.left,
            Some(52),
            "and keeps windows 8 px away"
        );
    }

    #[test]
    fn side_by_side_displays_on_outer_rail_reserve_their_outer_edges() {
        let areas = vec![
            DisplayArea {
                primary: false,
                ..placed("left", "WEST", 0.0, 1280.0)
            },
            placed("right", "EAST", 1280.0, 1280.0),
        ];
        let screens = plan_for(areas, &outer_rails());
        let (west, east) = (screen_of(&screens, "left"), screen_of(&screens, "right"));
        assert_eq!(
            (west.display.layout, east.display.layout),
            (Layout::RailLeft.name(), Layout::RailRight.name())
        );
        assert_eq!(west.reservation.left, Some(52), "the west rail's room");
        assert_eq!(east.frame.x + east.frame.width, 2560.0, "on the east edge");
        assert_eq!(east.reservation.right, Some(2508));
        assert_eq!(east.reservation.left, None, "and only its outer side");
    }

    #[test]
    fn an_east_rail_off_the_main_display_reserves_its_outer_edge() {
        let areas = vec![
            placed("WEST", "WEST", 0.0, 1280.0),
            DisplayArea {
                primary: false,
                ..placed("EAST", "EAST", 1280.0, 1280.0)
            },
        ];
        let screens = plan_for(areas, &outer_rails());
        let east: Vec<_> = screens.iter().filter(|s| s.display.id == "EAST").collect();
        let rail = east
            .iter()
            .find(|s| s.display.layout == Layout::RailRight.name())
            .expect("a right rail");
        assert_eq!(rail.reservation.right, Some(2508));
    }

    #[test]
    fn a_full_length_top_bar_is_as_thick_as_its_preset_says() {
        let saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": { "left": { "preset": "strip" }, "right": { "preset": "frame" } }
        }))
        .unwrap();
        let screens = plan_for(office(), &saved);
        let height = |id: &str| {
            let screen = screen_of(&screens, id);
            assert_eq!(screen.display.layout, Layout::Full.name());
            (screen.frame.height, screen.reservation.top)
        };
        // The test desktop is 982 points tall and these displays 1440, so
        // the reservation is in that flipped space.
        assert_eq!(
            height("left"),
            (28.0, Some(982 - 1440 + 28)),
            "Strip is 28 px"
        );
        assert_eq!(
            height("right"),
            (28.0, Some(982 - 1440 + 28)),
            "Frame is read as Strip"
        );
    }

    #[test]
    fn a_display_preset_and_a_saved_layout_win_over_the_rules() {
        let mut saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": {
                "left": { "preset": "strip" },
                "right": { "layout": "rail-right" }
            }
        }))
        .unwrap();
        saved.rules.external = "outer-rail".into();
        let screens = plan_for(office(), &saved);
        let layouts: Vec<_> = ["left", "right", "wide"]
            .iter()
            .map(|id| screen_of(&screens, id).display.layout)
            .collect();
        assert_eq!(
            layouts,
            [
                Layout::Full.name(),
                Layout::RailRight.name(),
                Layout::Capsules.name()
            ]
        );
        assert_eq!(screen_of(&screens, "right").display.bar_preset, "nimble");
        assert_eq!(
            screen_of(&screens, "wide").display.bar_preset,
            "nimble",
            "the ultrawide rule comes first"
        );
    }

    #[test]
    fn a_desktop_that_places_bars_only_at_the_top_moves_a_side_or_bottom_choice_there() {
        let mut saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": {
                "left": { "preset": "strip", "position": "bottom" },
                "right": { "preset": "rail" },
                "wide": { "preset": "strip" }
            }
        }))
        .unwrap();
        saved.top_only = true;
        let screens = plan_for(office(), &saved);
        let left = screen_of(&screens, "left");
        assert_eq!(left.display.bar_preset, "strip");
        assert_eq!(left.display.layout, Layout::Full.name());
        assert!(
            left.display
                .fallback
                .as_deref()
                .unwrap()
                .contains("Strip at the top")
        );
        let right = screen_of(&screens, "right");
        assert_eq!(right.display.bar_preset, "nimble");
        assert_eq!(right.display.layout, Layout::Capsules.name());
        assert!(
            right
                .display
                .fallback
                .as_deref()
                .unwrap()
                .contains("Nimble")
        );
        assert_eq!(screen_of(&screens, "wide").display.fallback, None);
    }

    #[test]
    fn a_display_on_strip_draws_its_own_capsules_in_strip_s_zones() {
        let mut saved = owner_settings();
        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("strip".into());
        hisense.layout.clear();
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let screen = screen_of(&screens, HISENSE);
        let shape = screen.display.shape.clone().unwrap();
        assert_eq!(shape.length, Length::Full);
        assert_eq!(shape.side, "top");
        assert_eq!(shape.start, ["workspaces", "frontApp"]);
        assert_eq!(
            shape.end,
            styles::drawn(&["cpu", "memory", "volume", "clock", "ai"]),
            "Strip's capsules, and AI usage once providers are added"
        );
        assert_eq!(screen.display.preset.tint, 100, "Strip is solid");
        assert_eq!(screen.frame.height, 28.0);
        assert_eq!(
            shown(screen),
            styles::drawn(&[
                "workspaces",
                "frontApp",
                "cpu",
                "memory",
                "volume",
                "clock",
                "ai"
            ])
        );

        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.shows.insert(
            "strip".into(),
            vec![
                settings::WidgetSetting {
                    id: "clock".into(),
                    enabled: true,
                    zone: None,
                },
                settings::WidgetSetting {
                    id: "cpu".into(),
                    enabled: false,
                    zone: None,
                },
                settings::WidgetSetting {
                    id: "battery".into(),
                    enabled: true,
                    zone: None,
                },
            ],
        );
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let shape = screen_of(&screens, HISENSE).display.shape.clone().unwrap();
        assert_eq!(
            shape.end,
            ["clock", "battery", "memory", "volume"],
            "a capsule switched off leaves the bar, and the display's order stays"
        );
    }

    #[test]
    fn rail_on_the_outer_side_points_away_from_the_other_display() {
        let mut saved = owner_settings();
        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("rail".into());
        let areas: Vec<_> = owner_desk().into_iter().take(2).collect();
        let screens = plan(areas.clone(), 982.0, &saved, false, |_, _, _| None);
        let screen = screen_of(&screens, HISENSE);
        assert_eq!(screen.display.layout, Layout::RailRight.name());
        assert_eq!(screen.display.shape.as_ref().unwrap().side, "right");
        saved.displays.get_mut(HISENSE).unwrap().position = Some("left".into());
        let screens = plan(areas, 982.0, &saved, false, |_, _, _| None);
        assert_eq!(
            screen_of(&screens, HISENSE)
                .display
                .shape
                .as_ref()
                .unwrap()
                .side,
            "left"
        );
    }

    #[test]
    fn a_notched_display_on_strip_draws_strip_s_panel_round_the_camera() {
        let mut saved = owner_settings();
        let macbook = saved.displays.get_mut(MACBOOK).unwrap();
        macbook.preset = Some("strip".into());
        macbook.layout.clear();
        macbook
            .shows
            .insert("strip".into(), macbook.widgets.clone());
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let screen = screen_of(&screens, MACBOOK);
        assert_eq!(screen.display.layout, Layout::Full.name());
        let shape = screen
            .display
            .shape
            .as_ref()
            .expect("Strip draws its own panel, not Nimble's black bar");
        assert_eq!((shape.side, shape.length), ("top", Length::Full));
        assert_eq!(
            shape.thickness, 32,
            "the panel is as tall as the camera, so the notch sits inside it"
        );
        assert_eq!(screen.frame.height, 32.0);
        assert!(shape.centre.is_empty(), "nothing under the camera");
        assert_eq!(shape.start, ["workspaces", "frontApp"]);
        assert_eq!(screen.display.notch_width, 192.0);
        assert_eq!(screen.display.preset.tint, 100);
        let mut own = shown(screen);
        own.sort();
        let mut owner = styles::drawn(&[
            "ai",
            "battery",
            "clock",
            "cpu",
            "frontApp",
            "memory",
            "volume",
            "workspaces",
        ]);
        owner.sort_unstable();
        assert_eq!(own, owner, "every capsule the display chose");
        assert!(
            screen.display.widgets.len() >= styles::CAPSULES.len() - 1,
            "the rest are listed as hidden"
        );
    }

    #[test]
    fn card_and_islands_at_the_top_of_a_notched_display_keep_their_shape_and_the_camera_clear() {
        for id in ["card", "islands"] {
            let mut saved = owner_settings();
            let macbook = saved.displays.get_mut(MACBOOK).unwrap();
            macbook.preset = Some(id.into());
            macbook.layout.clear();
            macbook.shows.insert(id.into(), macbook.widgets.clone());
            let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
            let screen = screen_of(&screens, MACBOOK);
            assert_eq!(screen.display.bar_preset, id);
            assert_eq!(screen.display.layout, Layout::Capsules.name(), "{id}");
            let shape = screen
                .display
                .shape
                .as_ref()
                .unwrap_or_else(|| panic!("{id}: draws its own shape, not Nimble's capsules"));
            let template = styles::get(id).unwrap().bar(Edge::Top, &[]);
            assert_eq!(shape.side, "top", "{id}");
            assert_eq!(shape.length, template.length, "{id}");
            assert_eq!(shape.thickness, template.thickness, "{id}");
            assert_eq!(shape.margin, template.margin, "{id}");
            assert!(shape.centre.is_empty(), "{id}: nothing under the camera");
            assert_eq!(shape.start, ["workspaces", "frontApp"], "{id}");
            assert!(screen.display.notch_width > 0.0);
            assert_eq!(
                screen.display.preset,
                styles::get(id).unwrap().look(&Preset::default())
            );
            let mut own = shown(screen);
            own.sort_unstable();
            assert_eq!(
                own,
                styles::drawn(&[
                    "ai",
                    "battery",
                    "clock",
                    "cpu",
                    "frontApp",
                    "memory",
                    "volume",
                    "workspaces"
                ]),
                "{id}: the display's own capsules"
            );
            assert_eq!(
                screen.frame.height,
                f64::from(template.margin + template.thickness + template.gap)
                    + layout::SHADOW_BELOW,
                "{id}: the preset's own row, as on a display without a notch"
            );

            saved.displays.get_mut(MACBOOK).unwrap().position = Some("bottom".into());
            let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
            let bottom = screen_of(&screens, MACBOOK);
            let shape = bottom
                .display
                .shape
                .as_ref()
                .expect("a bottom bar draws its shape");
            assert_eq!(shape.side, "bottom", "{id}");
            assert_eq!(bottom.display.layout, Layout::Bottom.name());
        }
    }

    #[test]
    fn pill_on_a_notched_display_wraps_the_camera_with_its_capsules_either_side() {
        let mut saved = owner_settings();
        let macbook = saved.displays.get_mut(MACBOOK).unwrap();
        macbook.preset = Some("pill".into());
        macbook.layout.clear();
        macbook.widgets.clear();
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let screen = screen_of(&screens, MACBOOK);
        let shape = screen.display.shape.clone().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Fit));
        assert!(shape.centre.is_empty(), "nothing under the camera");
        assert_eq!(shape.start, ["workspaces"], "Workspaces left of the camera");
        assert_eq!(
            shape.end,
            styles::drawn(&["clock", "ai"]),
            "the rest to its right"
        );
        assert_eq!(screen.display.layout, Layout::Capsules.name());

        saved.displays.get_mut(MACBOOK).unwrap().position = Some("bottom".into());
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let bottom = screen_of(&screens, MACBOOK).display.shape.clone().unwrap();
        assert_eq!(bottom.side, "bottom");
        assert_eq!(
            bottom.centre,
            styles::drawn(&["workspaces", "clock", "ai"]),
            "one pill at the bottom, away from the camera"
        );
        assert!(bottom.start.is_empty() && bottom.end.is_empty());
    }

    #[test]
    fn islands_on_a_notched_display_moves_its_centre_island_beside_the_camera() {
        let mut saved = owner_settings();
        let macbook = saved.displays.get_mut(MACBOOK).unwrap();
        macbook.preset = Some("islands".into());
        macbook.layout.clear();
        macbook.widgets.clear();
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let shape = screen_of(&screens, MACBOOK).display.shape.clone().unwrap();
        assert_eq!(shape.start, ["workspaces", "frontApp"]);
        assert!(shape.centre.is_empty());
        assert_eq!(
            shape.end,
            ["clock", "cpu", "memory", "volume"],
            "the clock leads the right-hand island"
        );
        let wide = screen_of(&screens, HISENSE);
        assert!(wide.display.shape.is_none(), "HISENSE keeps Nimble");
    }

    #[test]
    fn a_shape_on_a_notched_top_clears_the_camera_and_elsewhere_is_unchanged() {
        let bar = bar_presets::Bar {
            edge: Edge::Top,
            length: Length::Full,
            thickness: 28,
            start: vec!["workspaces".into()],
            centre: vec!["clock".into()],
            end: vec!["cpu".into()],
            ..bar_presets::Bar::default()
        };
        let plain = Shape::of(&bar, Side::Top, 0.0).unwrap();
        assert_eq!(plain.thickness, 28);
        assert_eq!(plain.centre, ["clock"]);
        let notched = Shape::of(&bar, Side::Top, 32.0).unwrap();
        assert_eq!(notched.thickness, 32);
        assert!(notched.centre.is_empty());
        assert_eq!(notched.end, ["clock", "cpu"]);
        let bottom = Shape::of(&bar, Side::Bottom, 32.0).unwrap();
        assert_eq!(bottom, Shape::of(&bar, Side::Bottom, 0.0).unwrap());
        let floating = bar_presets::Bar {
            length: Length::Floating,
            thickness: 36,
            margin: 8,
            ..bar.clone()
        };
        let card = Shape::of(&floating, Side::Top, 32.0).unwrap();
        assert_eq!(
            (card.thickness, card.margin),
            (36, 8),
            "a floating bar keeps its size"
        );
        assert_eq!(card.end, ["clock", "cpu"]);
    }

    #[test]
    fn card_and_islands_draw_their_shape_at_the_top_of_a_display_without_a_notch() {
        let mut saved = owner_settings();
        saved.displays.get_mut(HISENSE).unwrap().preset = Some("card".into());
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let card = screen_of(&screens, HISENSE);
        let shape = card.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Floating));
        assert_eq!((shape.thickness, shape.margin, shape.radius), (36, 8, 12));
        assert_eq!(shape.start, ["workspaces", "frontApp"]);
        assert!(shape.centre.is_empty());
        assert_eq!(card.display.preset.cur, "ring");
        assert!(
            card.frame.height >= 8.0 + 36.0 + 8.0,
            "margin, thickness and gap"
        );
        saved.displays.get_mut(HISENSE).unwrap().preset = Some("islands".into());
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let islands = screen_of(&screens, HISENSE).display.shape.clone().unwrap();
        assert_eq!((islands.length, islands.radius), (Length::Islands, 17));
        assert_eq!(islands.centre, ["clock"]);
    }

    #[test]
    fn monolith_away_from_the_top_of_a_notched_display_keeps_a_workspace_tab_round_the_camera() {
        let areas: Vec<_> = owner_desk().into_iter().take(2).collect();
        for (preset, position, display, tab) in [
            ("monolith", "left", MACBOOK, true),
            ("monolith", "right", MACBOOK, true),
            ("monolith", "bottom", MACBOOK, true),
            ("monolith", "top", MACBOOK, false),
            ("monolith", "left", HISENSE, false),
            ("ember", "left", MACBOOK, false),
            ("ember", "bottom", MACBOOK, false),
        ] {
            let mut saved = owner_settings();
            let chosen = saved.displays.get_mut(display).unwrap();
            chosen.preset = Some(preset.into());
            chosen.position = Some(position.into());
            let screens = plan(areas.clone(), 982.0, &saved, false, |_, _, _| None);
            let tabs: Vec<_> = screens
                .iter()
                .filter(|screen| {
                    screen.display.id == display && screen.display.layout == Layout::NotchTab.name()
                })
                .collect();
            assert_eq!(
                tabs.len(),
                usize::from(tab),
                "{preset} {position} on {display}"
            );
            for tab in tabs {
                assert_eq!(tab.display.shape, None, "the tab is drawn as Nimble's");
                assert_eq!(tab.display.preset.skin, "monolith");
            }
        }
    }

    #[test]
    fn nimble_on_a_side_draws_main_s_rail_and_its_workspace_tab() {
        let mut saved = owner_settings();
        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("nimble".into());
        hisense.position = Some("left".into());
        let areas: Vec<_> = owner_desk().into_iter().take(2).collect();
        let screens = plan(areas.clone(), 982.0, &saved, false, |_, _, _| None);
        let mine: Vec<_> = screens
            .iter()
            .filter(|screen| screen.display.id == HISENSE)
            .map(|screen| screen.display.layout)
            .collect();
        assert_eq!(mine, [Layout::RailLeft.name(), Layout::NotchTab.name()]);
        let rail = screen_of(&screens, HISENSE);
        assert_eq!(rail.display.shape, None);
        assert_eq!(rail.display.preset, Preset::default());
        assert_eq!(rail.frame.width, layout::RAIL_WIDTH, "main's rail width");
        saved.displays.get_mut(HISENSE).unwrap().position = Some("outer".into());
        let screens = plan(areas, 982.0, &saved, false, |_, _, _| None);
        assert_eq!(
            screen_of(&screens, HISENSE).display.layout,
            Layout::RailRight.name()
        );
    }

    /// Moves capsules in the list of the preset the display chose.
    fn move_capsules(saved: &mut BarSettings, id: &str, moves: &[(&str, styles::Zone)]) {
        let display = saved.displays.entry(id.into()).or_default();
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
                list.push(settings::WidgetSetting {
                    id: (*capsule).into(),
                    enabled: true,
                    zone: Some(*zone),
                });
            }
        }
    }

    fn zone_in(screen: &Screen, id: &str) -> Option<styles::Zone> {
        screen
            .display
            .widgets
            .iter()
            .find(|widget| widget.id == id)
            .and_then(|widget| widget.zone)
    }

    #[test]
    fn nimble_tells_its_bar_where_a_moved_capsule_sits_and_drops_a_zone_it_cannot_hold() {
        use styles::Zone::{Centre, End, Start};
        let mut saved = owner_settings();
        move_capsules(
            &mut saved,
            MACBOOK,
            &[
                ("clock", Start),
                ("frontApp", End),
                ("cpu", Centre),
                ("workspaces", End),
            ],
        );
        let screens = plan_for(owner_desk(), &saved);
        let macbook = screen_of(&screens, MACBOOK);
        assert_eq!(macbook.display.layout, Layout::Capsules.name());
        assert_eq!(zone_in(macbook, "clock"), Some(Start));
        assert_eq!(zone_in(macbook, "frontApp"), Some(End));
        assert_eq!(zone_in(macbook, "workspaces"), Some(End));
        assert_eq!(
            zone_in(macbook, "cpu"),
            None,
            "only the Workspaces sit at the notch; CPU keeps Nimble's place"
        );
        let untouched = plan_for(owner_desk(), &owner_settings());
        assert!(
            screen_of(&untouched, MACBOOK)
                .display
                .widgets
                .iter()
                .all(|widget| widget.zone.is_none()),
            "a display that moved nothing tells its bar nothing new"
        );
    }

    #[test]
    fn nimble_s_rail_draws_moved_workspaces_itself_and_drops_its_tab() {
        let mut saved = owner_settings();
        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("nimble".into());
        hisense.position = Some("left".into());
        move_capsules(&mut saved, HISENSE, &[("workspaces", styles::Zone::End)]);
        let areas: Vec<_> = owner_desk().into_iter().take(2).collect();
        let screens = plan_for(areas.clone(), &saved);
        let mine: Vec<_> = screens
            .iter()
            .filter(|screen| screen.display.id == HISENSE)
            .map(|screen| screen.display.layout)
            .collect();
        assert_eq!(
            mine,
            [Layout::RailLeft.name()],
            "no Workspace tab beside it"
        );
        let rail = &screen_of(&screens, HISENSE).display;
        assert!(crate::bar::registry::shows_workspaces_panel(rail));
        move_capsules(&mut saved, HISENSE, &[("workspaces", styles::Zone::Centre)]);
        let screens = plan_for(areas, &saved);
        assert_eq!(
            screens
                .iter()
                .filter(|screen| screen.display.id == HISENSE)
                .count(),
            2,
            "at the middle, the Workspaces keep their tab"
        );
    }

    #[test]
    fn a_moved_capsule_lands_in_its_new_zone_in_every_preset_that_draws_its_own_shape() {
        use styles::Zone::{Centre, End, Start};
        for (preset, position) in [
            ("strip", "top"),
            ("strip", "bottom"),
            ("card", "top"),
            ("islands", "top"),
            ("pill", "bottom"),
            ("rail", "left"),
            ("rail", "right"),
        ] {
            let mut saved = owner_settings();
            let hisense = saved.displays.get_mut(HISENSE).unwrap();
            hisense.preset = Some(preset.into());
            hisense.position = Some(position.into());
            hisense.widgets.clear();
            move_capsules(
                &mut saved,
                HISENSE,
                &[("clock", Start), ("workspaces", End), ("frontApp", Centre)],
            );
            let screens = plan_for(owner_desk(), &saved);
            let display = &screen_of(&screens, HISENSE).display;
            assert!(
                crate::bar::registry::shows_workspaces_panel(display),
                "{preset} at {position} draws the Workspaces itself, so it gets them"
            );
            let shape = display.shape.clone().unwrap();
            assert_eq!(
                shape.start.first().map(String::as_str),
                Some("clock"),
                "{preset}"
            );
            assert!(shape.end.contains(&"workspaces".into()), "{preset}");
            assert!(!shape.start.contains(&"workspaces".into()), "{preset}");
            assert_eq!(
                shape.centre.first().map(String::as_str),
                Some("frontApp"),
                "{preset} at {position}"
            );
            if preset != "pill" {
                assert_eq!(shape.centre, ["frontApp"], "{preset} at {position}");
            }
        }
    }

    #[test]
    fn a_zone_a_preset_cannot_hold_on_a_display_leaves_the_capsule_in_its_own_place() {
        use styles::Zone::{Centre, Start};
        let mut saved = owner_settings();
        let macbook = saved.displays.get_mut(MACBOOK).unwrap();
        macbook.preset = Some("strip".into());
        macbook.layout.clear();
        move_capsules(&mut saved, MACBOOK, &[("cpu", Centre), ("clock", Start)]);
        let screens = plan_for(owner_desk(), &saved);
        let shape = screen_of(&screens, MACBOOK).display.shape.clone().unwrap();
        assert!(shape.centre.is_empty(), "nothing sits under the camera");
        assert!(shape.end.contains(&"cpu".into()), "CPU keeps Strip's place");
        assert!(shape.start.contains(&"clock".into()));
    }

    #[test]
    fn a_preset_file_puts_a_moved_capsule_in_its_first_bar_s_zone() {
        let catalogue = file(
            "mine",
            vec![bar_presets::Bar {
                start: vec!["workspaces".into()],
                end: vec!["clock".into(), "cpu".into()],
                ..bar_presets::Bar::default()
            }],
        );
        let mut saved = BarSettings::default();
        saved.displays.insert(
            "d".into(),
            settings::DisplaySettings {
                preset: Some("mine".into()),
                shows: [(
                    "mine".to_owned(),
                    vec![settings::WidgetSetting {
                        id: "clock".into(),
                        enabled: true,
                        zone: Some(styles::Zone::Start),
                    }],
                )]
                .into(),
                ..settings::DisplaySettings::default()
            },
        );
        let screens = plan_in(
            vec![area("d", false, true)],
            982.0,
            &saved,
            &catalogue,
            false,
            |_, _, _| None,
        );
        let shape = screen_of(&screens, "d").display.shape.clone().unwrap();
        assert_eq!(shape.start, ["workspaces", "clock"]);
        assert_eq!(shape.end, ["cpu"]);
    }

    #[test]
    fn the_owner_s_nimble_list_stays_nimble_s_and_pill_previews_its_own_capsules() {
        let desk = owner_desk_record(false);
        let saved = owner_settings();
        let catalogue = Catalogue::default();
        let workspaces = Workspaces::default();
        let screens = plan_for(owner_desk(), &saved);
        assert_eq!(
            shown(screen_of(&screens, MACBOOK)),
            [
                "cpu",
                "workspaces",
                "frontApp",
                "memory",
                "ai",
                "battery",
                "volume",
                "clock"
            ],
            "Nimble keeps the eight capsules the owner arranged"
        );
        let pill = preview(
            &desk,
            &saved,
            &catalogue,
            true,
            &workspaces,
            MACBOOK,
            "pill",
        );
        let shape = pill[0].display.shape.clone().unwrap();
        let mut ids: Vec<_> = shape
            .start
            .iter()
            .chain(&shape.centre)
            .chain(&shape.end)
            .map(String::as_str)
            .collect();
        ids.sort_unstable();
        let mut wanted = styles::drawn(&["workspaces", "clock", "ai"]);
        wanted.sort_unstable();
        assert_eq!(
            ids, wanted,
            "a preset never customised shows its own defaults"
        );
    }

    #[test]
    fn a_preset_file_reads_the_display_s_list_for_that_file() {
        let catalogue = file(
            "mine",
            vec![bar_presets::Bar {
                start: vec!["workspaces".into()],
                end: vec!["clock".into()],
                ..bar_presets::Bar::default()
            }],
        );
        let mut saved = BarSettings::default();
        let mut display = settings::DisplaySettings {
            preset: Some("mine".into()),
            widgets: vec![settings::WidgetSetting {
                id: "workspaces".into(),
                enabled: false,
                zone: None,
            }],
            ..settings::DisplaySettings::default()
        };
        display.shows.insert(
            "mine".into(),
            vec![settings::WidgetSetting {
                id: "clock".into(),
                enabled: false,
                zone: None,
            }],
        );
        saved.displays.insert("d".into(), display);
        let screens = plan_in(
            vec![area("d", false, true)],
            982.0,
            &saved,
            &catalogue,
            false,
            |_, _, _| None,
        );
        let shape = screen_of(&screens, "d").display.shape.clone().unwrap();
        assert_eq!(
            shape.start,
            ["workspaces"],
            "Nimble's list is not the file's"
        );
        assert!(
            shape.end.is_empty(),
            "the file's own list switched Clock off"
        );
    }

    #[test]
    fn main_s_full_and_centre_wing_layouts_still_draw_under_nimble() {
        let mut saved = owner_settings();
        saved.displays.get_mut(HISENSE).unwrap().layout = "centre-wing".into();
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let screen = screen_of(&screens, HISENSE);
        assert_eq!(screen.display.layout, Layout::CentreWing.name());
        assert!(screen.wing_limit.is_some());
        saved.displays.get_mut(HISENSE).unwrap().layout = "full".into();
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let screen = screen_of(&screens, HISENSE);
        assert_eq!(screen.display.layout, Layout::Full.name());
        assert_eq!(screen.display.shape, None);
        assert_eq!(screen.display.preset, Preset::default());
    }

    #[test]
    fn each_look_sizes_its_own_capsule_row() {
        let mut saved = owner_settings();
        saved.preset = "Tall".into();
        saved.presets.insert(
            "Tall".into(),
            Preset {
                cap_h: 3600,
                ext_h: 4000,
                ..Preset::default()
            },
        );
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let tall = Preset {
            cap_h: 3600,
            ext_h: 4000,
            ..Preset::default()
        };
        let hisense = &owner_desk()[1];
        let expected = layout::geometry_with_row(
            Layout::Capsules,
            hisense.full,
            hisense.visible,
            0.0,
            982.0,
            tall.capsule_row(false).ceil(),
        );
        assert_eq!(screen_of(&screens, HISENSE).frame, expected.frame);
    }

    #[test]
    fn a_custom_file_shows_its_bars_without_the_capsules_a_display_switched_off() {
        let catalogue = file(
            "studio",
            vec![bar_presets::Bar {
                edge: Edge::Top,
                start: vec!["workspaces".into(), "frontApp".into()],
                end: vec!["cpu".into(), "aiUsage".into(), "clock".into()],
                ..bar_presets::Bar::default()
            }],
        );
        let saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": { "left": {
                "preset": "studio",
                "shows": { "studio": [
                    { "id": "cpu", "enabled": false },
                    { "id": "battery", "enabled": true }
                ] }
            } }
        }))
        .unwrap();
        let screens = plan_in(office(), 982.0, &saved, &catalogue, false, |_, _, _| None);
        let shape = screen_of(&screens, "left").display.shape.clone().unwrap();
        assert_eq!(shape.start, ["workspaces", "frontApp"]);
        assert_eq!(shape.end, ["ai", "clock", "battery"]);
        assert_eq!(screen_of(&screens, "left").display.bar_preset, "studio");
    }

    #[test]
    fn a_display_says_when_it_cannot_draw_a_bar_as_planned() {
        let screen = rect(office()[1].full);
        let reason = |catalogue: &Catalogue, preset: &str| {
            let choice = settings::DisplaySettings {
                preset: Some(preset.into()),
                ..Default::default()
            };
            choose(
                &BarSettings::default(),
                catalogue,
                &choice,
                (false, 0.0),
                screen,
                &[],
                false,
            )
            .fallback
        };
        let none = Catalogue::default();
        assert_eq!(reason(&none, "strip"), None);
        assert_eq!(reason(&none, "rail"), None);
        let twice = file(
            "twice",
            vec![bar_presets::Bar::default(), bar_presets::Bar::default()],
        );
        assert!(reason(&twice, "twice").unwrap().contains("same edge"));
    }

    fn top_and_bottom() -> Catalogue {
        file(
            "two",
            vec![
                bar_presets::Bar {
                    edge: Edge::Top,
                    length: Length::Full,
                    thickness: 32,
                    start: vec!["frontApp".into()],
                    end: vec!["cpu".into(), "clock".into()],
                    ..bar_presets::Bar::default()
                },
                bar_presets::Bar {
                    edge: Edge::Bottom,
                    length: Length::Fit,
                    thickness: 52,
                    centre: vec!["workspaces".into(), "focus".into()],
                    ..bar_presets::Bar::default()
                },
            ],
        )
    }

    #[test]
    fn a_display_shows_each_of_its_presets_bars_in_its_own_window() {
        use crate::bar::registry::{PanelState, combine, label_for, reservations};
        let mut saved = top_bars();
        saved.displays.insert(
            "right".into(),
            settings::DisplaySettings {
                preset: Some("two".into()),
                ..Default::default()
            },
        );
        let screens = plan_in(
            office(),
            982.0,
            &saved,
            &top_and_bottom(),
            false,
            |_, _, _| None,
        );
        let right: Vec<_> = screens
            .iter()
            .filter(|screen| screen.display.id == "right")
            .collect();
        assert_eq!(right.len(), 2, "a top bar and a bottom bar");
        assert_eq!(right[0].display.layout, Layout::Full.name());
        assert_eq!(right[1].display.layout, Layout::Bottom.name());
        let labels: Vec<_> = right
            .iter()
            .map(|screen| label_for(&screen.display))
            .collect();
        assert_eq!(labels, ["bar-right", "bar-right:bar1"]);
        assert!(
            right[1].frame.y < right[0].frame.y,
            "the second bar sits below the first, counting up from the bottom"
        );
        assert_eq!(shown(right[1]), ["workspaces", "focus"]);
        assert!(shown(right[0]).contains(&"frontApp".to_string()));
        assert!(
            !shown(right[0]).contains(&"workspaces".to_string()),
            "each bar shows only its own capsules"
        );
        let panels = right
            .iter()
            .map(|screen| {
                (
                    label_for(&screen.display),
                    PanelState {
                        display: screen.display.clone(),
                        shown: true,
                        reservation: screen.reservation,
                        wing: None,
                    },
                )
            })
            .collect();
        let (reserved, _) = reservations(&panels);
        let room = reserved["right"];
        assert_eq!(
            room,
            combine(right[0].reservation, right[1].reservation),
            "tiles keep clear of both bars"
        );
        assert!(room.top.is_some() && room.bottom.is_some());
        assert!(
            screens
                .iter()
                .filter(|screen| screen.display.id != "right")
                .all(|screen| screen.display.bar == 0),
            "displays with a one-bar preset keep one window"
        );
    }

    /// One 1280 by 800 display, as the X11 and Sway desktop suites set up.
    fn lone() -> Vec<DisplayArea> {
        let frame = Frame {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 800.0,
        };
        vec![DisplayArea {
            full: frame,
            visible: frame,
            primary: true,
            ..placed("ONE", "ONE", 0.0, 1280.0)
        }]
    }

    /// The bars `lone` shows with `saved` and `catalogue`, without any
    /// Workspace tab.
    fn lone_bars(saved: &BarSettings, catalogue: &Catalogue) -> Vec<Screen> {
        plan_in(lone(), 800.0, saved, catalogue, false, |_, _, _| None)
            .into_iter()
            .filter(|screen| screen.display.layout != Layout::NotchTab.name())
            .collect()
    }

    #[test]
    fn the_old_top_and_bottom_rule_draws_one_strip_so_two_bars_need_a_preset_file() {
        let mut saved = top_bars();
        saved.rules.external = "top-and-bottom".into();
        let strip = lone_bars(&saved, &Catalogue::default());
        assert_eq!(strip.len(), 1, "Strip is one bar along the top");
        assert_eq!(strip[0].display.bar_preset, "strip");
        assert!(strip[0].reservation.bottom.is_none());

        let folder = tempfile::tempdir().unwrap();
        let presets = bar_presets::folder(folder.path());
        std::fs::create_dir_all(&presets).unwrap();
        // The file the X11 desktop suite writes for its top and bottom bars.
        std::fs::write(
            presets.join("two-bars.toml"),
            "type = \"bar\"\nname = \"Two bars\"\n\n\
             [[bars]]\nedge = \"top\"\nlength = \"full\"\nthickness = 32\n\
             start = [\"frontApp\"]\nend = [\"clock\"]\n\n\
             [[bars]]\nedge = \"bottom\"\nlength = \"fit\"\nthickness = 52\n\
             centre = [\"workspaces\"]\n",
        )
        .unwrap();
        let catalogue = bar_presets::load(folder.path());
        assert!(catalogue.problems.is_empty(), "{:?}", catalogue.problems);
        saved.rules.external = "two-bars".into();
        let bars = lone_bars(&saved, &catalogue);
        let layouts: Vec<_> = bars.iter().map(|screen| screen.display.layout).collect();
        assert_eq!(layouts, [Layout::Full.name(), Layout::Bottom.name()]);
        let (top, bottom) = (bars[0].reservation, bars[1].reservation);
        assert!(
            top.top.is_some_and(|edge| edge > 0 && edge < 100) && top.bottom.is_none(),
            "the top bar reserves only the top: {top:?}"
        );
        assert!(
            bottom.bottom.is_some_and(|edge| edge > 700 && edge < 800) && bottom.top.is_none(),
            "the bottom bar reserves only the bottom: {bottom:?}"
        );
    }

    #[test]
    fn a_lone_display_draws_at_the_top_by_default_and_an_outer_rail_on_its_left() {
        let top = lone_bars(&top_bars(), &Catalogue::default());
        assert_eq!(top.len(), 1);
        assert!(top[0].reservation.top.is_some());
        assert!(top[0].reservation.left.is_none() && top[0].reservation.right.is_none());

        let rail = lone_bars(&outer_rails(), &Catalogue::default());
        assert_eq!(rail.len(), 1);
        assert_eq!(rail[0].display.layout, Layout::RailLeft.name());
        let reserved = rail[0].reservation;
        assert!(
            reserved.left.is_some_and(|edge| (30..=80).contains(&edge))
                && reserved.top.is_none()
                && reserved.right.is_none(),
            "with no display beside it the rail takes the left side: {reserved:?}"
        );
    }

    #[test]
    fn a_second_bar_on_an_edge_the_first_holds_is_left_out() {
        let catalogue = file(
            "rails",
            vec![
                bar_presets::Bar {
                    edge: Edge::Outer,
                    length: Length::Full,
                    ..bar_presets::Bar::default()
                },
                bar_presets::Bar {
                    edge: Edge::Left,
                    ..bar_presets::Bar::default()
                },
            ],
        );
        let choice = settings::DisplaySettings {
            preset: Some("rails".into()),
            ..Default::default()
        };
        let left = rect(office()[0].full);
        let right = rect(office()[1].full);
        let chosen = choose(
            &BarSettings::default(),
            &catalogue,
            &choice,
            (false, 0.0),
            left,
            &[right],
            false,
        );
        assert_eq!(chosen.layout, Layout::RailLeft);
        assert!(chosen.extras.is_empty());
        assert!(chosen.fallback.unwrap().contains("same edge"));
    }

    #[test]
    fn a_desktop_that_draws_only_top_bars_shows_no_second_bar() {
        let mut saved = top_bars();
        saved.top_only = true;
        saved.rules.external = "two".into();
        let screens = plan_in(
            office(),
            982.0,
            &saved,
            &top_and_bottom(),
            false,
            |_, _, _| None,
        );
        assert!(screens.iter().all(|screen| screen.display.bar == 0));
    }

    #[test]
    fn a_bottom_bar_sits_on_the_bottom_edge_and_keeps_tiles_above_it() {
        let screen = rect(office()[1].full);
        let choice = settings::DisplaySettings {
            preset: Some("strip".into()),
            position: Some("bottom".into()),
            ..Default::default()
        };
        let chosen = choose(
            &BarSettings::default(),
            &Catalogue::default(),
            &choice,
            (false, 0.0),
            screen,
            &[],
            false,
        );
        assert_eq!(chosen.layout, Layout::Bottom);
        assert_eq!(chosen.shape.unwrap().side, "bottom");
        let full = Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let geometry = layout::geometry_with_row(Layout::Bottom, full, full, 0.0, 1080.0, 44.0);
        assert_eq!(geometry.frame.y, 0.0);
        assert_eq!(geometry.reservation.bottom, Some(1036));
        let area = layout::reserve(
            Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            &geometry.reservation,
        );
        assert_eq!((area.y, area.height), (0, 1036));
    }

    #[test]
    fn built_in_displays_are_told_apart_by_the_platform_not_the_name() {
        let saved = BarSettings::default();
        let screen = rect(office()[0].full);
        let kind = |built_in, notched| {
            let chosen = choose(
                &saved,
                &Catalogue::default(),
                &Default::default(),
                (built_in, if notched { 32.0 } else { 0.0 }),
                screen,
                &[],
                false,
            );
            (chosen.id, chosen.kind)
        };
        assert_eq!(kind(true, true), ("nimble".into(), "notched"));
        assert_eq!(kind(true, false), ("nimble".into(), "builtin"));
        assert_eq!(kind(false, false), ("nimble".into(), "external"));
    }

    #[test]
    fn a_windows_laptop_screen_keeps_its_top_bar_whatever_its_name() {
        // Windows names a monitor by its GDI device or model and macOS
        // translates its names; the platform's built-in signal decides.
        let laptop = DisplayArea {
            built_in: true,
            ..placed("panel", r"\\.\DISPLAY1", 0.0, 1920.0)
        };
        let screens = plan_for(vec![laptop], &BarSettings::default());
        assert_eq!(screens[0].display.bar_preset, "nimble");
        assert_eq!(screens[0].display.kind, "builtin");
        assert_eq!(screens[0].display.layout, Layout::Capsules.name());
        assert_eq!(screens[0].reservation.left, None);
    }

    fn plan_for(areas: Vec<DisplayArea>, saved: &BarSettings) -> Vec<Screen> {
        plan(areas, 982.0, saved, false, |_, _, _| None)
    }

    const MACBOOK: &str = "37D8832A-2D66-02CA-B9F7-8F30A301B230";
    const HISENSE: &str = "151BBE7A-68EF-486A-B31D-04D4DAAE1B2E";
    const ULTRAWIDE: &str = "A983F3FB-20DD-4BE8-AC0B-7D174FAE31EC";

    fn owner_settings() -> BarSettings {
        let text = r#"
enabled = true
preset = ""

[displays]

[displays.37D8832A-2D66-02CA-B9F7-8F30A301B230]
layout = "capsules"
widgets = [{ enabled = true, id = "cpu" }, { enabled = true, id = "workspaces" }, { enabled = true, id = "frontApp" }, { enabled = true, id = "memory" }, { enabled = true, id = "ai" }, { enabled = true, id = "battery" }, { enabled = true, id = "volume" }, { enabled = true, id = "clock" }]
name = "Built-in Retina Display"
builtIn = true
kind = "notched"

[displays.151BBE7A-68EF-486A-B31D-04D4DAAE1B2E]
layout = "auto"
widgets = []
name = "HISENSE"

[presets]

[layoutNotice]
enabled = true
stayMs = 800
style = "all"
"#;
        let value: toml::Value = toml::from_str(text).unwrap();
        serde_json::from_value(serde_json::to_value(value).unwrap()).unwrap()
    }

    fn owner_desk() -> Vec<DisplayArea> {
        let frame = |x: f64, width: f64, height: f64| Frame {
            x,
            y: 0.0,
            width,
            height,
        };
        vec![
            DisplayArea {
                id: MACBOOK.into(),
                name: "Built-in Retina Display".into(),
                primary: true,
                built_in: true,
                ..area(MACBOOK, true, true)
            },
            DisplayArea {
                id: HISENSE.into(),
                name: "HISENSE".into(),
                full: frame(1512.0, 3840.0, 2160.0),
                visible: frame(1512.0, 3840.0, 2135.0),
                ..placed(HISENSE, "HISENSE", 1512.0, 3840.0)
            },
            DisplayArea {
                id: ULTRAWIDE.into(),
                name: "AG493UG7R4".into(),
                full: frame(-5120.0, 5120.0, 1440.0),
                visible: frame(-5120.0, 5120.0, 1415.0),
                ..placed(ULTRAWIDE, "AG493UG7R4", -5120.0, 5120.0)
            },
        ]
    }

    fn enabled(widgets: &[settings::WidgetSetting]) -> Vec<(&str, bool)> {
        widgets
            .iter()
            .map(|widget| (widget.id.as_str(), widget.enabled))
            .collect()
    }

    #[test]
    fn the_owner_s_displays_draw_exactly_main_s_bar_after_the_upgrade() {
        let saved = owner_settings();
        assert!(saved.enabled, "the owner's file still turns the bar on");
        let areas = owner_desk();
        let screens = plan(areas.clone(), 982.0, &saved, true, |_, _, _| None);
        assert_eq!(
            screens.len(),
            3,
            "one window per display: no extras and no tabs"
        );
        for area in &areas {
            let screen = screens
                .iter()
                .find(|screen| screen.display.id == area.id)
                .unwrap();
            let display = &screen.display;
            assert_eq!(display.layout, Layout::Capsules.name(), "{}", area.name);
            assert_eq!(display.shape, None, "{}", area.name);
            assert_eq!(display.preset, Preset::default(), "{}", area.name);
            assert_eq!(display.fallback, None, "{}", area.name);
            assert_eq!(display.wing_limit, None, "{}", area.name);
            let main = layout::geometry_with_row(
                Layout::Capsules,
                area.full,
                area.visible,
                area.notch_height,
                982.0,
                Preset::default()
                    .capsule_row(area.notch_height > 0.0)
                    .ceil(),
            );
            assert_eq!(screen.frame, main.frame, "{}", area.name);
            assert_eq!(screen.reservation, main.reservation, "{}", area.name);
        }
        let widgets = |id: &str| {
            screens
                .iter()
                .find(|screen| screen.display.id == id)
                .unwrap()
                .display
                .widgets
                .clone()
        };
        assert_eq!(
            enabled(&widgets(MACBOOK)),
            [
                ("cpu", true),
                ("workspaces", true),
                ("frontApp", true),
                ("memory", true),
                ("ai", true),
                ("battery", true),
                ("volume", true),
                ("clock", true)
            ]
        );
        assert_eq!(enabled(&widgets(HISENSE)), [("ai", true)]);
        assert_eq!(enabled(&widgets(ULTRAWIDE)), [("ai", true)]);
    }

    fn owner_desk_record(top_only: bool) -> Desk {
        Desk {
            areas: owner_desk(),
            desktop_top: 982.0,
            top_only,
        }
    }

    fn drawn(screens: &[Screen]) -> Vec<(Display, Frame, Reservation)> {
        screens
            .iter()
            .map(|screen| (screen.display.clone(), screen.frame, screen.reservation))
            .collect()
    }

    #[test]
    fn each_bar_knows_its_window_frame_from_the_display_s_top_left() {
        let screens = plan(owner_desk(), 982.0, &owner_settings(), true, |_, _, _| None);
        let macbook = screen_of(&screens, MACBOOK);
        let [x, y, width, height] = macbook.display.frame;
        assert_eq!((x, y), (0.0, 0.0), "a top bar starts at the top-left");
        assert_eq!((width, height), (macbook.frame.width, macbook.frame.height));
        let mut saved = owner_settings();
        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("strip".into());
        hisense.position = Some("bottom".into());
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let [x, y, _, height] = screen_of(&screens, HISENSE).display.frame;
        assert_eq!(x, 0.0);
        assert_eq!(
            y + height,
            2160.0,
            "a bottom bar ends at the display's bottom"
        );
    }

    #[test]
    fn the_gallery_draws_every_shipped_preset_differently_on_every_kind_of_display() {
        let mut areas = owner_desk();
        areas.push(DisplayArea {
            id: "plain".into(),
            full: Frame {
                x: 0.0,
                y: 982.0,
                width: 1440.0,
                height: 900.0,
            },
            visible: Frame {
                x: 0.0,
                y: 982.0,
                width: 1440.0,
                height: 875.0,
            },
            built_in: true,
            primary: false,
            ..area("plain", false, false)
        });
        let desk = Desk {
            areas,
            desktop_top: 982.0,
            top_only: false,
        };
        let saved = owner_settings();
        let workspaces = Workspaces::default();
        for id in [MACBOOK, HISENSE, ULTRAWIDE, "plain"] {
            let looks: Vec<_> = styles::shipped()
                .iter()
                .map(|style| {
                    let bars = preview(
                        &desk,
                        &saved,
                        &Catalogue::default(),
                        true,
                        &workspaces,
                        id,
                        style.id,
                    );
                    let silhouette: Vec<_> = bars
                        .iter()
                        .map(|bar| {
                            (
                                bar.display.layout,
                                bar.display.shape.as_ref().map(|shape| {
                                    (shape.side, shape.length, shape.thickness, shape.finish)
                                }),
                            )
                        })
                        .collect();
                    (style.id, silhouette)
                })
                .collect();
            for (index, (one, silhouette)) in looks.iter().enumerate() {
                for (other, theirs) in &looks[index + 1..] {
                    assert_ne!(silhouette, theirs, "{one} and {other} look alike on {id}");
                }
            }
        }
    }

    #[test]
    fn a_preview_is_the_plan_after_really_choosing_that_preset_and_saves_nothing() {
        let desk = owner_desk_record(false);
        let saved = owner_settings();
        let before = saved.clone();
        let catalogue = Catalogue::default();
        let workspaces = Workspaces::default();
        let preview = preview(
            &desk,
            &saved,
            &catalogue,
            true,
            &workspaces,
            HISENSE,
            "rail",
        );
        assert_eq!(saved, before, "the saved settings are untouched");
        let mut chosen = owner_settings();
        let hisense = chosen.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("rail".into());
        hisense.layout.clear();
        let real: Vec<Screen> = as_shown(&desk, &chosen, &catalogue, true, &workspaces)
            .into_iter()
            .filter(|screen| screen.display.id == HISENSE)
            .collect();
        assert_eq!(drawn(&preview), drawn(&real));
        assert_eq!(preview[0].display.bar_preset, "rail");
        let nimble = super::preview(
            &desk,
            &saved,
            &catalogue,
            true,
            &workspaces,
            MACBOOK,
            "nimble",
        );
        let today: Vec<Screen> = as_shown(&desk, &saved, &catalogue, true, &workspaces)
            .into_iter()
            .filter(|screen| screen.display.id == MACBOOK)
            .collect();
        assert_eq!(
            drawn(&nimble),
            drawn(&today),
            "Nimble at Top is what it shows now"
        );
    }

    #[test]
    fn a_preview_keeps_the_display_s_position_when_the_preset_offers_it() {
        let desk = owner_desk_record(false);
        let mut saved = owner_settings();
        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.preset = Some("nimble".into());
        hisense.position = Some("right".into());
        let catalogue = Catalogue::default();
        let workspaces = Workspaces::default();
        let rail = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "rail",
        );
        assert_eq!(rail[0].display.shape.as_ref().unwrap().side, "right");
        let strip = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "strip",
        );
        assert_eq!(
            strip[0].display.shape.as_ref().unwrap().side,
            "top",
            "Strip's default"
        );
    }

    #[test]
    fn previews_on_a_top_only_desktop_match_what_the_bar_draws_there() {
        let desk = owner_desk_record(true);
        let mut saved = owner_settings();
        saved.displays.get_mut(HISENSE).unwrap().layout = "rail-left".into();
        let catalogue = Catalogue::default();
        let workspaces = Workspaces::default();
        let real: Vec<Screen> = plan_in(
            owner_desk(),
            982.0,
            &top_only(&saved),
            &catalogue,
            false,
            |_, _, _| None,
        )
        .into_iter()
        .filter(|screen| display_label_is_bar(&label_for(&screen.display)))
        .filter(|screen| screen.display.id == HISENSE)
        .collect();
        let nimble = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "nimble",
        );
        assert_eq!(nimble[0].display.layout, Layout::Capsules.name());
        let rail = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "rail",
        );
        assert_eq!(rail.len(), 1, "no second window and no tab");
        assert_eq!(rail[0].display.bar_preset, "nimble");
        assert!(
            rail[0]
                .display
                .fallback
                .as_deref()
                .unwrap()
                .contains("only at the top")
        );
        assert_eq!(real.len(), 1);
        assert_eq!(real[0].display.layout, Layout::Capsules.name());
    }

    #[test]
    fn a_notch_is_measured_from_the_menu_bar_areas_beside_it() {
        let screens = plan_for(vec![area("built-in", true, true)], &BarSettings::default());
        let display = &screens[0].display;
        assert_eq!(display.notch_width, 1512.0 - 650.0 - 670.0);
        assert_eq!(display.notch_offset, -10.0);
        assert_eq!(display.notch_height, 32.0);
        assert!(display.primary);
    }

    #[test]
    fn a_display_without_a_notch_has_no_notch_measurements() {
        let screens = plan_for(
            vec![area("external", false, false)],
            &BarSettings::default(),
        );
        let display = &screens[0].display;
        assert_eq!(
            (
                display.notch_width,
                display.notch_offset,
                display.notch_height
            ),
            (0.0, 0.0, 0.0)
        );
        assert!(!display.primary);
        assert_eq!(screens[0].name, "Display external");
    }

    #[test]
    fn each_display_gets_one_bar_in_order_and_keeps_its_full_screen_state() {
        let mut second = area("b", false, false);
        second.full_screen = true;
        let screens = plan_for(vec![area("a", true, true), second], &top_bars());
        let ids: Vec<_> = screens
            .iter()
            .map(|screen| (screen.display.id.as_str(), screen.full_screen))
            .collect();
        assert_eq!(ids, [("a", false), ("b", true)]);
        assert!(
            screens
                .iter()
                .all(|screen| screen.display.layout != Layout::NotchTab.name())
        );
    }

    #[test]
    fn a_rail_display_without_workspaces_gets_no_empty_workspace_tab() {
        let mut saved = BarSettings::default();
        saved.displays.insert(
            "side".into(),
            settings::DisplaySettings {
                layout: Layout::RailLeft.name().into(),
                ..settings::DisplaySettings::default()
            },
        );
        let areas = || vec![area("main", false, true), area("side", false, false)];
        let row = |display: &str| super::super::Workspace {
            name: "Code".into(),
            display_id: Some(display.into()),
            showing: true,
            focused: true,
            windows: 1,
        };
        let tab_on_side = |workspaces: &Workspaces| {
            without_empty_tabs(plan_for(areas(), &saved), workspaces)
                .iter()
                .any(|screen| {
                    screen.display.id == "side" && screen.display.layout == Layout::NotchTab.name()
                })
        };

        let elsewhere = Workspaces {
            managing: true,
            rows: vec![row("main")],
        };
        assert!(!tab_on_side(&elsewhere));
        let kept = without_empty_tabs(plan_for(areas(), &saved), &elsewhere);
        assert!(kept.iter().any(|screen| screen.display.id == "side"
            && screen.display.layout == Layout::RailLeft.name()));

        let here = Workspaces {
            managing: true,
            rows: vec![row("side")],
        };
        assert!(tab_on_side(&here));
        assert!(tab_on_side(&Workspaces::default()));
    }

    #[test]
    fn the_backend_reports_the_window_sides_for_each_display() {
        let screens = plan(
            vec![area("a", false, true)],
            982.0,
            &BarSettings::default(),
            false,
            |id, x, width| {
                (id == "a").then_some(WindowSides {
                    left: x + 8.0,
                    right: width - 1500.0,
                })
            },
        );
        assert_eq!(
            screens[0].display.window_sides,
            Some(WindowSides {
                left: 8.0,
                right: 12.0
            })
        );
    }

    #[test]
    fn bars_come_from_the_displays_the_backend_reports() {
        let mut backend = FakeWindows {
            displays: vec![area("a", true, true), area("b", false, false)],
            ..FakeWindows::default()
        };
        let screens = bars(&mut backend, &top_bars(), false, |_, _, _| None);
        assert_eq!(screens.len(), 2);
        assert_eq!(screens[1].display.id, "b");
        assert_eq!(backend.calls, ["displays"]);
        let mut empty = FakeWindows::default();
        assert!(bars(&mut empty, &BarSettings::default(), false, |_, _, _| None).is_empty());
    }

    #[test]
    fn tiling_takes_a_bars_space_once_whether_or_not_the_system_reserves_it() {
        use crate::bar::registry::{PanelState, label_for, reservations};
        use crate::bar::window::{Support, area_for_windows};
        use std::collections::BTreeMap;

        let mut backend = FakeWindows {
            displays: vec![area("a", false, true)],
            ..FakeWindows::default()
        };
        let panels: BTreeMap<_, _> =
            bars(&mut backend, &BarSettings::default(), false, |_, _, _| None)
                .into_iter()
                .map(|screen| {
                    (
                        label_for(&screen.display),
                        PanelState {
                            display: screen.display,
                            shown: true,
                            reservation: screen.reservation,
                            wing: None,
                        },
                    )
                })
                .collect();
        let (reserved, visible) = reservations(&panels);
        assert!(visible);
        let reservation = reserved.get("a").expect("the bar reserves space");
        let screen = crate::tiling::Rect {
            x: 0,
            y: 32,
            width: 1512,
            height: 950,
        };
        let own = Support {
            shows_bar: true,
            reserves_space: false,
            ..Support::NONE
        };
        let system = Support {
            shows_bar: true,
            reserves_space: true,
            ..Support::NONE
        };
        let taken = area_for_windows(screen, Some(reservation), own);
        assert!(taken.height < screen.height || taken.width < screen.width);
        assert_eq!(area_for_windows(screen, Some(reservation), system), screen);
        assert_eq!(area_for_windows(screen, None, own), screen);
    }
}
