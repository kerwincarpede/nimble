//! The bar window interface: what a system's bar backend supports and the
//! native window work it carries out. Bar commands and tiling read the
//! support report instead of checking the operating system.

use super::layout::{self, Frame, Reservation};
use crate::tiling::Rect;

/// What bar commands return on a system without a bar backend.
pub(crate) const UNSUPPORTED: &str = "The Workspace bar isn’t available on this desktop.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Support {
    /// This system has a backend that can show the bar.
    pub shows_bar: bool,
    /// The system itself keeps the bar's space clear of other windows, so
    /// tiling must not take that space a second time.
    pub reserves_space: bool,
    /// Bars can sit beside a camera housing at the top of the screen.
    pub notch: bool,
    /// The system has a menu bar the bar can sit over while it hides.
    pub menu_bar: bool,
}

impl Support {
    #[cfg_attr(
        any(target_os = "macos", target_os = "windows", target_os = "linux"),
        allow(dead_code)
    )]
    pub(crate) const NONE: Self = Self {
        shows_bar: false,
        reserves_space: false,
        notch: false,
        menu_bar: false,
    };
}

/// What a layer-shell desktop supports: the compositor keeps the bar's
/// space clear through its exclusive zone.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) const LAYER_SHELL: Support = Support {
    shows_bar: true,
    reserves_space: true,
    notch: false,
    menu_bar: false,
};

/// The backend for this build.
pub(crate) fn support() -> Support {
    #[cfg(target_os = "macos")]
    return Support {
        shows_bar: true,
        reserves_space: false,
        notch: true,
        menu_bar: true,
    };
    // Windows takes an app bar's strip out of the work area itself.
    #[cfg(target_os = "windows")]
    return Support {
        shows_bar: true,
        reserves_space: true,
        notch: false,
        menu_bar: false,
    };
    #[cfg(target_os = "linux")]
    return super::session::support();
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    Support::NONE
}

/// What the settings page reads: the backend's support and, when the bar
/// can't show, why.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    #[serde(flatten)]
    pub support: Support,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<&'static str>,
}

/// Linux has layer-shell but no bar window yet; this says so plainly.
pub(crate) const COMING: &str =
    "This desktop supports the bar, but Nimble can’t show it on Linux yet.";

/// Picks the reason the bar can't show, from layer-shell's availability.
pub(crate) fn reason(
    support: Support,
    layer_shell: Result<(), crate::layer_shell::Missing>,
) -> Option<&'static str> {
    if support.shows_bar {
        return None;
    }
    Some(match layer_shell {
        Err(crate::layer_shell::Missing::NotLinux) => UNSUPPORTED,
        Err(missing) => missing.reason(),
        Ok(()) => COMING,
    })
}

/// The support report with its reason, for the settings page.
pub(crate) fn report() -> Report {
    #[cfg(target_os = "linux")]
    if let Some(unavailable) = super::session::gnome_report() {
        return Report {
            support: support(),
            unavailable,
        };
    }
    let support = support();
    let layer_shell = if support.shows_bar {
        Ok(())
    } else {
        crate::layer_shell::available()
    };
    Report {
        support,
        unavailable: reason(support, layer_shell),
    }
}

/// The area left for tiled windows once the bar has taken its space.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn area_for_windows(
    visible: Rect,
    reservation: Option<&Reservation>,
    support: Support,
) -> Rect {
    match reservation {
        Some(reservation) if support.shows_bar && !support.reserves_space => {
            layout::reserve(visible, reservation)
        }
        _ => visible,
    }
}

/// One display as the backend measures it. Frames use the bottom-left
/// origin described in `super::placement`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DisplayArea {
    pub id: String,
    pub name: String,
    pub full: Frame,
    pub bar_area: Option<Frame>,
    pub visible: Frame,
    /// The height of the camera housing, or 0 without one.
    pub notch_height: f64,
    /// The widths of the menu bar areas left and right of the housing.
    pub notch_left: f64,
    pub notch_right: f64,
    pub primary: bool,
    pub full_screen: bool,
    /// Whether this is the computer's own screen, from a platform signal
    /// rather than the display's name, which can be translated.
    pub built_in: bool,
}

/// Where a bar window sits relative to the system's own menu bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) enum Level {
    /// Over the menu bar, while the system hides it until the pointer arrives.
    AboveMenuBar,
    /// Under the menu bar, so the system's menu bar can show.
    UnderMenuBar,
}

