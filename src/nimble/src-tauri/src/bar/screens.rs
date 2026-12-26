//! Turns the displays a backend reports into the bars to show: each bar's
//! layout, frame, reserved space and widgets. The backend only measures its
//! displays; everything else here is shared and tested on every system.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use super::bar_presets::{self, Catalogue, Edge, Fallback, Length};
use super::geometry::{self, Side};
use super::layout::{self, Frame, Geometry, Layout, Reservation};
use super::preset::Preset;
use super::registry::{Desk, display_label_is_bar, has_workspace_tab, label_for};
use super::settings::{self, BarSettings, NotchChoice, Resolved};
use super::styles;
use super::theme::Source;
use super::widget_displays::{Connected, Homes};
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
    pub reservation: Reservation,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub gap: f64,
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
    let homes = Homes::of(
        saved,
        &areas
            .iter()
            .map(|area| Connected {
                id: &area.id,
                name: &area.name,
                main: area.primary,
            })
            .collect::<Vec<_>>(),
    );
    let source = saved.theme.source(catalogue);
    let mut all: Vec<Screen> = areas
        .into_iter()
        .flat_map(|area| {
            let DisplayArea {
                id,
                name,
                full,
                bar_area,
                visible,
                notch_height,
                notch_left,
                notch_right,
                primary,
                full_screen,
                built_in,
            } = area;
            let mut choice = saved.choice(&id, &connected);
            choice.widgets =
                settings::own_widgets(&choice.widgets, source, ai_configured, &homes, &id);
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
                chosen.away_from_main(|widget| homes.shows_on(widget, &id) == Some(true))
            };
            let bar_area = bar_area.unwrap_or(full);
            let camera = notch_height;
            let (notch_width, notch_height, notch_offset) = if chosen.drawn_notch {
                (DRAWN_NOTCH.width, DRAWN_NOTCH.height, 0.0)
            } else if camera > 0.0 && choice.notch != NotchChoice::None {
                (
                    (full.width - notch_left - notch_right).max(0.0),
                    camera,
                    (notch_left - notch_right) / 2.0,
                )
            } else {
                (0.0, 0.0, 0.0)
            };
            let capsule_row = chosen.look.capsule_row(notch_height > 0.0).ceil();
            let frame_for = |placed: Placed| {
                let geometry = layout::geometry_with_row(
                    placed.layout,
                    bar_area,
                    visible,
                    notch_height,
                    desktop_top,
                    placed.capsule_row.unwrap_or(capsule_row),
                );
                let Geometry { frame, reservation } = match (placed.side_bar, placed.row) {
                    (Some(rail), _) => layout::fit_rail(geometry, placed.layout, visible, rail),
                    (None, Some(row)) => {
                        layout::fit_full(geometry, bar_area, notch_height, desktop_top, row)
                    }
                    (None, None) => geometry,
                };
                let reservation = if choice.notch == NotchChoice::None {
                    layout::clear_of_camera(reservation, bar_area, camera, desktop_top)
                } else {
                    reservation
                };
                (frame, reservation)
            };
            let layout = chosen.layout;
            let placed = Placed {
                layout,
                side_bar: chosen.side_bar,
                row: chosen.row,
                capsule_row: chosen.capsule_row,
            };
            let gap = placed.gap_past_frame();
            let (frame, reservation) = frame_for(placed);
            let window_sides = sides(&id, bar_area.x, bar_area.width);
            let display = Display {
                id,
                notch_width,
                notch_height,
                notch_offset,
                layout: layout.name(),
                narrow: layout::is_narrow(bar_area.width),
                widgets: chosen.widgets,
                preset: chosen.look,
                bar_preset: chosen.id,
                fallback: chosen.fallback,
                primary,
                window_sides,
                area: [full.x, full.y, full.width, full.height],
                frame: relative(frame, full),
                bar: 0,
                shape: Some(chosen.shape),
                kind: chosen.kind,
                drawn_notch: chosen.drawn_notch,
                more_bars: !chosen.extras.is_empty(),
                hidden_percentages: saved.hidden_percentages(),
            };
            let extras: Vec<Screen> = chosen
                .extras
                .into_iter()
                .map(|extra| {
                    let (frame, reservation) = frame_for(extra.placed);
                    Screen {
                        display: Display {
                            frame: relative(frame, full),
                            layout: extra.placed.layout.name(),
                            widgets: extra.capsules,
                            bar: extra.index,
                            shape: Some(extra.shape),
                            ..display.clone()
                        },
                        name: name.clone(),
                        full,
                        frame,
                        visible,
                        reservation,
                        gap: extra.placed.gap_past_frame(),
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
                reservation,
                gap,
                full_screen,
            })
            .chain(extras)
            .collect::<Vec<_>>()
        })
        .collect();
    if !cfg!(any(target_os = "macos", test)) {
        return all;
    }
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
                    // The tab is drawn as Nimble's, never as the shape of
                    // the bar it belongs to.
                    shape: None,
                    ..screen.display.clone()
                },
                name: screen.name.clone(),
                full: screen.full,
                frame,
                visible: screen.visible,
                reservation,
                gap: 0.0,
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
    /// A full-length top or bottom bar's size from the preset, in points.
    pub row: Option<layout::Row>,
    /// A floating, islands or fit bar's row: margin, thickness and gap.
    pub capsule_row: Option<f64>,
    /// How the bar window draws the first bar from the preset.
    pub shape: Shape,
    pub widgets: Vec<settings::WidgetSetting>,
    /// The preset's other bars this display shows.
    pub extras: Vec<Extra>,
    /// Readings show only on the main display.
    pub main_display_readings: bool,
    /// The display rule that applies here, as the page names it.
    pub kind: &'static str,
    /// The bar draws a notch at the top of a display without one.
    pub drawn_notch: bool,
}

/// Capsules that show a reading, which "Readings on main display only"
/// leaves out of bars on other displays.
const READINGS: [&str; 10] = [
    "cpu",
    "memory",
    "battery",
    "volume",
    "network",
    "bluetooth",
    "teams",
    "github",
    "ai",
    "aiUsage",
];

impl Chosen {
    /// This choice on a display that is not the main one: a preset that keeps
    /// readings to the main display drops them from every bar here.
    pub fn away_from_main(self, kept_here: impl Fn(&str) -> bool) -> Self {
        if !self.main_display_readings {
            return self;
        }
        self.without(|id| READINGS.contains(&id.as_str()) && !kept_here(id))
    }

