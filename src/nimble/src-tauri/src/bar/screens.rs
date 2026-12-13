//! Turns the displays a backend reports into the bars to show: each bar's
//! layout, frame, reserved space and widgets. The backend only measures its
//! displays; everything else here is shared and tested on every system.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use super::bar_presets::{self, Catalogue, DisplayKind, Length};
use super::geometry::{self, Side};
use super::layout::{self, Frame, Geometry, Layout, Reservation};
use super::preset::Preset;
use super::registry::has_workspace_tab;
use super::settings::{self, BarSettings};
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
    let preset = saved.active_preset();
    let catalogue = bar_presets::current();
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
                &catalogue,
                &choice,
                (built_in, notch_height > 0.0),
                rect(full),
                &others,
            );
            let chosen = if primary {
                chosen
            } else {
                chosen.away_from_main()
            }
            .keeping(&choice);
            let capsule_row = preset.capsule_row(notch_height > 0.0).ceil();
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
            let own_capsules = chosen.shape.is_some();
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
                widgets: settings::with_ai_default(
                    match chosen.first_capsules {
                        // A preset bar shows its own capsules; a layout saved
                        // before presets keeps the display's own list.
                        Some(own) if choice.widgets.is_empty() || own_capsules => own,
                        _ => choice.widgets,
                    },
                    ai_configured,
                ),
                preset: chosen.style.unwrap_or_else(|| preset.clone()),
                bar_preset: chosen.id,
                fallback: chosen.fallback,
                primary,
                window_sides,
                area: [full.x, full.y, full.width, full.height],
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
                preset.capsule_row(notch_height > 0.0).ceil(),
            );
            Screen {
                display: Display {
                    layout: Layout::NotchTab.name(),
                    wing_limit: None,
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
    /// A custom preset's own glass, type and motion.
    pub style: Option<Preset>,
    pub fallback: Option<String>,
    /// A side bar's thickness, gap to windows and margin, from the preset.
    pub side_bar: Option<layout::Rail>,
    /// A full-length top bar's thickness from the preset, in points.
    pub row: Option<f64>,
    /// A floating, islands or fit bar's row: margin, thickness and gap.
    pub capsule_row: Option<f64>,
    /// How the bar window draws the first bar from the preset.
    pub shape: Option<Shape>,
    /// The first bar's own capsules, when the preset has more than one bar
    /// so each shows only its own.
    pub first_capsules: Option<Vec<settings::WidgetSetting>>,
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

    /// This choice for a display that has not saved a preset yet: the
    /// readings it hid before presets stay hidden on its preset bars.
    pub fn keeping(self, choice: &settings::DisplaySettings) -> Self {
        if choice.preset.is_some() || choice.widgets.is_empty() {
            return self;
        }
        let hidden: Vec<String> = choice
            .widgets
            .iter()
            .filter(|widget| !widget.enabled)
            .map(|widget| window_id(&widget.id).to_owned())
            .collect();
        if hidden.is_empty() {
            return self;
        }
        self.without(|id| hidden.contains(id))
    }

    fn without(mut self, reading: impl Fn(&String) -> bool + Copy) -> Self {
        let hide = |widgets: &mut Vec<settings::WidgetSetting>| {
            for widget in widgets.iter_mut().filter(|widget| reading(&widget.id)) {
                widget.enabled = false;
            }
        };
        if let Some(widgets) = self.first_capsules.as_mut() {
            hide(widgets);
        }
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
    /// The shape of `bar` on `side`, or `None` when the bar keeps a layout
    /// of its own: the notch sleeve on a notched display.
    fn of(bar: &bar_presets::Bar, side: Side, notched: bool) -> Option<Self> {
        if notched && side == Side::Top {
            // A notched display keeps its notch sleeve at the top.
            return None;
        }
        let ids = |zone: &[String]| zone.iter().map(|id| window_id(id).to_owned()).collect();
        Some(Self {
            side: match side {
                Side::Top => "top",
                Side::Bottom => "bottom",
                Side::Left => "left",
                Side::Right => "right",
            },
            length: bar.length,
            thickness: bar.thickness,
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
            start: ids(&bar.start),
            centre: ids(&bar.centre),
            end: ids(&bar.end),
        })
    }

    fn drop_readings(&mut self, reading: impl Fn(&String) -> bool) {
        for zone in [&mut self.start, &mut self.centre, &mut self.end] {
            zone.retain(|id| !reading(id));
        }
    }
}

/// A built-in preset's look: the shared glass with the tint the design gives
/// it. The rails are near-opaque, and Strip and Frame are solid.
fn built_in_look(id: &str, mut look: Preset) -> Preset {
    let tint = match id {
        "outer-rail" | "left-rail" | "right-rail" | "floating-rail" => 96,
        "strip" | "frame" => 100,
        _ => return look,
    };
    look.tint = look.tint.max(tint);
    look
}

/// A preset capsule's ID as the bar window knows it.
fn window_id(id: &str) -> &str {
    match id {
        "aiUsage" => "ai",
        other => other,
    }
}

fn rect(frame: Frame) -> Rect {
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

/// How a display shows its preset: the first bar's layout, as `place` picks
/// it, and a window for each further bar. A display with a layout saved
/// before presets keeps it until it chooses a preset.
pub(super) fn choose(
    saved: &BarSettings,
    catalogue: &Catalogue,
    choice: &settings::DisplaySettings,
    (built_in, notched): (bool, bool),
    screen: Rect,
    others: &[Rect],
) -> Chosen {
    let kind = if notched {
        DisplayKind::NotchedBuiltIn
    } else if built_in {
        DisplayKind::BuiltIn
    } else {
        DisplayKind::External
    };
    let size = (f64::from(screen.width), f64::from(screen.height));
    let rule_kind =
        if kind != DisplayKind::NotchedBuiltIn && bar_presets::is_ultrawide(size.0, size.1) {
            "ultrawide"
        } else {
            match kind {
                DisplayKind::NotchedBuiltIn => "notched",
                DisplayKind::BuiltIn => "builtin",
                DisplayKind::External => "external",
            }
        };
    let entry = saved.display_preset(catalogue, choice, kind, size);
    let style = Some(if entry.built_in {
        built_in_look(&entry.id, saved.active_preset())
    } else {
        entry.preset.style.clone()
    });
    let saved_layout = choice.preset.is_none() && Layout::parse(&choice.layout).is_some();
    let sides: Vec<Side> = entry
        .preset
        .bars
        .iter()
        .map(|bar| geometry::resolve_side(bar.edge, bar.fallback, screen, others))
        .collect();
    let unplaced = (!saved_layout)
        .then(|| geometry::unplaced_reason(&entry.preset.bars, &sides))
        .flatten();
    let beside = across(&entry.preset.bars, &sides, screen);
    let first = if saved_layout {
        Placed {
            layout: Layout::resolve(&choice.layout),
            side_bar: None,
            row: None,
            capsule_row: None,
        }
    } else {
        entry.preset.bars.first().map_or(Placed::capsules(), |bar| {
            place_beside(bar, sides[0], notched, beside)
        })
    };
    let layout = first.layout;
    if saved.top_only && (layout.is_rail() || layout == Layout::Bottom) {
        return Chosen {
            side_bar: None,
            row: None,
            capsule_row: None,
            shape: None,
            id: "floating-bar".into(),
            layout: Layout::Capsules,
            style,
            fallback: geometry::fallback_reason(
                &entry.preset.bars,
                geometry::Desktop {
                    any_edge: false,
                    name: "This desktop",
                },
            ),
            first_capsules: None,
            extras: Vec::new(),
            main_display_readings: false,
            kind: rule_kind,
        };
    }
    // Every bar after the first gets its own window, unless it lands on an
    // edge an earlier bar holds or the desktop draws only top bars.
    let extras: Vec<Extra> = if saved_layout || saved.top_only {
        Vec::new()
    } else {
        entry
            .preset
            .bars
            .iter()
            .zip(&sides)
            .enumerate()
            .skip(1)
            .filter(|(index, (_, side))| !sides[..*index].contains(side))
            .map(|(index, (bar, side))| {
                let placed = place_beside(bar, *side, notched, beside);
                Extra {
                    index,
                    placed,
                    capsules: capsules(bar),
                    shape: Shape::of(bar, *side, notched),
                }
            })
            .collect()
    };
    let first_bar = (!saved_layout).then(|| entry.preset.bars.first()).flatten();
    Chosen {
        id: entry.id.clone(),
        layout,
        style,
        fallback: unplaced,
        side_bar: first.side_bar,
        row: first.row,
        capsule_row: first.capsule_row,
        shape: first_bar.and_then(|bar| Shape::of(bar, sides[0], notched)),
        first_capsules: first_bar.map(capsules),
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

/// Every capsule the bar windows draw, so a bar shows exactly its own.
const CAPSULES: [&str; 8] = [
    "frontApp",
    "workspaces",
    "cpu",
    "memory",
    "ai",
    "battery",
    "volume",
    "clock",
];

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
            });
        }
    }
    for id in CAPSULES {
        if !shown.iter().any(|widget| widget.id == id) {
            shown.push(settings::WidgetSetting {
                id: id.into(),
                enabled: false,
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
fn place_beside(
    bar: &bar_presets::Bar,
    side: Side,
    notched: bool,
    (above, below): (f64, f64),
) -> Placed {
    let layout = match side {
        Side::Left => Layout::RailLeft,
        Side::Right => Layout::RailRight,
        Side::Bottom => Layout::Bottom,
        Side::Top if bar.length == Length::Full => Layout::Full,
        // Floating, Islands and Fit draw their own surfaces in a row as wide
        // as the display; a notched display keeps its notch sleeve.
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
    let own_row =
        (layout == Layout::Bottom || (layout == Layout::Capsules && !notched)) && row.is_none();
    let capsule_row = own_row.then(|| f64::from(bar.margin + bar.thickness + bar.gap));
    Placed {
        layout,
        side_bar,
        row,
        capsule_row,
    }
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

    /// Settings whose external displays show a top bar, as before presets.
    fn top_bars() -> BarSettings {
        let mut saved = BarSettings::default();
        saved.rules.external = "floating-bar".into();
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

    #[test]
    fn with_no_setup_two_displays_get_outer_rails_and_the_ultrawide_above_islands() {
        let screens = plan_for(office(), &BarSettings::default());
        let bars: Vec<_> = screens
            .iter()
            .filter(|screen| screen.display.layout != Layout::NotchTab.name())
            .map(|screen| {
                (
                    screen.display.id.as_str(),
                    screen.display.bar_preset.as_str(),
                    screen.display.layout,
                )
            })
            .collect();
        assert_eq!(
            bars,
            [
                ("left", "outer-rail", Layout::RailLeft.name()),
                ("right", "outer-rail", Layout::RailRight.name()),
                ("wide", "islands", Layout::Capsules.name()),
            ]
        );
        assert!(
            screens
                .iter()
                .all(|screen| screen.display.layout != Layout::NotchTab.name()),
            "a preset rail holds its own Workspace column, so no tab shows"
        );
        let shape = |id: &str| {
            screens
                .iter()
                .find(|s| s.display.id == id)
                .and_then(|s| s.display.shape.clone())
                .unwrap()
        };
        let wide = shape("wide");
        assert_eq!(wide.length, Length::Islands);
        assert_eq!(wide.start, ["workspaces", "frontApp"]);
        assert_eq!(wide.centre, ["clock"]);
        assert_eq!(wide.end, ["cpu", "memory", "ai", "volume"]);
        let right = shape("right");
        assert_eq!(right.side, "right");
        assert_eq!(
            (right.start.as_slice(), right.end.as_slice()),
            (&["workspaces".to_string()][..], &["clock".to_string()][..]),
            "Outer rail keeps readings to the main display"
        );
        assert_eq!(
            shape("left").end,
            ["cpu", "memory", "volume", "clock"],
            "the main display shows them"
        );
        assert_eq!(
            screens[0].display.preset.tint, 96,
            "a rail is near-opaque glass"
        );
        assert_eq!(
            screens
                .iter()
                .find(|s| s.display.id == "wide")
                .unwrap()
                .display
                .preset
                .tint,
            Preset::default().tint,
            "Islands keeps the shared glass"
        );
        let left = screens.iter().find(|s| s.display.id == "left").unwrap();
        assert_eq!(left.frame.width, 44.0, "Outer rail is 44 px");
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
        let screens = plan_for(areas, &BarSettings::default());
        let screen = |id: &str| screens.iter().find(|s| s.display.id == id).unwrap();
        let (west, east) = (screen("left"), screen("right"));
        assert_eq!(
            (west.display.layout, east.display.layout),
            (Layout::RailLeft.name(), Layout::RailRight.name())
        );
        assert_eq!(west.reservation.left, Some(52), "the west rail's room");
        assert_eq!(east.frame.x + east.frame.width, 2560.0, "on the east edge");
        // Reservations are desktop edges: the east rail keeps windows left
        // of 2560 - 44 - 8, though it is not the main display.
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
        let screens = plan_for(areas, &BarSettings::default());
        let east: Vec<_> = screens.iter().filter(|s| s.display.id == "EAST").collect();
        let rail = east
            .iter()
            .find(|s| s.display.layout == Layout::RailRight.name())
            .expect("a right rail");
        assert_eq!(rail.reservation.right, Some(2508));
        for other in east
            .iter()
            .filter(|s| s.display.layout != Layout::RailRight.name())
        {
            use crate::bar::registry::label_for;
            assert_ne!(label_for(&other.display), label_for(&rail.display));
        }
    }

    #[test]
    fn a_full_length_top_bar_is_as_thick_as_its_preset_says() {
        let saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": { "left": { "preset": "strip" }, "right": { "preset": "frame" } }
        }))
        .unwrap();
        let screens = plan_for(office(), &saved);
        let height = |id: &str| {
            let screen = screens.iter().find(|s| s.display.id == id).unwrap();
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
            (36.0, Some(982 - 1440 + 36)),
            "Frame is 36 px"
        );
    }

    #[test]
    fn a_display_preset_and_a_saved_layout_win_over_the_rules() {
        let mut saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": {
                "left": { "preset": "strip" },
                "right": { "layout": "capsules" }
            }
        }))
        .unwrap();
        let layouts = |saved: &BarSettings| {
            plan_for(office(), saved)
                .iter()
                .filter(|screen| screen.display.layout != Layout::NotchTab.name())
                .map(|screen| screen.display.layout)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            layouts(&saved),
            [
                Layout::Full.name(),
                Layout::Capsules.name(),
                Layout::Capsules.name()
            ]
        );
        saved.top_only = true;
        saved.displays.clear();
        let screens = plan_for(office(), &saved);
        assert_eq!(screens[0].display.layout, Layout::Capsules.name());
        assert_eq!(screens[0].display.bar_preset, "floating-bar");
        assert!(screens[0].display.fallback.is_some());
        assert_eq!(screens[2].display.fallback, None);
    }

    #[test]
    fn a_display_keeps_the_readings_it_hid_until_it_saves_a_preset() {
        let mut saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": {
                "left": { "widgets": [
                    { "id": "cpu", "enabled": false },
                    { "id": "clock", "enabled": true }
                ] }
            }
        }))
        .unwrap();
        let end = |saved: &BarSettings| {
            plan_for(office(), saved)
                .into_iter()
                .find(|s| s.display.id == "left")
                .and_then(|s| s.display.shape)
                .unwrap()
                .end
        };
        assert_eq!(end(&saved), ["memory", "volume", "clock"]);
        saved.displays.get_mut("left").unwrap().preset = Some("outer-rail".into());
        assert_eq!(
            end(&saved),
            ["cpu", "memory", "volume", "clock"],
            "once the display saves a preset, the preset decides"
        );
    }

    #[test]
    fn a_display_says_when_it_cannot_draw_a_bar_as_planned() {
        let catalogue = bar_presets::current();
        let screen = rect(office()[1].full);
        let reason = |preset: &str| {
            let choice = settings::DisplaySettings {
                preset: Some(preset.into()),
                ..Default::default()
            };
            choose(
                &BarSettings::default(),
                &catalogue,
                &choice,
                (false, false),
                screen,
                &[],
            )
            .fallback
        };
        assert_eq!(
            reason("bottom-bar"),
            None,
            "a bottom bar sits on the bottom"
        );
        assert_eq!(
            reason("top-and-bottom"),
            None,
            "both bars show, the dock as a pill as wide as its capsules"
        );
        assert_eq!(reason("strip"), None);
        assert_eq!(reason("islands"), None);
    }

    #[test]
    fn a_display_shows_each_of_its_presets_bars_in_its_own_window() {
        use crate::bar::registry::{PanelState, combine, label_for, reservations};
        let mut saved = top_bars();
        saved.displays.insert(
            "right".into(),
            settings::DisplaySettings {
                preset: Some("top-and-bottom".into()),
                ..Default::default()
            },
        );
        let screens = plan_for(office(), &saved);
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
        let shown = |screen: &Screen| -> Vec<String> {
            screen
                .display
                .widgets
                .iter()
                .filter(|widget| widget.enabled)
                .map(|widget| widget.id.clone())
                .collect()
        };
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
        assert_eq!(room.top, right[0].reservation.top, "the top bar's room");
        assert_eq!(
            room.bottom, right[1].reservation.bottom,
            "and the bottom bar's"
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

    #[test]
    fn a_second_bar_on_an_edge_the_first_holds_is_left_out() {
        let catalogue = bar_presets::current();
        let mut entry = catalogue.get("outer-rail").unwrap().clone();
        entry.preset.bars.push(bar_presets::Bar {
            edge: bar_presets::Edge::Left,
            ..bar_presets::Bar::default()
        });
        entry.id = "rails".into();
        let catalogue = Catalogue {
            presets: vec![entry],
            ..Catalogue::default()
        };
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
            (false, false),
            left,
            &[right],
        );
        assert_eq!(chosen.layout, Layout::RailLeft);
        assert!(chosen.extras.is_empty());
        assert!(chosen.fallback.unwrap().contains("same edge"));
    }

    #[test]
    fn a_desktop_that_draws_only_top_bars_shows_no_second_bar() {
        let mut saved = top_bars();
        saved.top_only = true;
        saved.rules.external = "top-and-bottom".into();
        let screens = plan_for(office(), &saved);
        assert!(screens.iter().all(|screen| screen.display.bar == 0));
    }

    #[test]
    fn a_bottom_bar_sits_on_the_bottom_edge_and_keeps_tiles_above_it() {
        let catalogue = bar_presets::current();
        let screen = rect(office()[1].full);
        let choice = settings::DisplaySettings {
            preset: Some("bottom-bar".into()),
            ..Default::default()
        };
        let chosen = choose(
            &BarSettings::default(),
            &catalogue,
            &choice,
            (false, false),
            screen,
            &[],
        );
        assert_eq!(chosen.layout, Layout::Bottom);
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
        let catalogue = bar_presets::current();
        let screen = rect(office()[0].full);
        let kind = |built_in, notched| {
            choose(
                &saved,
                &catalogue,
                &Default::default(),
                (built_in, notched),
                screen,
                &[],
            )
            .id
        };
        assert_eq!(kind(true, true), "notch");
        assert_eq!(kind(true, false), "floating-bar");
        assert_eq!(kind(false, false), "outer-rail");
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
        assert_eq!(screens[0].display.bar_preset, "floating-bar");
        assert_eq!(screens[0].display.layout, Layout::Capsules.name());
        assert_eq!(screens[0].reservation.left, None);
        let translated = DisplayArea {
            built_in: true,
            ..placed("mac", "Écran intégré", 0.0, 1920.0)
        };
        let screens = plan_for(vec![translated], &BarSettings::default());
        assert_eq!(screens[0].display.bar_preset, "floating-bar");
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
