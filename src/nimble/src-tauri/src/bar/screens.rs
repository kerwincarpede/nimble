//! Turns the displays a backend reports into the bars to show: each bar's
//! layout, frame, reserved space and widgets. The backend only measures its
//! displays; everything else here is shared and tested on every system.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use super::layout::{self, Frame, Geometry, Layout, Reservation};
use super::registry::has_workspace_tab;
use super::settings::{self, BarSettings};
use super::window::{BarWindows, DisplayArea};
use super::{Display, WindowSides, Workspaces};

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
    let connected: Vec<_> = areas
        .iter()
        .map(|area| (area.id.clone(), area.name.clone(), false))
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
            let layout = Layout::resolve(&choice.layout);
            let Geometry { frame, reservation } = layout::geometry_with_row(
                layout,
                full,
                visible,
                notch_height,
                desktop_top,
                preset.capsule_row(notch_height > 0.0).ceil(),
            );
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
                preset: preset.clone(),
                primary,
                window_sides,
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
        }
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
        let screens = plan_for(vec![area("a", true, true), second], &BarSettings::default());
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
        let screens = bars(&mut backend, &BarSettings::default(), false, |_, _, _| None);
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