    fn without(mut self, reading: impl Fn(&String) -> bool + Copy) -> Self {
        let hide = |widgets: &mut Vec<settings::WidgetSetting>| {
            for widget in widgets.iter_mut().filter(|widget| reading(&widget.id)) {
                widget.enabled = false;
            }
        };
        hide(&mut self.widgets);
        self.shape.drop_readings(reading);
        for extra in &mut self.extras {
            hide(&mut extra.capsules);
            extra.shape.drop_readings(reading);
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
    /// `notch_height` tall, the middle is the capsules around the camera,
    /// which the bar window draws either side of it. A preset file's own
    /// middle leads the end instead, and a full-length bar grows to the
    /// camera's height so the notch sits inside it.
    fn of(bar: &bar_presets::Bar, side: Side, notch_height: f64) -> Self {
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
                ids(&bar.around_camera),
                centre[left..]
                    .iter()
                    .cloned()
                    .chain(ids(&bar.end))
                    .collect(),
            )
        } else if at_camera {
            (
                ids(&bar.start),
                ids(&bar.around_camera),
                ids(&bar.centre).into_iter().chain(ids(&bar.end)).collect(),
            )
        } else {
            (ids(&bar.start), ids(&bar.centre), ids(&bar.end))
        };
        // Whole points: a camera is never taller than a few dozen.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let camera = notch_height.ceil() as u32;
        Self {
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
        }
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
    let resolved = settings::resolve_display(choice, kind, size, saved, catalogue);
    let (resolved, fallback) = if saved.top_only {
        at_the_top(resolved, screen, others)
    } else {
        (resolved, None)
    };
    let at_top = first_side(&resolved, screen, others) == Side::Top;
    let drawn_notch = !notched && choice.notch == NotchChoice::Notch && at_top;
    let camera = if drawn_notch {
        DRAWN_NOTCH.height
    } else if choice.notch == NotchChoice::None {
        0.0
    } else {
        notch_height
    };
    let at_camera = camera > 0.0 && at_top;
    let display = Here {
        notch_height: camera,
        screen,
        others,
        rule_kind,
        top_only: saved.top_only,
    };
    let mut chosen = match resolved.source {
        Source::Shipped(style) => {
            let widgets = settings::what_shows(&choice.widgets, style, ai_configured);
            let shown = widgets
                .iter()
                .filter(|widget| widget.enabled)
                .map(|widget| (widget.id.as_str(), widget.zone));
            from_bars(
                style.id,
                &[style.bar_placed(resolved.position, shown, at_camera)],
                style.look(),
                &display,
            )
        }
        Source::File(entry) => from_bars(
            &entry.id,
            &file_bars(
                &entry.preset.bars,
                &choice.widgets,
                resolved.source.around_notch(),
                at_camera,
            ),
            entry.preset.style.clone(),
            &display,
        ),
    };
    saved.theme.apply(&resolved.source, &mut chosen.look);
    if fallback.is_some() {
        chosen.fallback = fallback;
    }
    chosen.drawn_notch = drawn_notch;
    chosen
}

/// The notch a bar draws at the top of a display without one, centred, as
/// wide and tall as a MacBook's, in points.
pub(super) struct DrawnNotch {
    pub width: f64,
    pub height: f64,
}

pub(super) const DRAWN_NOTCH: DrawnNotch = DrawnNotch {
    width: 185.0,
    height: 32.0,
};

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

fn first_side(resolved: &Resolved<'_>, screen: Rect, others: &[Rect]) -> Side {
    let edge = resolved.position;
    side_of(edge, resolved.source.fallback(edge), screen, others)
}

fn at_the_top<'a>(
    resolved: Resolved<'a>,
    screen: Rect,
    others: &[Rect],
) -> (Resolved<'a>, Option<String>) {
    if first_side(&resolved, screen, others) == Side::Top {
        return (resolved, None);
    }
    let style = match resolved.source {
        Source::Shipped(style) if style.offers(Edge::Top) => style,
        _ => styles::default_style(),
    };
    (
        Resolved {
            source: Source::Shipped(style),
            position: Edge::Top,
        },
        Some(format!(
            "This desktop shows the Workspace bar only at the top, so this display uses {} at the top.",
            style.name
        )),
    )
}

/// A preset file's bars as a display shows them: without the capsules it
/// switched off, with any other capsule it switched on in the first bar, and
/// with each capsule it moved to a zone in that zone of the first bar. At the
/// camera, the capsules in `around_notch` join the middle in the display's
/// order, unless they sit in a later bar.
pub(super) fn file_bars(
    bars: &[bar_presets::Bar],
    widgets: &[settings::WidgetSetting],
    around_notch: &[&str],
    at_camera: bool,
) -> Vec<bar_presets::Bar> {
    let later = |id: &str| {
        bars.iter().skip(1).any(|bar| {
            [&bar.start, &bar.centre, &bar.end]
                .iter()
                .any(|zone| zone.iter().any(|shown| window_id(shown) == id))
        })
    };
    let moved: Vec<(String, styles::Zone)> = widgets
        .iter()
        .filter(|widget| widget.enabled && styles::CAPSULES.contains(&widget.id.as_str()))
        .filter_map(|widget| {
            let id = widget.id.as_str();
            let zone = if at_camera && around_notch.contains(&id) && !later(id) {
                Some(styles::Zone::Centre)
            } else {
                widget.zone
            };
            zone.map(|zone| (widget.id.clone(), zone))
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
            let zone = first.zone_mut(styles::home_zone(&id));
            let at = styles::opt_in_slot(&id, zone.iter().map(String::as_str));
            zone.insert(at.unwrap_or(zone.len()), id);
        }
        for (id, zone) in moved {
            first.drawn_zone_mut(zone, at_camera).push(id);
        }
    }
    bars
}

/// The capsules `bar` draws in each zone on `side`, after the camera of a
/// notched display moves them aside.
pub(super) fn drawn(bar: &bar_presets::Bar, side: Side, notched: bool) -> [Vec<String>; 3] {
    let camera = if notched { 1.0 } else { 0.0 };
    let shape = Shape::of(bar, side, camera);
    [shape.start, shape.centre, shape.end]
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
    let bars: Vec<bar_presets::Bar> = bars
        .iter()
        .zip(&sides)
        .map(|(bar, side)| at_camera(bar, *side, notch_height))
        .collect();
    let bars = bars.as_slice();
    let unplaced = geometry::unplaced_reason(bars, &sides);
    let beside = across(bars, &sides, screen, notch_height);
    let first_bar = &bars[0];
    let first = place_beside(first_bar, sides[0], beside);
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
    Chosen {
        id: id.into(),
        layout: first.layout,
        look,
        fallback: unplaced,
        side_bar: first.side_bar,
        row: first.row,
        capsule_row: first.capsule_row,
        shape: Shape::of(first_bar, sides[0], notch_height),
        widgets: capsules(first_bar),
        main_display_readings: first_bar.main_display_readings,
        extras,
        kind: rule_kind,
        drawn_notch: false,
    }
}

fn at_camera(bar: &bar_presets::Bar, side: Side, notch_height: f64) -> bar_presets::Bar {
    let mut bar = bar.clone();
    if side != Side::Top || notch_height <= 0.0 {
        return bar;
    }
    if let Some(row) = bar.beside_camera {
        bar.thickness = row.thickness;
        bar.margin = row.margin;
        bar.radius = row.radius;
    }
    if bar.hugs_camera {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let camera = notch_height.ceil() as u32;
        bar.margin = 0;
        bar.thickness = (camera + bar.below_camera).max(bar.least_at_camera);
    }
    bar
}

/// How one bar shows: its layout, and a side bar's or full-length bar's
/// size from the preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    pub layout: Layout,
    pub side_bar: Option<layout::Rail>,
    pub row: Option<layout::Row>,
    /// A floating, islands or fit bar's row from the preset: its margin,
    /// thickness and gap to windows.
    pub capsule_row: Option<f64>,
}

impl Placed {
    fn gap_past_frame(&self) -> f64 {
        let rail = self.side_bar.map(|rail| rail.gap);
        rail.or(self.row.map(|row| row.gap)).unwrap_or_default()
    }
}

/// A bar after a display's first, with its own window.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Extra {
    /// Its place in the preset's bars.
    pub index: usize,
    pub placed: Placed,
    pub capsules: Vec<settings::WidgetSetting>,
    pub shape: Shape,
}