/// The native work a bar backend does for each bar window. Shared bar code
/// decides what each window should do; a backend only carries it out. The
/// macOS backend wraps AppKit panels, and tests use a fake. Systems without a
/// backend yet compile the interface without calling it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) trait BarWindows {
    type Window;

    /// The connected displays, primary first, and the primary display's
    /// height, which places every other display.
    fn displays(&mut self) -> (Vec<DisplayArea>, f64);

    /// Makes a window for `label` that never takes focus when shown.
    fn create(&mut self, label: &str) -> Option<Self::Window>;
    /// Shows the window at `frame`, moving it only when it is not already there.
    fn place(&mut self, window: &mut Self::Window, frame: Frame);
    fn hide(&mut self, window: &mut Self::Window);
    /// Closes the window for good. Returns false when it cannot be closed now.
    fn destroy(&mut self, window: &Self::Window) -> bool;
    /// Raises or lowers the window relative to the system's menu bar.
    fn set_level(&mut self, window: &Self::Window, level: Level);
    /// Gives the window the keyboard without activating the app behind it.
    /// Returns false when the window is gone.
    fn take_keyboard(&mut self, window: &Self::Window) -> bool;
    /// Starts or stops reporting pointer moves anywhere on screen, which
    /// hover panels and a hiding menu bar need.
    fn watch_pointer(&mut self, watch: bool);
    /// Watches for a click outside `label`'s window or another app
    /// activating, either of which hands the keyboard back.
    fn watch_click_away(&mut self, label: &str);
    /// Stops watching for `label`. Returns false when another bar holds it.
    fn stop_click_away(&mut self, label: &str) -> bool;
    /// Lets clicks pass through the window to what lies beneath it.
    fn set_click_through(&mut self, window: &Self::Window, through: bool);
}

#[cfg(any(test, target_os = "macos"))]
/// The level for a bar: above the menu bar while the system hides the menu
/// bar, except on the display where the pointer has asked for it, where the
/// bar and its notch tab step under together.
pub(super) fn level_for(label: &str, menu_bar_hides: bool, aside: Option<&str>) -> Level {
    if menu_bar_hides && !super::registry::steps_aside(label, aside) {
        Level::AboveMenuBar
    } else {
        Level::UnderMenuBar
    }
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn under_pointer<'a>(
    bars: impl IntoIterator<Item = (&'a str, Frame)>,
    pointer: (f64, f64),
    menu_bar_hides: bool,
    aside: Option<&str>,
) -> Option<(&'a str, (f64, f64))> {
    bars.into_iter()
        .filter(|(label, _)| !(menu_bar_hides && super::registry::steps_aside(label, aside)))
        .find_map(|(label, frame)| Some((label, layout::inside(frame, pointer)?)))
}

#[cfg(any(test, target_os = "macos"))]
/// Puts every window at the level it should have.
pub(super) fn apply_levels<'a, B: BarWindows>(
    backend: &mut B,
    windows: impl IntoIterator<Item = (&'a str, &'a B::Window)>,
    menu_bar_hides: bool,
    aside: Option<&str>,
) where
    B::Window: 'a,
{
    for (label, window) in windows {
        backend.set_level(window, level_for(label, menu_bar_hides, aside));
    }
}

