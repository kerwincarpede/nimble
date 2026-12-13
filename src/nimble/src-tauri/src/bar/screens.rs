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
        .map(|area| {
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
            let layout = chosen.layout;
            let geometry = layout::geometry_with_row(
                layout,
                full,
                visible,
                notch_height,
                desktop_top,
                preset.capsule_row(notch_height > 0.0).ceil(),
            );
            let Geometry { frame, reservation } = match (chosen.side_bar, chosen.row) {
                (Some(rail), _) => layout::fit_rail(geometry, layout, visible, rail),
                (None, Some(row)) => {
                    layout::fit_full(geometry, full, notch_height, desktop_top, row)
                }
                (None, None) => geometry,
            };
            let wing_limit = (layout == Layout::CentreWing)
                .then(|| layout::centre_wing_limit(frame, visible, notch_offset));
            let window_sides = sides(&id, full.x, full.width);
            let display = Display {
                id,
                notch_width,
                notch_height,
                notch_offset,
                layout: layout.name(),
                wing_limit: wing_limit.map(|limit| limit.width),
                narrow: layout::is_narrow(full.width),
                widgets: settings::with_ai_default(choice.widgets, ai_configured),
                preset: chosen.style.unwrap_or_else(|| preset.clone()),
                bar_preset: chosen.id,
                fallback: chosen.fallback,
                primary,
                window_sides,
                area: [full.x, full.y, full.width, full.height],
            };
            Screen {
                display,
                name,
                full,
                frame,
                visible,
                wing_limit,
                reservation,
                full_screen,
            }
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

/// The layout that shows a preset's first bar on this display: a side bar is a
/// rail on that side, a full-length top bar is the full bar, Islands is the
/// centre wing, and the rest are capsules. A display with a layout saved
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
    let entry = saved.display_preset(catalogue, choice, kind, size);
    let style = (!entry.built_in).then(|| entry.preset.style.clone());
    let saved_layout = choice.preset.is_none() && Layout::parse(&choice.layout).is_some();
    let first = entry
        .preset
        .bars
        .first()
        .map(|bar| geometry::resolve_side(bar.edge, bar.fallback, screen, others));
    let unplaced = first
        .filter(|_| !saved_layout)
        .and_then(|side| geometry::unplaced_reason(&entry.preset.bars, side));
    let layout = if saved_layout {
        Layout::resolve(&choice.layout)
    } else {
        entry.preset.bars.first().map_or(Layout::Capsules, |bar| {
            match first.unwrap_or(Side::Top) {
                Side::Left => Layout::RailLeft,
                Side::Right => Layout::RailRight,
                Side::Bottom => Layout::Bottom,
                Side::Top if bar.length == Length::Full => Layout::Full,
                Side::Top if bar.length == Length::Islands && !notched => Layout::CentreWing,
                // One pill as wide as its capsules: the centre wing
                // measures its content and fits the window to it.
                Side::Top if bar.length == Length::Fit && !notched => Layout::CentreWing,
                _ => Layout::Capsules,
            }
        })
    };
    let side_bar = entry
        .preset
        .bars
        .first()
        .filter(|_| layout.is_rail() && !saved_layout)
        .map(|bar| layout::Rail {
            thickness: f64::from(bar.thickness),
            gap: f64::from(bar.gap),
            margin: if bar.length == Length::Full {
                0.0
            } else {
                f64::from(bar.margin)
            },
        });
    let row = entry
        .preset
        .bars
        .first()
        .filter(|bar| {
            !saved_layout
                && (layout == Layout::Full
                    || (layout == Layout::Bottom && bar.length == Length::Full))
        })
        .map(|bar| f64::from(bar.thickness));
    if saved.top_only && (layout.is_rail() || layout == Layout::Bottom) {
        return Chosen {
            side_bar: None,
            row: None,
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
        };
    }
    Chosen {
        id: entry.id.clone(),
        layout,
        style,
        fallback: unplaced,
        side_bar,
        row,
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
                ("wide", "islands", Layout::CentreWing.name()),
            ]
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
                Layout::CentreWing.name()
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
    fn a_display_says_when_it_shows_a_second_bar_as_one_bar() {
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
        assert!(reason("top-and-bottom").unwrap().contains("first bar"));
        assert_eq!(reason("strip"), None);
        assert_eq!(reason("islands"), None);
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