/// A bar's capsules as the bar window reads them: its own in order, and
/// every other capsule listed as hidden so the window adds none by default.
fn capsules(bar: &bar_presets::Bar) -> Vec<settings::WidgetSetting> {
    let mut shown: Vec<settings::WidgetSetting> = Vec::new();
    for id in bar
        .start
        .iter()
        .chain(&bar.around_camera)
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
fn across(
    bars: &[bar_presets::Bar],
    sides: &[Side],
    screen: Rect,
    notch_height: f64,
) -> (f64, f64) {
    let room = |edge: Side| {
        bars.iter()
            .zip(sides)
            .find(|(_, side)| **side == edge)
            .map_or(0.0, |(bar, side)| {
                let reserve = f64::from(geometry::place(bar, *side, screen, 0, 0).reserve);
                if edge == Side::Bottom {
                    reserve
                } else if bar.length == Length::Full {
                    reserve + (notch_height - f64::from(bar.thickness)).max(0.0)
                } else {
                    reserve.max(notch_height)
                }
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
        .then(|| layout::Row {
            thickness: f64::from(bar.thickness),
            gap: f64::from(bar.gap),
        });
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

pub(super) fn connected(desk: &Desk) -> Vec<(String, String, bool)> {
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
            bar_area: None,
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
            bar_area: None,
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
    fn with_no_setup_every_display_draws_monolith_and_an_outer_rail_rule_draws_it_outside() {
        let screens = plan_for(office(), &BarSettings::default());
        let bars: Vec<_> = screens
            .iter()
            .map(|screen| {
                (
                    screen.display.id.as_str(),
                    screen.display.bar_preset.as_str(),
                    screen.display.layout,
                    screen.display.shape.as_ref().map(|shape| shape.side),
                )
            })
            .collect();
        assert_eq!(
            bars,
            [
                ("left", "monolith", Layout::Capsules.name(), Some("top")),
                ("right", "monolith", Layout::Capsules.name(), Some("top")),
                ("wide", "monolith", Layout::Capsules.name(), Some("top")),
            ]
        );
        let screens = plan_for(office(), &outer_rails());
        assert!(
            screens
                .iter()
                .all(|screen| screen.display.layout != Layout::NotchTab.name()),
            "without a camera the rail holds its own Workspaces, so no tab shows"
        );
        let shape = |id: &str| screen_of(&screens, id).display.shape.clone().unwrap();
        let right = shape("right");
        assert_eq!(right.side, "right");
        assert_eq!(right.start, ["frontApp"]);
        assert_eq!(right.centre, ["workspaces"]);
        assert_eq!(right.end, ["cpu", "memory", "battery", "volume", "clock"]);
        assert_eq!(shape("left").side, "left");
        assert_eq!(screens[0].display.bar_preset, "monolith");
        let left = screen_of(&screens, "left");
        assert_eq!(
            (left.frame.x, left.frame.width),
            (8.0, 48.0),
            "Monolith's rail is 48 px, 8 px off the edge"
        );
        assert_eq!(
            left.reservation.left,
            Some(64),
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
        assert_eq!(west.reservation.left, Some(64), "the west rail's room");
        assert_eq!(
            east.frame.x + east.frame.width,
            2552.0,
            "8 px off the east edge"
        );
        assert_eq!(east.reservation.right, Some(2496));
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
        assert_eq!(rail.reservation.right, Some(2496));
    }

    #[test]
    fn a_full_length_top_bar_is_as_thick_as_its_preset_says() {
        let saved: BarSettings = serde_json::from_value(serde_json::json!({
            "theme": { "id": "ember" }
        }))
        .unwrap();
        let screens = plan_for(office(), &saved);
        let left = screen_of(&screens, "left");
        assert_eq!(left.display.layout, Layout::Full.name());
        // The test desktop is 982 points tall and these displays 1440, so
        // the reservation is in that flipped space.
        assert_eq!(
            (left.frame.height, left.reservation.top),
            (28.0, Some(982 - 1440 + 28)),
            "Ember is 28 px"
        );
    }

    fn full_length(edge: Edge, thickness: u32, gap: u32) -> bar_presets::Bar {
        bar_presets::Bar {
            edge,
            length: Length::Full,
            thickness,
            gap,
            ..bar_presets::Bar::default()
        }
    }

    fn file_theme_on(area: DisplayArea, bars: Vec<bar_presets::Bar>) -> Vec<Screen> {
        let mut saved = top_bars();
        saved.theme.id = "file".into();
        let mut screens = plan_in(
            vec![area],
            982.0,
            &saved,
            &file("file", bars),
            false,
            |_, _, _| None,
        );
        screens.retain(|screen| screen.display.layout != Layout::NotchTab.name());
        screens
    }

    #[test]
    fn a_theme_file_s_gap_keeps_windows_away_from_a_full_length_bar_on_every_edge() {
        let reserved = |edge, gap| {
            let screens = file_theme_on(area("d", false, true), vec![full_length(edge, 40, gap)]);
            assert_eq!(screens.len(), 1);
            assert_eq!(screens[0].gap, f64::from(gap));
            screens[0].reservation
        };
        assert_eq!(reserved(Edge::Top, 0).top, Some(40));
        assert_eq!(reserved(Edge::Top, 32).top, Some(72));
        assert_eq!(reserved(Edge::Bottom, 0).bottom, Some(942));
        assert_eq!(reserved(Edge::Bottom, 32).bottom, Some(910));
        assert_eq!(reserved(Edge::Left, 0).left, Some(40));
        assert_eq!(reserved(Edge::Left, 32).left, Some(72));
    }

    #[test]
    fn a_side_bar_starts_below_a_top_bar_that_grew_to_the_camera() {
        for length in [Length::Full, Length::Floating] {
            for (thickness, gap) in [(28, 0), (28, 8), (40, 0)] {
                let top = bar_presets::Bar {
                    length,
                    margin: 1,
                    ..full_length(Edge::Top, thickness, gap)
                };
                let bars = vec![top, full_length(Edge::Left, 40, 0)];
                let screens = file_theme_on(area("d", true, true), bars);
                let [top, side] = &screens[..] else {
                    panic!("a top bar and a side bar");
                };
                assert_eq!(
                    982.0 - side.frame.y - side.frame.height,
                    f64::from(top.reservation.top.unwrap()),
                    "{length:?}, {thickness} thick with a gap of {gap}"
                );
            }
        }
    }

    #[test]
    fn each_bar_of_a_display_knows_whether_there_are_more() {
        let told = |bars| {
            file_theme_on(area("d", false, true), bars)
                .iter()
                .map(|screen| screen.display.more_bars)
                .collect::<Vec<_>>()
        };
        let (top, bottom) = (
            full_length(Edge::Top, 40, 0),
            full_length(Edge::Bottom, 40, 0),
        );
        assert_eq!(told(vec![top.clone()]), [false]);
        assert_eq!(told(vec![top, bottom]), [true, true]);
    }

    #[test]
    fn a_display_s_own_side_wins_over_an_earlier_rule() {
        let mut saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": {
                "left": { "position": "top" },
                "right": { "position": "right" }
            }
        }))
        .unwrap();
        saved.rules.external = "monolith:outer".into();
        let screens = plan_for(office(), &saved);
        let layouts: Vec<_> = ["left", "right", "wide"]
            .iter()
            .map(|id| screen_of(&screens, id).display.layout)
            .collect();
        assert_eq!(
            layouts,
            [
                Layout::Capsules.name(),
                Layout::RailRight.name(),
                Layout::Capsules.name()
            ],
            "the ultrawide rule comes first"
        );
    }

    #[test]
    fn a_desktop_that_places_bars_only_at_the_top_moves_a_side_or_bottom_choice_there() {
        let mut saved: BarSettings = serde_json::from_value(serde_json::json!({
            "theme": { "id": "ember" },
            "displays": {
                "left": { "position": "bottom" },
                "right": { "position": "outer" }
            }
        }))
        .unwrap();
        saved.top_only = true;
        let screens = plan_for(office(), &saved);
        let left = screen_of(&screens, "left");
        assert_eq!(left.display.bar_preset, "ember");
        assert_eq!(left.display.layout, Layout::Full.name());
        assert!(
            left.display
                .fallback
                .as_deref()
                .unwrap()
                .contains("Ember at the top")
        );
        assert_eq!(screen_of(&screens, "wide").display.fallback, None);
        saved.theme.id = "monolith".into();
        let screens = plan_for(office(), &saved);
        let right = screen_of(&screens, "right");
        assert_eq!(right.display.bar_preset, "monolith");
        assert_eq!(right.display.layout, Layout::Capsules.name());
        assert!(
            right
                .display
                .fallback
                .as_deref()
                .unwrap()
                .contains("Monolith at the top")
        );
        let file = file(
            "low",
            vec![bar_presets::Bar {
                edge: Edge::Bottom,
                ..bar_presets::Bar::default()
            }],
        );
        saved.theme.id = "low".into();
        let screens = plan_in(office(), 982.0, &saved, &file, false, |_, _, _| None);
        let wide = screen_of(&screens, "wide");
        assert_eq!(
            wide.display.bar_preset, "monolith",
            "a file that sits elsewhere gives way to the default theme"
        );
    }

    #[test]
    fn readings_on_the_main_display_only_covers_every_opt_in_widget() {
        let widgets: Vec<String> = crate::bar::widgets::opt_in()
            .map(|widget| widget.id.to_owned())
            .collect();
        let catalogue = file(
            "quiet",
            vec![bar_presets::Bar {
                main_display_readings: true,
                centre: vec!["workspaces".into()],
                end: widgets.to_vec(),
                ..bar_presets::Bar::default()
            }],
        );
        let mut saved = BarSettings::default();
        saved.theme.id = "quiet".into();
        let mut areas = vec![
            placed("main", "Main", 0.0, 2560.0),
            placed("second", "Second", 2560.0, 2560.0),
        ];
        areas[0].primary = true;
        areas[1].primary = false;
        let screens = plan_in(areas, 982.0, &saved, &catalogue, true, |_, _, _| None);
        let drawn = |id| screen_of(&screens, id).display.shape.clone().unwrap().end;
        assert_eq!(drawn("main"), widgets);
        assert!(drawn("second").is_empty(), "{:?}", drawn("second"));
        let second = shown(screen_of(&screens, "second"));
        assert!(!widgets.iter().any(|widget| second.contains(widget)));
    }

    #[test]
    fn a_display_on_ember_draws_its_own_capsules_in_ember_s_zones() {
        let mut saved = owner_settings();
        let hisense = saved.displays.entry(HISENSE.into()).or_default();
        hisense.name = Some("HISENSE".into());
        saved.theme.id = "ember".into();
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let screen = screen_of(&screens, HISENSE);
        let shape = screen.display.shape.clone().unwrap();
        assert_eq!(shape.length, Length::Full);
        assert_eq!(shape.side, "top");
        assert_eq!(
            shape.start,
            styles::drawn(&["frontApp", "ai"]),
            "AI usage leads once providers are added"
        );
        assert_eq!(shape.centre, ["workspaces"]);
        assert_eq!(shape.end, ["cpu", "memory", "battery", "volume", "clock"]);
        assert_eq!(screen.display.preset.tint, 100, "Ember is solid");
        assert_eq!(screen.frame.height, 28.0);

        let hisense = saved.displays.get_mut(HISENSE).unwrap();
        hisense.widgets = vec![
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
        ];
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let shape = screen_of(&screens, HISENSE).display.shape.clone().unwrap();
        assert_eq!(
            shape.end,
            ["clock", "battery", "memory", "volume"],
            "a capsule switched off leaves the bar, and the display's order stays"
        );
    }

    #[test]
    fn a_rail_on_the_outer_side_points_away_from_the_other_display() {
        let mut saved = owner_settings();
        let hisense = saved.displays.entry(HISENSE.into()).or_default();
        hisense.position = Some("outer".into());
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
    fn a_notched_display_on_ember_draws_its_strip_round_the_camera() {
        let mut saved = owner_settings();
        saved.theme.id = "ember".into();
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let screen = screen_of(&screens, MACBOOK);
        assert_eq!(screen.display.layout, Layout::Full.name());
        let shape = screen.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Full));
        assert_eq!(
            shape.thickness, 32,
            "the strip is as tall as the camera, so the notch sits inside it"
        );
        assert_eq!(screen.frame.height, 32.0);
        assert_eq!(
            shape.centre,
            ["workspaces"],
            "the bar splits the Workspaces round the camera"
        );
        assert_eq!(shape.start, styles::drawn(&["frontApp", "ai"]));
        assert_eq!(screen.display.notch_width, 192.0);
        assert!(!screen.display.drawn_notch, "the camera is real");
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
                "workspaces",
            ]),
            "every capsule the display chose"
        );
    }

    #[test]
    fn monolith_at_the_top_of_a_notched_display_keeps_its_shape_and_the_camera_clear() {
        let mut saved = owner_settings();
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let screen = screen_of(&screens, MACBOOK);
        assert_eq!(screen.display.bar_preset, "monolith");
        assert_eq!(screen.display.layout, Layout::Capsules.name());
        let shape = screen.display.shape.as_ref().unwrap();
        let template = styles::default_style().bar(Edge::Top, &[]);
        assert_eq!(shape.side, "top");
        assert_eq!(shape.length, template.length);
        assert_eq!(
            (shape.thickness, shape.margin),
            (template.thickness, template.margin)
        );
        assert_eq!(shape.centre, ["workspaces"], "round the camera");
        assert_eq!(shape.start, styles::drawn(&["frontApp", "ai"]));
        assert!(screen.display.notch_width > 0.0);
        assert_eq!(screen.display.preset, styles::default_style().look());
        assert_eq!(
            screen.frame.height,
            f64::from(template.margin + template.thickness + template.gap) + layout::SHADOW_BELOW,
            "the theme's own row, as on a display without a notch"
        );

        saved.displays.get_mut(MACBOOK).unwrap().position = Some("bottom".into());
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let bottom = screen_of(&screens, MACBOOK);
        let shape = bottom.display.shape.as_ref().unwrap();
        assert_eq!(shape.side, "bottom");
        assert_eq!(bottom.display.layout, Layout::Bottom.name());
    }

    #[test]
    fn a_pill_from_a_file_wraps_the_camera_with_its_capsules_either_side() {
        let catalogue = file(
            "pill",
            vec![bar_presets::Bar {
                length: Length::Fit,
                centre: vec!["workspaces".into(), "clock".into(), "cpu".into()],
                ..bar_presets::Bar::default()
            }],
        );
        let mut saved = BarSettings::default();
        saved.theme.id = "pill".into();
        let screens = plan_in(
            vec![area("d", true, true)],
            982.0,
            &saved,
            &catalogue,
            false,
            |_, _, _| None,
        );
        let shape = screen_of(&screens, "d").display.shape.clone().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Fit));
        assert!(shape.centre.is_empty(), "nothing under the camera");
        assert_eq!(shape.start, ["workspaces"], "Workspaces left of the camera");
        assert_eq!(shape.end, ["clock", "cpu"], "the rest to its right");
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
        let plain = Shape::of(&bar, Side::Top, 0.0);
        assert_eq!(plain.thickness, 28);
        assert_eq!(plain.centre, ["clock"]);
        let notched = Shape::of(&bar, Side::Top, 32.0);
        assert_eq!(notched.thickness, 32);
        assert!(notched.centre.is_empty());
        assert_eq!(notched.end, ["clock", "cpu"]);
        let bottom = Shape::of(&bar, Side::Bottom, 32.0);
        assert_eq!(bottom, Shape::of(&bar, Side::Bottom, 0.0));
        let floating = bar_presets::Bar {
            length: Length::Floating,
            thickness: 36,
            margin: 8,
            ..bar.clone()
        };
        let card = Shape::of(&floating, Side::Top, 32.0);
        assert_eq!(
            (card.thickness, card.margin),
            (36, 8),
            "a floating bar keeps its size"
        );
        assert_eq!(card.end, ["clock", "cpu"]);
    }

    #[test]
    fn monolith_floats_its_bar_at_the_top_of_a_display_without_a_notch() {
        let saved = owner_settings();
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let hisense = screen_of(&screens, HISENSE);
        let shape = hisense.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Floating));
        assert_eq!((shape.thickness, shape.margin, shape.radius), (30, 4, 9));
        assert_eq!(shape.start, ["frontApp"]);
        assert_eq!(shape.centre, ["workspaces"]);
        assert_eq!(hisense.display.preset.cur, "pill");
        assert!(
            hisense.frame.height >= 4.0 + 30.0 + 8.0,
            "margin, thickness and gap"
        );
        assert!(!hisense.display.drawn_notch);
        assert_eq!(hisense.display.notch_height, 0.0);
    }

    fn drawn_notch(saved: &mut BarSettings, id: &str, position: &str, theme: &str) {
        let display = saved.displays.entry(id.into()).or_default();
        display.notch = NotchChoice::Notch;
        display.position = Some(position.into());
        saved.theme.id = theme.into();
    }

    #[test]
    fn a_drawn_notch_lays_the_top_bar_out_as_on_a_notched_macbook() {
        let mut saved = owner_settings();
        let plain = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        drawn_notch(&mut saved, HISENSE, "top", "monolith");
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let hisense = screen_of(&screens, HISENSE);
        let display = &hisense.display;
        assert!(display.drawn_notch);
        assert_eq!(
            (
                display.notch_width,
                display.notch_height,
                display.notch_offset
            ),
            (185.0, 32.0, 0.0),
            "a MacBook's notch, centred"
        );
        let macbook = screen_of(&screens, MACBOOK).display.shape.clone().unwrap();
        let shape = display.shape.clone().unwrap();
        assert_eq!(shape.start, macbook.start, "front app and AI at the left");
        assert_eq!(
            shape.centre,
            ["workspaces"],
            "the Workspaces sit either side of the notch"
        );
        assert_eq!(display.kind, "external", "the display rule does not change");
        assert_eq!(
            hisense.frame,
            screen_of(&plain, HISENSE).frame,
            "Monolith's row already clears the notch"
        );
        assert!(
            screens
                .iter()
                .all(|screen| screen.display.layout != Layout::NotchTab.name()),
            "a drawn notch never brings a Workspace tab"
        );
        let json = serde_json::to_value(display).unwrap();
        assert_eq!(json["drawnNotch"], true);
        let macbook_json = serde_json::to_value(&screen_of(&screens, MACBOOK).display).unwrap();
        assert!(macbook_json.get("drawnNotch").is_none());
    }

    #[test]
    fn dynamic_capsule_wraps_the_camera_in_ears_a_little_deeper_than_it() {
        let mut saved = owner_settings();
        saved.theme.id = "capsule".into();
        for id in [MACBOOK, HISENSE] {
            let display = saved.displays.entry(id.into()).or_default();
            display.position = Some("top".into());
        }
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let macbook = screen_of(&screens, MACBOOK);
        let shape = macbook.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Fit));
        assert_eq!(
            (shape.margin, shape.thickness),
            (0, 38),
            "flush with the top edge, 6 pt below the camera"
        );
        assert_eq!(shape.centre, ["workspaces"], "round the camera");
        assert_eq!(macbook.display.preset.skin, "capsule");
        assert_eq!(
            macbook.frame.height,
            f64::from(38 + shape_gap()) + layout::SHADOW_BELOW,
            "windows start just below the ears"
        );
        let hisense = screen_of(&screens, HISENSE);
        let shape = hisense.display.shape.as_ref().unwrap();
        assert_eq!((shape.margin, shape.thickness, shape.radius), (8, 34, 17));
        assert_eq!(shape.centre, ["workspaces"]);
    }

    #[test]
    fn halo_stays_deep_enough_for_its_icons_beside_a_shallow_camera() {
        let depth = |theme: &str, camera: f64| {
            let template = crate::bar::styles::get(theme)
                .unwrap()
                .template(bar_presets::Edge::Top);
            let bar = at_camera(&template, Side::Top, camera);
            (bar.margin, bar.thickness)
        };
        assert_eq!(depth("halo", 22.0), (0, 30), "1168 pt wide");
        assert_eq!(depth("halo", 28.0), (0, 30), "1496 pt wide");
        assert_eq!(depth("halo", 32.0), (0, 32), "1728 pt wide");
        assert_eq!(depth("halo", 37.5), (0, 38), "2056 pt wide");
        assert_eq!(
            depth("capsule", 22.0),
            (0, 28),
            "its ears are their own depth"
        );
    }

    #[test]
    fn halo_hangs_from_the_camera_with_its_workspaces_either_side_and_floats_elsewhere() {
        let mut saved = owner_settings();
        saved.theme.id = "halo".into();
        for id in [MACBOOK, HISENSE] {
            let display = saved.displays.entry(id.into()).or_default();
            display.position = Some("top".into());
        }
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let macbook = screen_of(&screens, MACBOOK);
        let shape = macbook.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Fit));
        assert_eq!(
            (shape.margin, shape.thickness),
            (0, 32),
            "flush with the top edge, as tall as the camera"
        );
        assert_eq!(
            shape.centre,
            ["workspaces"],
            "the bar splits the Workspaces round the camera"
        );
        assert_eq!(shape.end.first().map(String::as_str), Some("cpu"));
        assert_eq!(macbook.display.preset.skin, "halo");
        assert_eq!(
            macbook.frame.height,
            f64::from(32 + shape_gap()) + layout::SHADOW_BELOW,
            "windows start just below the housing"
        );

        let hisense = screen_of(&screens, HISENSE);
        let shape = hisense.display.shape.as_ref().unwrap();
        assert_eq!(
            (shape.margin, shape.thickness, shape.radius),
            (8, 34, 17),
            "a floating island away from a camera"
        );
        assert_eq!(shape.centre, ["workspaces"]);
        assert_eq!(shape.align, bar_presets::Align::Centre);

        drawn_notch(&mut saved, HISENSE, "top", "halo");
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let drawn = screen_of(&screens, HISENSE);
        assert!(drawn.display.drawn_notch);
        let shape = drawn.display.shape.as_ref().unwrap();
        assert_eq!(
            (shape.margin, shape.thickness),
            (0, 32),
            "a drawn notch's housing, as on the MacBook"
        );
        assert_eq!(shape.centre, ["workspaces"]);

        for position in ["bottom", "left"] {
            saved.displays.get_mut(MACBOOK).unwrap().position = Some(position.into());
            let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
            let shape = screen_of(&screens, MACBOOK).display.shape.clone().unwrap();
            assert_eq!(
                shape.margin, 8,
                "{position}: only the top hangs from the camera"
            );
            assert_eq!(shape.centre, ["workspaces"], "{position}");
        }
    }

    #[test]
    fn overdrive_runs_past_the_camera_with_the_front_app_just_left_of_it() {
        let mut saved = owner_settings();
        saved.theme.id = "overdrive".into();
        for id in [MACBOOK, HISENSE] {
            let display = saved.displays.entry(id.into()).or_default();
            display.position = Some("top".into());
        }
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let macbook = screen_of(&screens, MACBOOK);
        let shape = macbook.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Full));
        assert_eq!(
            (shape.margin, shape.radius, shape.thickness),
            (0, 0, 32),
            "one solid band as tall as the camera"
        );
        assert_eq!(shape.start.first().map(String::as_str), Some("workspaces"));
        assert_eq!(shape.centre, ["frontApp"], "next to the camera");
        assert_eq!(shape.end.first().map(String::as_str), Some("cpu"));

        let hisense = screen_of(&screens, HISENSE);
        let shape = hisense.display.shape.as_ref().unwrap();
        assert_eq!((shape.margin, shape.radius, shape.thickness), (0, 0, 30));
        assert_eq!(shape.centre, ["frontApp"], "the middle away from a camera");
        assert_eq!(shape.start.first().map(String::as_str), Some("workspaces"));
    }

    #[test]
    fn orchid_keeps_its_islands_either_side_of_the_camera_and_the_clock_in_the_middle_elsewhere() {
        let mut saved = owner_settings();
        saved.theme.id = "orchid".into();
        for id in [MACBOOK, HISENSE] {
            let display = saved.displays.entry(id.into()).or_default();
            display.position = Some("top".into());
        }
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let macbook = screen_of(&screens, MACBOOK);
        let shape = macbook.display.shape.as_ref().unwrap();
        assert_eq!((shape.side, shape.length), ("top", Length::Islands));
        assert_eq!(
            (shape.margin, shape.thickness, shape.radius),
            (4, 30, 15),
            "slimmer islands, level with the camera"
        );
        assert_eq!(
            shape.centre,
            ["workspaces"],
            "the bar splits the Workspaces round the camera"
        );
        assert_eq!(shape.start.first().map(String::as_str), Some("frontApp"));
        assert_eq!(
            shape.end.first().map(String::as_str),
            Some("clock"),
            "the clock leads the readings beside the camera"
        );
        assert_eq!(
            macbook.frame.height,
            f64::from(4 + 30 + shape_gap()) + layout::SHADOW_BELOW,
        );

        let hisense = screen_of(&screens, HISENSE);
        let shape = hisense.display.shape.as_ref().unwrap();
        assert_eq!((shape.margin, shape.thickness, shape.radius), (10, 34, 17));
        assert_eq!(shape.start[..2], ["workspaces", "frontApp"]);
        assert_eq!(shape.centre, ["clock"]);
        assert_eq!(shape.end.first().map(String::as_str), Some("cpu"));

        drawn_notch(&mut saved, HISENSE, "top", "orchid");
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let drawn = screen_of(&screens, HISENSE);
        assert!(drawn.display.drawn_notch);
        let shape = drawn.display.shape.as_ref().unwrap();
        assert_eq!((shape.margin, shape.thickness, shape.radius), (4, 30, 15));

        for (position, sizes) in [("bottom", (10, 34, 17)), ("left", (10, 46, 18))] {
            saved.displays.get_mut(MACBOOK).unwrap().position = Some(position.into());
            let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
            let shape = screen_of(&screens, MACBOOK).display.shape.clone().unwrap();
            assert_eq!(
                (shape.margin, shape.thickness, shape.radius),
                sizes,
                "{position}"
            );
            assert_eq!(shape.centre, ["clock"], "{position}");
        }
    }

    fn shape_gap() -> u32 {
        bar_presets::Bar::default().gap
    }

    #[test]
    fn a_drawn_notch_shows_only_at_the_top_and_never_on_a_real_notch() {
        for (id, position, preset) in [
            (HISENSE, "bottom", "monolith"),
            (HISENSE, "left", "ember"),
            (MACBOOK, "top", "monolith"),
        ] {
            let mut saved = owner_settings();
            drawn_notch(&mut saved, id, position, preset);
            let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
            let display = &screen_of(&screens, id).display;
            assert!(!display.drawn_notch, "{id} {position}");
        }
        let mut saved = owner_settings();
        drawn_notch(&mut saved, HISENSE, "top", "ember");
        let screens = plan(owner_desk(), 982.0, &saved, true, |_, _, _| None);
        let ember = screen_of(&screens, HISENSE);
        assert!(ember.display.drawn_notch);
        let shape = ember.display.shape.as_ref().unwrap();
        assert_eq!(
            shape.thickness, 32,
            "Ember's strip grows to the notch's height, as on the MacBook"
        );
        assert_eq!(ember.frame.height, 32.0);
    }

    #[test]
    fn a_real_notch_turned_off_lays_the_bar_out_as_on_a_plain_display_and_keeps_windows_clear() {
        let under_the_camera = 32;
        let macbook = |theme: &str, position: &str, notch: NotchChoice, camera: bool| {
            let mut saved = owner_settings();
            saved.theme.id = theme.into();
            let choice = saved.displays.get_mut(MACBOOK).unwrap();
            choice.notch = notch;
            choice.position = Some(position.into());
            let desk = vec![DisplayArea {
                id: MACBOOK.into(),
                built_in: true,
                ..area(MACBOOK, camera, true)
            }];
            plan(desk, 982.0, &saved, true, |_, _, _| None)
        };
        for (theme, position) in [
            ("monolith", "top"),
            ("ember", "top"),
            ("monolith", "left"),
            ("ember", "right"),
            ("monolith", "bottom"),
        ] {
            let off = macbook(theme, position, NotchChoice::None, true);
            let plain = macbook(theme, position, NotchChoice::Automatic, false);
            assert_eq!(
                off.len(),
                plain.len(),
                "{theme} {position}: no Workspace tab"
            );
            let (off, plain) = (&off[0], &plain[0]);
            assert_eq!(off.frame, plain.frame, "{theme} {position}");
            assert_eq!(off.display.shape, plain.display.shape, "{theme} {position}");
            assert_eq!(
                (off.display.notch_width, off.display.notch_height),
                (0.0, 0.0)
            );
            assert_eq!(
                off.display.kind, "notched",
                "the display stays a notched one"
            );
            if position == "bottom" {
                assert_eq!(off.reservation, plain.reservation);
            } else {
                let kept = off.reservation.top.unwrap();
                assert!(kept >= under_the_camera, "{theme} {position}: {kept}");
                assert!(kept >= plain.reservation.top.unwrap_or(0));
                assert_eq!(off.reservation.left, plain.reservation.left);
                assert_eq!(off.reservation.right, plain.reservation.right);
            }
        }
        let ember = macbook("ember", "top", NotchChoice::None, true);
        assert_eq!(ember[0].frame.height, 28.0, "as tall as on a plain display");
        assert_eq!(ember[0].reservation.top, Some(under_the_camera));
    }

    #[test]
    fn asking_for_a_notch_on_a_real_one_uses_its_real_size() {
        let mut saved = owner_settings();
        let automatic = plan_for(owner_desk(), &saved);
        saved.displays.get_mut(MACBOOK).unwrap().notch = NotchChoice::Notch;
        let asked = plan_for(owner_desk(), &saved);
        let (before, after) = (screen_of(&automatic, MACBOOK), screen_of(&asked, MACBOOK));
        assert_eq!(before.display, after.display);
        assert_eq!(before.frame, after.frame);
        assert_eq!(before.reservation, after.reservation);
    }

    #[test]
    fn monolith_away_from_the_top_of_a_notched_display_keeps_a_workspace_tab_round_the_camera() {
        let areas: Vec<_> = owner_desk().into_iter().take(2).collect();
        for (theme, position, display, tab) in [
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
            chosen.position = Some(position.into());
            saved.theme.id = theme.into();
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
                "{theme} {position} on {display}"
            );
            for tab in tabs {
                assert_eq!(tab.display.shape, None, "the tab is drawn as Nimble's");
                assert_eq!(tab.display.preset.skin, "monolith");
            }
        }
    }

    fn move_capsules(saved: &mut BarSettings, id: &str, moves: &[(&str, styles::Zone)]) {
        let list = &mut saved.displays.entry(id.into()).or_default().widgets;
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

    #[test]
    fn a_moved_capsule_lands_in_its_new_zone_in_every_theme_and_position() {
        use styles::Zone::{Centre, End, Start};
        for (theme, position) in [
            ("monolith", "top"),
            ("monolith", "bottom"),
            ("monolith", "left"),
            ("ember", "top"),
            ("ember", "bottom"),
            ("ember", "right"),
        ] {
            let mut saved = owner_settings();
            let hisense = saved.displays.entry(HISENSE.into()).or_default();
            hisense.position = Some(position.into());
            saved.theme.id = theme.into();
            move_capsules(
                &mut saved,
                HISENSE,
                &[("clock", Start), ("workspaces", End), ("frontApp", Centre)],
            );
            let screens = plan_for(owner_desk(), &saved);
            let display = &screen_of(&screens, HISENSE).display;
            assert!(
                crate::bar::registry::shows_workspaces_panel(display),
                "{theme} at {position} draws the Workspaces itself, so it gets them"
            );
            let shape = display.shape.clone().unwrap();
            assert_eq!(
                shape.start.first().map(String::as_str),
                Some("clock"),
                "{theme}"
            );
            assert!(shape.end.contains(&"workspaces".into()), "{theme}");
            assert!(!shape.start.contains(&"workspaces".into()), "{theme}");
            assert_eq!(shape.centre, ["frontApp"], "{theme} at {position}");
        }
    }

    #[test]
    fn a_capsule_moved_to_the_centre_sits_at_the_notch_in_every_theme() {
        use styles::Zone::{Centre, Start};
        for style in styles::shipped() {
            let mut saved = owner_settings();
            saved.theme.id = style.id.into();
            for id in [MACBOOK, HISENSE] {
                saved.displays.entry(id.into()).or_default().position = Some("top".into());
                move_capsules(&mut saved, id, &[("clock", Centre), ("cpu", Start)]);
            }
            for (id, notch) in [
                (MACBOOK, NotchChoice::Automatic),
                (HISENSE, NotchChoice::Automatic),
                (HISENSE, NotchChoice::Notch),
            ] {
                saved.displays.get_mut(id).unwrap().notch = notch;
                let screens = plan_for(owner_desk(), &saved);
                let display = &screen_of(&screens, id).display;
                let shape = display.shape.clone().unwrap();
                let name = format!("{} on {id}, {notch:?}", style.id);
                assert!(shape.centre.contains(&"clock".into()), "{name}");
                assert!(!shape.end.contains(&"clock".into()), "{name}");
                assert!(shape.start.contains(&"cpu".into()), "{name}");
                let shown = [&shape.start, &shape.centre, &shape.end]
                    .iter()
                    .map(|zone| zone.len())
                    .sum::<usize>();
                assert_eq!(
                    shown,
                    display.widgets.iter().filter(|w| w.enabled).count(),
                    "{name} draws every capsule once"
                );
                if id == MACBOOK && !style.around_notch.is_empty() {
                    assert!(shape.centre.contains(&"workspaces".into()), "{name}");
                }
            }
        }
    }

    #[test]
    fn a_preset_file_at_the_camera_puts_a_moved_capsule_next_to_it_in_order() {
        let bar = bar_presets::Bar {
            start: vec!["workspaces".into()],
            centre: vec!["frontApp".into()],
            end: vec!["clock".into(), "cpu".into()],
            ..bar_presets::Bar::default()
        };
        let widget = |id: &str, zone| settings::WidgetSetting {
            id: id.into(),
            enabled: true,
            zone,
        };
        let widgets = [
            widget("clock", Some(styles::Zone::Centre)),
            widget("workspaces", None),
            widget("cpu", Some(styles::Zone::Centre)),
        ];
        let shape = |bars: &[bar_presets::Bar], around: &[&str]| {
            let bars = file_bars(bars, &widgets, around, true);
            Shape::of(&bars[0], Side::Top, 32.0)
        };
        let own = shape(std::slice::from_ref(&bar), &[]);
        assert_eq!(own.start, ["workspaces"]);
        assert_eq!(own.centre, ["clock", "cpu"]);
        assert_eq!(own.end, ["frontApp"], "the file's own middle leads the end");

        let themed = shape(std::slice::from_ref(&bar), &["workspaces"]);
        assert!(themed.start.is_empty());
        assert_eq!(themed.centre, ["clock", "workspaces", "cpu"]);

        let top = bar_presets::Bar {
            start: Vec::new(),
            ..bar.clone()
        };
        let bottom = bar_presets::Bar {
            edge: Edge::Bottom,
            start: vec!["workspaces".into()],
            ..bar_presets::Bar::default()
        };
        assert_eq!(
            shape(&[top, bottom], &["workspaces"]).centre,
            ["clock", "cpu"],
            "a later bar keeps its Workspaces"
        );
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
        saved.theme.id = "mine".into();
        saved.displays.insert(
            "d".into(),
            settings::DisplaySettings {
                widgets: vec![settings::WidgetSetting {
                    id: "clock".into(),
                    enabled: true,
                    zone: Some(styles::Zone::Start),
                }],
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
    fn each_theme_sizes_its_own_capsule_row() {
        let saved = owner_settings();
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        let template = styles::default_style().bar(Edge::Top, &[]);
        let hisense = &owner_desk()[1];
        let expected = layout::geometry_with_row(
            Layout::Capsules,
            hisense.full,
            hisense.visible,
            0.0,
            982.0,
            f64::from(template.margin + template.thickness + template.gap),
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
            "theme": { "id": "studio" },
            "displays": { "left": { "widgets": [
                { "id": "cpu", "enabled": false },
                { "id": "battery", "enabled": true }
            ] } }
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
        let reason = |catalogue: &Catalogue, theme: &str| {
            let mut saved = BarSettings::default();
            saved.theme.id = theme.into();
            choose(
                &saved,
                catalogue,
                &Default::default(),
                (false, 0.0),
                screen,
                &[],
                false,
            )
            .fallback
        };
        let none = Catalogue::default();
        assert_eq!(reason(&none, "ember"), None);
        assert_eq!(reason(&none, "monolith"), None);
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
        saved.theme.id = "two".into();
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
        assert_eq!(screens.len(), 6, "and every display draws the same theme");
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
    fn an_empty_bar_list_plans_one_shaped_top_bar() {
        let folder = tempfile::tempdir().unwrap();
        let presets = bar_presets::folder(folder.path());
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join("empty.toml"), "type = 'bar'\nbars = []").unwrap();
        let mut saved = top_bars();
        saved.theme.id = "empty".into();
        let bars = lone_bars(&saved, &bar_presets::load(folder.path()));
        assert_eq!(bars.len(), 1);
        let display = &bars[0].display;
        assert_eq!(display.bar_preset, "empty");
        assert_eq!(display.layout, Layout::Capsules.name());
        assert_eq!(
            display.shape,
            Some(Shape::of(&bar_presets::Bar::default(), Side::Top, 0.0))
        );
    }

    #[test]
    fn a_theme_file_with_a_top_and_a_bottom_bar_reserves_both_edges() {
        let mut saved = top_bars();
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
        saved.theme.id = "two-bars".into();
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
        let mut saved = BarSettings::default();
        saved.theme.id = "rails".into();
        let left = rect(office()[0].full);
        let right = rect(office()[1].full);
        let chosen = choose(
            &saved,
            &catalogue,
            &Default::default(),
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
        saved.theme.id = "two".into();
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
            position: Some("bottom".into()),
            ..Default::default()
        };
        let mut saved = BarSettings::default();
        saved.theme.id = "ember".into();
        let chosen = choose(
            &saved,
            &Catalogue::default(),
            &choice,
            (false, 0.0),
            screen,
            &[],
            false,
        );
        assert_eq!(chosen.layout, Layout::Bottom);
        assert_eq!(chosen.shape.side, "bottom");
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
        assert_eq!(kind(true, true), ("monolith".into(), "notched"));
        assert_eq!(kind(true, false), ("monolith".into(), "builtin"));
        assert_eq!(kind(false, false), ("monolith".into(), "external"));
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
        assert_eq!(screens[0].display.bar_preset, "monolith");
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

[displays.37D8832A-2D66-02CA-B9F7-8F30A301B230]
widgets = [{ enabled = true, id = "cpu" }, { enabled = true, id = "workspaces" }, { enabled = true, id = "frontApp" }, { enabled = true, id = "memory" }, { enabled = true, id = "ai" }, { enabled = true, id = "battery" }, { enabled = true, id = "volume" }, { enabled = true, id = "clock" }]
name = "Built-in Retina Display"

[displays.151BBE7A-68EF-486A-B31D-04D4DAAE1B2E]
name = "HISENSE"

[layoutNotice]
enabled = true
stayMs = 800
style = "all"
"#;
        toml::from_str(text).unwrap()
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

    #[test]
    fn the_owner_s_displays_draw_monolith_at_the_top() {
        let saved = owner_settings();
        assert!(saved.enabled, "the owner's file still turns the bar on");
        let areas = owner_desk();
        let screens = plan(areas.clone(), 982.0, &saved, true, |_, _, _| None);
        assert_eq!(
            screens.len(),
            3,
            "one window per display: no extras and no tabs"
        );
        let every = styles::drawn(&[
            "ai",
            "battery",
            "clock",
            "cpu",
            "frontApp",
            "memory",
            "volume",
            "workspaces",
        ]);
        let template = styles::default_style().bar(Edge::Top, &[]);
        for area in &areas {
            let screen = screens
                .iter()
                .find(|screen| screen.display.id == area.id)
                .unwrap();
            let display = &screen.display;
            assert_eq!(display.bar_preset, "monolith", "{}", area.name);
            assert_eq!(display.layout, Layout::Capsules.name(), "{}", area.name);
            assert_eq!(
                display.shape.as_ref().map(|shape| shape.side),
                Some("top"),
                "{}",
                area.name
            );
            assert_eq!(
                display.preset,
                styles::default_style().look(),
                "{}",
                area.name
            );
            assert_eq!(display.fallback, None, "{}", area.name);
            let row = layout::geometry_with_row(
                Layout::Capsules,
                area.full,
                area.visible,
                area.notch_height,
                982.0,
                f64::from(template.margin + template.thickness + template.gap),
            );
            assert_eq!(screen.frame, row.frame, "{}", area.name);
            assert_eq!(screen.reservation, row.reservation, "{}", area.name);
            let mut own = shown(screen);
            own.sort_unstable();
            assert_eq!(own, every, "{}", area.name);
        }
    }

    fn owner_desk_record(top_only: bool) -> Desk {
        Desk {
            areas: owner_desk(),
            desktop_top: 982.0,
            top_only,
        }
    }

    fn preview(
        desk: &Desk,
        saved: &BarSettings,
        catalogue: &Catalogue,
        ai_configured: bool,
        workspaces: &Workspaces,
        id: &str,
        theme: &str,
    ) -> Vec<Screen> {
        let mut saved = saved.clone();
        saved.theme.id = theme.into();
        as_shown(desk, &saved, catalogue, ai_configured, workspaces)
            .into_iter()
            .filter(|screen| screen.display.id == id)
            .collect()
    }

    #[test]
    fn hidden_percentages_reach_every_bar_and_every_theme_s_preview() {
        let desk = Desk {
            areas: owner_desk(),
            desktop_top: 982.0,
            top_only: false,
        };
        use serde_json::json;
        let all = json!(["cpu", "memory", "ai", "battery", "volume"]);
        for (theme, old, own, hidden) in [
            ("monolith", true, None, None),
            ("monolith", false, None, Some(all.clone())),
            ("ember", false, None, Some(all.clone())),
            ("halo", false, None, Some(all)),
            (
                "overdrive",
                true,
                Some(("cpu", false)),
                Some(json!(["cpu"])),
            ),
            (
                "monolith",
                false,
                Some(("battery", true)),
                Some(json!(["cpu", "memory", "ai", "volume"])),
            ),
        ] {
            let mut saved = owner_settings();
            saved.theme.id = theme.into();
            saved.show_percentages = old;
            if let Some((widget, shown)) = own {
                saved.widget_percentages.insert(widget.into(), shown);
            }
            let screens = as_shown(
                &desk,
                &saved,
                &Catalogue::default(),
                true,
                &Workspaces::default(),
            );
            assert!(screens.len() >= 3);
            for screen in screens {
                let sent = serde_json::to_value(&screen.display).unwrap();
                assert_eq!(sent.get("hiddenPercentages"), hidden.as_ref(), "{theme}");
            }
        }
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
        hisense.position = Some("bottom".into());
        saved.theme.id = "ember".into();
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
                            // Two themes may share a pill's size, as Halo and
                            // Dynamic Capsule do, and still draw it in their own skin.
                            (
                                bar.display.layout,
                                bar.display.shape.as_ref().map(|shape| {
                                    (shape.side, shape.length, shape.thickness, shape.finish)
                                }),
                                bar.display.preset.skin.clone(),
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
    fn a_preview_keeps_the_display_s_position_when_the_preset_offers_it() {
        let desk = owner_desk_record(false);
        let catalogue = file(
            "low",
            vec![bar_presets::Bar {
                edge: Edge::Bottom,
                ..bar_presets::Bar::default()
            }],
        );
        let mut saved = owner_settings();
        let hisense = saved.displays.entry(HISENSE.into()).or_default();
        hisense.position = Some("right".into());
        let workspaces = Workspaces::default();
        let ember = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "ember",
        );
        assert_eq!(ember[0].display.shape.as_ref().unwrap().side, "right");
        let low = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "low",
        );
        assert_eq!(
            low[0].display.shape.as_ref().unwrap().side,
            "bottom",
            "a file sets its own position"
        );
    }

    #[test]
    fn previews_on_a_top_only_desktop_match_what_the_bar_draws_there() {
        let desk = owner_desk_record(true);
        let mut saved = owner_settings();
        let hisense = saved.displays.entry(HISENSE.into()).or_default();
        hisense.position = Some("left".into());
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
        let ember = preview(
            &desk,
            &saved,
            &catalogue,
            false,
            &workspaces,
            HISENSE,
            "ember",
        );
        assert_eq!(ember.len(), 1, "no second window and no tab");
        assert_eq!(ember[0].display.layout, Layout::Full.name());
        assert!(
            ember[0]
                .display
                .fallback
                .as_deref()
                .unwrap()
                .contains("only at the top")
        );
        assert_eq!(real.len(), 1);
        assert_eq!(real[0].display.layout, Layout::Capsules.name());
        assert_eq!(real[0].display.bar_preset, "monolith");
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
    fn a_side_display_without_workspaces_gets_no_empty_workspace_tab() {
        let mut saved = BarSettings::default();
        saved.displays.insert(
            "side".into(),
            settings::DisplaySettings {
                position: Some("left".into()),
                ..settings::DisplaySettings::default()
            },
        );
        let areas = || vec![area("main", false, true), area("side", true, false)];
        let row = |display: &str| super::super::Workspace {
            name: "Code".into(),
            label: "Code".into(),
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

    fn the_owner_s_readings_on_the_hisense() -> BarSettings {
        let text = r#"
enabled = true

[displays.37D8832A-2D66-02CA-B9F7-8F30A301B230]
name = "Built-in Retina Display"
widgets = [{ enabled = true, id = "workspaces" }, { enabled = false, id = "cpu" }, { enabled = false, id = "battery" }, { enabled = true, id = "clock" }]

[displays.151BBE7A-68EF-486A-B31D-04D4DAAE1B2E]
name = "HISENSE"
widgets = [{ enabled = true, id = "workspaces" }, { enabled = true, id = "cpu" }, { enabled = true, id = "battery" }, { enabled = true, id = "clock" }]

[widgetDisplays]
cpu = "HISENSE"
battery = "HISENSE"
"#;
        toml::from_str(text).unwrap()
    }

    fn showing(screens: &[Screen], widget: &str) -> Vec<String> {
        screens
            .iter()
            .filter(|screen| shown(screen).iter().any(|id| id == widget))
            .map(|screen| screen.display.id.clone())
            .collect()
    }

    #[test]
    fn a_widget_kept_to_one_display_moves_to_the_main_display_while_that_display_is_unplugged() {
        let saved = the_owner_s_readings_on_the_hisense();
        let screens = plan(owner_desk(), 982.0, &saved, false, |_, _, _| None);
        assert_eq!(showing(&screens, "cpu"), [HISENSE]);
        assert_eq!(showing(&screens, "battery"), [HISENSE]);
        assert_eq!(
            showing(&screens, "clock").len(),
            3,
            "a widget kept to no display shows on every display"
        );

        let without_hisense: Vec<DisplayArea> = owner_desk()
            .into_iter()
            .filter(|area| area.id != HISENSE)
            .collect();
        let screens = plan(without_hisense, 982.0, &saved, false, |_, _, _| None);
        assert_eq!(showing(&screens, "cpu"), [MACBOOK]);
        assert_eq!(showing(&screens, "battery"), [MACBOOK]);
        assert_eq!(
            shown(screen_of(&screens, MACBOOK))
                .iter()
                .filter(|id| ["workspaces", "cpu", "battery", "clock"].contains(&id.as_str()))
                .collect::<Vec<_>>(),
            ["workspaces", "cpu", "battery", "clock"],
            "it takes the main display's own place for it"
        );
    }

    #[test]
    fn a_kept_widget_follows_its_display_by_name_and_the_main_display_when_none_is_marked() {
        let saved = the_owner_s_readings_on_the_hisense();
        let renamed: Vec<DisplayArea> = owner_desk()
            .into_iter()
            .map(|area| {
                if area.id == HISENSE {
                    DisplayArea {
                        id: "33C82488-6D1D-4C11-9DDC-686BBF39EF77".into(),
                        ..area
                    }
                } else {
                    area
                }
            })
            .collect();
        let screens = plan(renamed, 982.0, &saved, false, |_, _, _| None);
        assert_eq!(
            showing(&screens, "cpu"),
            ["33C82488-6D1D-4C11-9DDC-686BBF39EF77"],
            "the same HISENSE under a new ID"
        );

        let unmarked: Vec<DisplayArea> = owner_desk()
            .into_iter()
            .filter(|area| area.id != HISENSE)
            .map(|area| DisplayArea {
                primary: false,
                ..area
            })
            .collect();
        let first = unmarked[0].id.clone();
        let screens = plan(unmarked, 982.0, &saved, false, |_, _, _| None);
        assert_eq!(showing(&screens, "cpu"), [first]);
    }

    #[test]
    fn a_kept_widget_shows_on_its_own_display_even_where_a_theme_keeps_readings_to_the_main_one() {
        let catalogue = file(
            "quiet",
            vec![bar_presets::Bar {
                main_display_readings: true,
                centre: vec!["workspaces".into()],
                end: vec!["cpu".into(), "memory".into()],
                ..bar_presets::Bar::default()
            }],
        );
        let mut saved = the_owner_s_readings_on_the_hisense();
        saved.theme.id = "quiet".into();
        let screens = plan_in(owner_desk(), 982.0, &saved, &catalogue, false, |_, _, _| {
            None
        });
        assert_eq!(showing(&screens, "cpu"), [HISENSE]);
        assert_eq!(showing(&screens, "memory"), [MACBOOK]);
        let drawn = |id| screen_of(&screens, id).display.shape.clone().unwrap().end;
        assert!(drawn(HISENSE).contains(&"cpu".to_owned()));
        assert!(!drawn(MACBOOK).contains(&"cpu".to_owned()));
    }
}