#[cfg(any(test, target_os = "macos", target_os = "linux"))]
/// Shows a window at `frame`, or hides it when its bar is not shown.
pub(super) fn show_or_hide<B: BarWindows>(
    backend: &mut B,
    window: &mut B::Window,
    shown: bool,
    frame: Frame,
) {
    if shown {
        backend.place(window, frame);
    } else {
        backend.hide(window);
    }
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn hold_keyboard<B: BarWindows>(
    backend: &mut B,
    label: &str,
    window: &B::Window,
) -> bool {
    let held = backend.take_keyboard(window);
    if held {
        backend.watch_click_away(label);
    }
    held
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn pin_panel<B: BarWindows>(
    backend: &mut B,
    label: &str,
    window: Option<&B::Window>,
    open: bool,
) -> bool {
    window
        .filter(|_| open)
        .is_some_and(|window| hold_keyboard(backend, label, window))
}

#[cfg(test)]
pub(super) mod fake {
    use super::*;

    /// A bar backend that records what it was asked to do.
    #[derive(Default)]
    pub(in crate::bar) struct FakeWindows {
        pub calls: Vec<String>,
        pub displays: Vec<DisplayArea>,
        pub refuse_create: bool,
    }

    #[derive(Debug, PartialEq)]
    pub(in crate::bar) struct FakeWindow {
        pub label: String,
        pub frame: Option<Frame>,
        pub shown: bool,
    }

    impl BarWindows for FakeWindows {
        type Window = FakeWindow;

        fn displays(&mut self) -> (Vec<DisplayArea>, f64) {
            self.calls.push("displays".into());
            let top = self.displays.first().map_or(0.0, |area| area.full.height);
            (self.displays.clone(), top)
        }

        fn create(&mut self, label: &str) -> Option<FakeWindow> {
            self.calls.push(format!("create {label}"));
            (!self.refuse_create).then(|| FakeWindow {
                label: label.to_owned(),
                frame: None,
                shown: false,
            })
        }

        fn place(&mut self, window: &mut FakeWindow, frame: Frame) {
            self.calls.push(format!("place {}", window.label));
            window.frame = Some(frame);
            window.shown = true;
        }

        fn hide(&mut self, window: &mut FakeWindow) {
            self.calls.push(format!("hide {}", window.label));
            window.shown = false;
        }

        fn destroy(&mut self, window: &FakeWindow) -> bool {
            self.calls.push(format!("destroy {}", window.label));
            true
        }

        fn set_level(&mut self, window: &FakeWindow, level: Level) {
            self.calls.push(format!("level {} {level:?}", window.label));
        }

        fn take_keyboard(&mut self, window: &FakeWindow) -> bool {
            self.calls.push(format!("keyboard {}", window.label));
            true
        }

        fn watch_pointer(&mut self, watch: bool) {
            self.calls.push(format!("pointer {watch}"));
        }

        fn watch_click_away(&mut self, label: &str) {
            self.calls.push(format!("click-away {label}"));
        }

        fn stop_click_away(&mut self, label: &str) -> bool {
            self.calls.push(format!("stop click-away {label}"));
            true
        }

        fn set_click_through(&mut self, window: &FakeWindow, through: bool) {
            self.calls
                .push(format!("click-through {} {through}", window.label));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{FakeWindow, FakeWindows};
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0,
        y: 25,
        width: 1512,
        height: 957,
    };

    fn top(bottom: i32) -> Reservation {
        Reservation {
            top: Some(bottom),
            ..Reservation::default()
        }
    }

    #[test]
    fn tiling_leaves_room_for_a_bar_the_system_does_not_reserve() {
        let own = Support {
            shows_bar: true,
            reserves_space: false,
            ..Support::NONE
        };
        let area = area_for_windows(SCREEN, Some(&top(63)), own);
        assert_eq!(area.y, 63);
        assert_eq!(area.height, SCREEN.height - (63 - SCREEN.y));
        assert_eq!(area_for_windows(SCREEN, None, own), SCREEN);
    }

    #[test]
    fn space_the_system_already_reserves_is_not_taken_twice() {
        let system = Support {
            shows_bar: true,
            reserves_space: true,
            ..Support::NONE
        };
        assert_eq!(area_for_windows(SCREEN, Some(&top(63)), system), SCREEN);
    }

    #[test]
    fn without_a_bar_backend_tiling_keeps_the_whole_screen() {
        assert_eq!(
            area_for_windows(SCREEN, Some(&top(63)), Support::NONE),
            SCREEN
        );
    }

    #[test]
    fn macos_and_windows_always_show_the_bar_and_only_macos_leaves_its_space_to_tiling() {
        if cfg!(any(target_os = "macos", target_os = "windows")) {
            assert!(support().shows_bar);
        }
        if cfg!(target_os = "macos") {
            assert!(!support().reserves_space);
        } else {
            assert_eq!(support().reserves_space, support().shows_bar);
        }
        assert_eq!(support().notch, cfg!(target_os = "macos"));
        assert_eq!(support().menu_bar, cfg!(target_os = "macos"));
    }

    fn window(label: &str) -> FakeWindow {
        FakeWindow {
            label: label.into(),
            frame: None,
            shown: false,
        }
    }

    #[test]
    fn bars_sit_above_a_hiding_menu_bar_until_the_pointer_asks_for_it() {
        assert_eq!(level_for("bar-a", true, None), Level::AboveMenuBar);
        assert_eq!(level_for("bar-a", false, None), Level::UnderMenuBar);
        assert_eq!(level_for("bar-a", true, Some("bar-a")), Level::UnderMenuBar);
        assert_eq!(
            level_for("bar-a-tab", true, Some("bar-a")),
            Level::UnderMenuBar
        );
        assert_eq!(level_for("bar-b", true, Some("bar-a")), Level::AboveMenuBar);
    }

    #[test]
    fn every_window_gets_its_level_from_the_backend() {
        let mut backend = FakeWindows::default();
        let (a, tab, b) = (window("bar-a"), window("bar-a-tab"), window("bar-b"));
        apply_levels(
            &mut backend,
            [("bar-a", &a), ("bar-a-tab", &tab), ("bar-b", &b)],
            true,
            Some("bar-a"),
        );
        assert_eq!(
            backend.calls,
            [
                "level bar-a UnderMenuBar",
                "level bar-a-tab UnderMenuBar",
                "level bar-b AboveMenuBar",
            ]
        );
    }

    #[test]
    fn a_bar_behind_the_menu_bar_does_not_hear_the_pointer() {
        let frame = Frame {
            x: 0.0,
            y: 950.0,
            width: 1512.0,
            height: 32.0,
        };
        let under = |hides, aside| {
            under_pointer([("bar-a", frame)], (300.0, 970.0), hides, aside).map(|(label, _)| label)
        };
        assert_eq!(under(true, Some("bar-a")), None);
        assert_eq!(under(true, None), Some("bar-a"));
        assert_eq!(under(true, Some("bar-b")), Some("bar-a"));
        assert_eq!(under(false, Some("bar-a")), Some("bar-a"));
    }

    #[test]
    fn a_click_on_a_panel_opened_by_hover_gives_it_the_keyboard() {
        let mut backend = FakeWindows::default();
        let bar = window("bar-a");
        assert!(pin_panel(&mut backend, "bar-a", Some(&bar), true));
        assert_eq!(backend.calls, ["keyboard bar-a", "click-away bar-a"]);
    }

    #[test]
    fn a_click_that_arrives_after_the_panel_closed_leaves_the_keyboard_alone() {
        let mut backend = FakeWindows::default();
        let bar = window("bar-a");
        assert!(!pin_panel(&mut backend, "bar-a", Some(&bar), false));
        assert!(!pin_panel(&mut backend, "bar-a", None, true));
        assert!(backend.calls.is_empty());
    }

    #[test]
    fn a_shown_bar_is_placed_and_a_hidden_one_is_put_away() {
        let mut backend = FakeWindows::default();
        let mut bar = backend.create("bar-a").unwrap();
        let frame = Frame {
            x: 0.0,
            y: 950.0,
            width: 1512.0,
            height: layout::BAR_HEIGHT,
        };
        show_or_hide(&mut backend, &mut bar, true, frame);
        assert!(bar.shown);
        assert_eq!(bar.frame, Some(frame));
        show_or_hide(&mut backend, &mut bar, false, frame);
        assert!(!bar.shown);
        assert_eq!(backend.calls, ["create bar-a", "place bar-a", "hide bar-a"]);
    }

    #[test]
    fn a_backend_that_cannot_make_a_window_returns_none() {
        let mut backend = FakeWindows {
            refuse_create: true,
            ..FakeWindows::default()
        };
        assert!(backend.create("bar-a").is_none());
    }

    #[test]
    fn bar_commands_explain_when_this_system_has_no_bar() {
        assert_eq!(super::super::no_bar() == UNSUPPORTED, !support().shows_bar);
    }

    #[test]
    fn the_report_explains_a_missing_bar_and_says_nothing_when_it_shows() {
        use crate::layer_shell::Missing;
        let shown = Support {
            shows_bar: true,
            ..Support::NONE
        };
        assert_eq!(reason(shown, Err(Missing::Library)), None);
        assert_eq!(
            reason(Support::NONE, Err(Missing::NotLinux)),
            Some(UNSUPPORTED)
        );
        assert_eq!(
            reason(Support::NONE, Err(Missing::Protocol)),
            Some(Missing::Protocol.reason())
        );
        assert_eq!(reason(Support::NONE, Ok(())), Some(COMING));
        let json = serde_json::to_value(Report {
            support: Support::NONE,
            unavailable: Some(COMING),
        })
        .unwrap();
        assert_eq!(json["showsBar"], false);
        assert_eq!(json["unavailable"], COMING);
    }

    #[test]
    fn the_settings_page_reads_support_in_its_own_field_names() {
        let json = serde_json::to_value(Support {
            shows_bar: true,
            reserves_space: false,
            ..Support::NONE
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "showsBar": true,
                "reservesSpace": false,
                "notch": false,
                "menuBar": false
            })
        );
    }
}
