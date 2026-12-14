//! Where an open bar panel goes. Frames use a bottom-left origin with y
//! growing upward, as AppKit does; each backend converts to its own
//! coordinates at the window boundary.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use super::layout::{self, Frame, Layout};
use super::panels::{OpenPanel, PanelId};

pub(super) const PANEL_GAP: f64 = 6.0;

pub(super) const SHADOW_MARGIN: f64 = 24.0;

pub(super) const PANEL_EDGE: f64 = 10.0;

pub(super) const INITIAL_PANEL_HEIGHT: f64 = 640.0;

pub(super) fn detail_frame(
    closed: Frame,
    visible: Frame,
    layout: Layout,
    id: PanelId,
    session: u64,
    rows: usize,
    fit: Option<f64>,
) -> (Frame, OpenPanel) {
    fitted_frame(closed, visible, layout, id, session, rows, fit, false)
}

/// Like [`detail_frame`], but when `overview_fits` the Overview also takes
/// the height its page measured, as on Windows, where its cards can need
/// more room than the fixed height gives them. Elsewhere the Overview keeps
/// its fixed height and only grows past it, so a theme's taller Overview,
/// such as Ember's layout section, is never cut off.
#[allow(clippy::too_many_arguments)]
pub(super) fn fitted_frame(
    closed: Frame,
    visible: Frame,
    layout: Layout,
    id: PanelId,
    session: u64,
    rows: usize,
    fit: Option<f64>,
    overview_fits: bool,
) -> (Frame, OpenPanel) {
    let room = if layout == Layout::Capsules {
        layout::SHADOW_BELOW.min(closed.height)
    } else {
        0.0
    };
    let closed = Frame {
        y: closed.y + room,
        height: closed.height - room,
        ..closed
    };
    // A bottom bar's shadow room sits above its row.
    let closed = if layout == Layout::Bottom {
        Frame {
            height: closed.height - layout::SHADOW_BELOW.min(closed.height),
            ..closed
        }
    } else {
        closed
    };
    const OVERVIEW_CHROME: f64 = 64.0;
    const OVERVIEW_ROW: f64 = 208.0;
    const MAX_DISPLAY_ROWS: usize = 2;
    let top = closed.y + closed.height;
    let visible_right = visible.x + visible.width;
    let visible_top = visible.y + visible.height;
    let (max_width, desired_height): (f64, f64) = match id {
        PanelId::Overview => (
            720.0,
            OVERVIEW_CHROME + rows.clamp(1, MAX_DISPLAY_ROWS) as f64 * OVERVIEW_ROW,
        ),
        PanelId::Cpu => (380.0, INITIAL_PANEL_HEIGHT),
        PanelId::Memory => (380.0, INITIAL_PANEL_HEIGHT),
        PanelId::AiUsage => (400.0, INITIAL_PANEL_HEIGHT),
        PanelId::Battery => (340.0, INITIAL_PANEL_HEIGHT),
        PanelId::Volume => (320.0, INITIAL_PANEL_HEIGHT),
        PanelId::Clock => (312.0, INITIAL_PANEL_HEIGHT),
    };
    let desired_height = match (id, fit) {
        (_, None) => desired_height,
        (PanelId::Overview, Some(height)) if !overview_fits => desired_height.max(height),
        (_, Some(height)) => height.max(1.0),
    };
    let mut frame = closed;
    let (width, height, inset, last_start) = if layout.is_rail() {
        let available_width = if layout == Layout::RailLeft {
            visible_right - closed.x - closed.width
        } else {
            closed.x - visible.x
        };
        let width = (available_width - PANEL_GAP - SHADOW_MARGIN).clamp(0.0, max_width);
        let inset = (top - visible_top).max(0.0);
        let height = desired_height.min((closed.height - inset - SHADOW_MARGIN).max(0.0));
        frame.width += width + PANEL_GAP + SHADOW_MARGIN;
        if layout == Layout::RailRight {
            frame.x -= width + PANEL_GAP + SHADOW_MARGIN;
        }
        (width, height, inset, closed.height - height - SHADOW_MARGIN)
    } else if layout == Layout::Bottom {
        // The panel opens upward, above the row.
        let height = desired_height.min((visible_top - top - PANEL_GAP - SHADOW_MARGIN).max(0.0));
        let width = visible.width.min(closed.width).min(max_width);
        frame.height += height + PANEL_GAP + SHADOW_MARGIN;
        (
            width,
            height,
            (visible.x - frame.x).max(PANEL_EDGE),
            (visible_right - frame.x).min(frame.width - PANEL_EDGE) - width,
        )
    } else {
        let height =
            desired_height.min((closed.y - visible.y - PANEL_GAP - SHADOW_MARGIN).max(0.0));
        let centred = matches!(layout, Layout::CentreWing | Layout::NotchTab);
        let side = if centred { SHADOW_MARGIN } else { PANEL_EDGE };
        let width = if centred {
            let centre = closed.x + closed.width / 2.0;
            let room = 2.0 * (centre - visible.x).min(visible_right - centre);
            let width = max_width.min((room - 2.0 * side).max(0.0));
            frame.width = closed.width.max(width + 2.0 * side);
            frame.x = centre - frame.width / 2.0;
            width
        } else {
            visible.width.min(closed.width).min(max_width)
        };
        frame.y -= height + PANEL_GAP + SHADOW_MARGIN;
        frame.height += height + PANEL_GAP + SHADOW_MARGIN;
        (
            width,
            height,
            (visible.x - frame.x).max(side),
            (visible_right - frame.x).min(frame.width - side) - width,
        )
    };
    (
        frame,
        OpenPanel {
            id,
            session,
            width,
            height,
            inset,
            last_start,
            overview: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    fn rect(x: f64, y: f64) -> Frame {
        area(x, y, 1512.0, layout::BAR_HEIGHT)
    }

    #[test]
    fn a_bottom_bar_opens_its_panel_upward() {
        let visible = area(0.0, 0.0, 1920.0, 1080.0);
        let closed = area(0.0, 0.0, 1920.0, 44.0 + layout::SHADOW_BELOW);
        let (frame, panel) = detail_frame(
            closed,
            visible,
            Layout::Bottom,
            PanelId::Clock,
            1,
            1,
            Some(300.0),
        );
        assert_eq!(frame.y, 0.0, "it stays on the bottom edge");
        assert_eq!(frame.height, 44.0 + 300.0 + PANEL_GAP + SHADOW_MARGIN);
        assert_eq!(panel.height, 300.0);
    }

    #[test]
    fn the_overview_grows_to_its_measured_height_and_shrinks_only_where_it_fits() {
        let visible = area(0.0, 0.0, 1512.0, 900.0);
        let top = rect(0.0, 900.0);
        let measured = Some(500.0);
        let (_, taller) = detail_frame(
            top,
            visible,
            Layout::Full,
            PanelId::Overview,
            1,
            2,
            measured,
        );
        assert_eq!(
            taller.height, 500.0,
            "a taller Overview grows past the fixed height"
        );
        let (_, short) = detail_frame(
            top,
            visible,
            Layout::Full,
            PanelId::Overview,
            1,
            2,
            Some(300.0),
        );
        assert_eq!(
            short.height,
            64.0 + 2.0 * 208.0,
            "a shorter Overview keeps the fixed height"
        );
        let (_, shrunk) = fitted_frame(
            top,
            visible,
            Layout::Full,
            PanelId::Overview,
            1,
            2,
            Some(300.0),
            true,
        );
        assert_eq!(shrunk.height, 300.0, "Windows fits it either way");
        let (frame, grown) = fitted_frame(
            top,
            visible,
            Layout::Full,
            PanelId::Overview,
            1,
            2,
            measured,
            true,
        );
        assert_eq!(grown.height, 500.0);
        assert_eq!(
            frame.height,
            top.height + PANEL_GAP + grown.height + SHADOW_MARGIN
        );
    }

    #[test]
    fn a_taller_overview_grows_from_every_edge() {
        let visible = area(0.0, 0.0, 1512.0, 950.0);
        let bars = [
            (Layout::Full, rect(0.0, 950.0)),
            (
                Layout::Capsules,
                area(
                    0.0,
                    950.0 - layout::SHADOW_BELOW,
                    1512.0,
                    layout::BAR_HEIGHT + layout::SHADOW_BELOW,
                ),
            ),
            (
                Layout::Bottom,
                area(0.0, 0.0, 1512.0, layout::BAR_HEIGHT + layout::SHADOW_BELOW),
            ),
            (Layout::RailLeft, area(0.0, 0.0, 48.0, 950.0)),
            (Layout::RailRight, area(1464.0, 0.0, 48.0, 950.0)),
        ];
        for (layout, closed) in bars {
            let (_, fixed) = detail_frame(closed, visible, layout, PanelId::Overview, 1, 1, None);
            let measured = fixed.height + 120.0;
            let (_, grown) = detail_frame(
                closed,
                visible,
                layout,
                PanelId::Overview,
                1,
                1,
                Some(measured),
            );
            assert_eq!(grown.height, measured, "{layout:?}");
        }
    }

    #[test]
    fn detail_frames_grow_inward_and_keep_clear_of_the_dock() {
        let visible = area(80.0, 50.0, 1432.0, 900.0);
        let top = rect(0.0, 950.0);
        let (frame, panel) =
            detail_frame(top, visible, Layout::Full, PanelId::Overview, 1, 2, None);
        assert_eq!(frame.y + frame.height, 982.0);
        assert_eq!(
            frame.height,
            top.height + PANEL_GAP + panel.height + SHADOW_MARGIN
        );
        assert_eq!(frame.width, top.width);
        assert_eq!(panel.inset, 80.0);
        assert_eq!(panel.last_start, 1512.0 - PANEL_EDGE - panel.width);

        let capsules = area(
            0.0,
            950.0 - layout::SHADOW_BELOW,
            1512.0,
            32.0 + layout::SHADOW_BELOW,
        );
        let flush = area(0.0, 0.0, 1512.0, 982.0);
        let (frame, panel) = detail_frame(
            capsules,
            flush,
            Layout::Capsules,
            PanelId::AiUsage,
            1,
            0,
            None,
        );
        assert_eq!(frame.y + frame.height, 982.0);
        assert_eq!(
            frame.height,
            32.0 + PANEL_GAP + panel.height + SHADOW_MARGIN
        );
        assert_eq!(panel.width, 400.0);
        assert_eq!(panel.inset, PANEL_EDGE);
        assert_eq!(panel.last_start, 1512.0 - PANEL_EDGE - panel.width);

        let (_, fitted) = detail_frame(
            capsules,
            flush,
            Layout::Capsules,
            PanelId::Battery,
            1,
            0,
            Some(280.0),
        );
        assert_eq!(fitted.height, 280.0);
        let (_, tall) = detail_frame(
            capsules,
            flush,
            Layout::Capsules,
            PanelId::Battery,
            1,
            0,
            Some(5_000.0),
        );
        assert_eq!(tall.height, 950.0 - PANEL_GAP - SHADOW_MARGIN);
        let (_, overview) = detail_frame(
            capsules,
            flush,
            Layout::Capsules,
            PanelId::Overview,
            1,
            2,
            Some(90.0),
        );
        assert_ne!(overview.height, 90.0);

        let left = area(80.0, 50.0, 48.0, 932.0);
        let right = Frame { x: 1464.0, ..left };
        let (frame, panel) = detail_frame(
            left,
            visible,
            Layout::RailLeft,
            PanelId::Overview,
            1,
            2,
            None,
        );
        assert_eq!((frame.x, frame.y), (left.x, left.y));
        assert_eq!(
            frame.width,
            left.width + PANEL_GAP + panel.width + SHADOW_MARGIN
        );
        assert_eq!(panel.width, 720.0);
        assert_eq!(panel.inset, 32.0);
        assert_eq!(panel.last_start + panel.height + SHADOW_MARGIN, left.height);
        let (frame, panel) = detail_frame(
            right,
            visible,
            Layout::RailRight,
            PanelId::Overview,
            1,
            2,
            None,
        );
        assert_eq!(frame.x + frame.width, 1512.0);
        assert_eq!(frame.x, right.x - PANEL_GAP - panel.width - SHADOW_MARGIN);
        assert_eq!(frame.height, right.height);
    }

    #[test]
    fn a_notch_tab_panel_grows_around_the_tab_with_room_for_its_shadow() {
        let tab = area(486.0, 938.0, 540.0, 44.0);
        let visible = area(0.0, 50.0, 1512.0, 900.0);
        let (frame, panel) = detail_frame(
            tab,
            visible,
            Layout::NotchTab,
            PanelId::Overview,
            1,
            2,
            None,
        );
        assert_eq!(panel.width, 720.0);
        assert_eq!(frame.width, 720.0 + 2.0 * SHADOW_MARGIN);
        assert_eq!(frame.x + frame.width / 2.0, 756.0);
        assert_eq!(panel.inset, SHADOW_MARGIN);
    }

    #[test]
    fn a_centre_wing_panel_grows_around_the_same_centre_and_stops_at_the_dock() {
        let wing = area(400.0, 950.0, 200.0, 32.0);
        let visible = area(180.0, 520.0, 820.0, 430.0);
        let (frame, panel) = detail_frame(
            wing,
            visible,
            Layout::CentreWing,
            PanelId::Overview,
            1,
            2,
            None,
        );
        assert_eq!((frame.x, frame.y), (180.0, 520.0));
        assert_eq!((frame.width, frame.height), (640.0, 462.0));
        assert_eq!(panel.width, 640.0 - 2.0 * SHADOW_MARGIN);
        assert_eq!(panel.height, 430.0 - PANEL_GAP - SHADOW_MARGIN);
        assert_eq!(
            (panel.inset, panel.last_start),
            (SHADOW_MARGIN, SHADOW_MARGIN)
        );
    }

    #[test]
    fn two_display_rows_fit_when_the_screen_has_room_and_scroll_when_it_does_not() {
        let roomy = area(0.0, 50.0, 1512.0, 900.0);
        let short = area(0.0, 700.0, 1512.0, 250.0);
        for layout in [
            Layout::Capsules,
            Layout::Full,
            Layout::RailLeft,
            Layout::RailRight,
        ] {
            let closed = |visible: Frame| {
                if layout.is_rail() {
                    let x = if layout == Layout::RailLeft {
                        0.0
                    } else {
                        1464.0
                    };
                    area(x, visible.y, 48.0, 982.0 - visible.y)
                } else if layout == Layout::Capsules {
                    area(
                        0.0,
                        950.0 - layout::SHADOW_BELOW,
                        1512.0,
                        layout::BAR_HEIGHT + layout::SHADOW_BELOW,
                    )
                } else {
                    rect(0.0, 950.0)
                }
            };
            let (frame, one) =
                detail_frame(closed(roomy), roomy, layout, PanelId::Overview, 1, 1, None);
            let (expanded, two) =
                detail_frame(closed(roomy), roomy, layout, PanelId::Overview, 1, 2, None);
            let (_, many) =
                detail_frame(closed(roomy), roomy, layout, PanelId::Overview, 1, 8, None);
            let (limited, constrained) =
                detail_frame(closed(short), short, layout, PanelId::Overview, 1, 2, None);
            assert_eq!(one.height, 272.0);
            assert_eq!(two.height, 480.0);
            assert_eq!(many.height, two.height);
            if layout.is_rail() {
                assert_eq!(constrained.height, 250.0 - SHADOW_MARGIN);
                assert_eq!(expanded.height, frame.height);
                assert_eq!(constrained.inset, 32.0);
                assert_eq!(constrained.last_start, constrained.inset);
            } else {
                assert_eq!(constrained.height, 250.0 - PANEL_GAP - SHADOW_MARGIN);
                assert_eq!(
                    expanded.height,
                    layout::BAR_HEIGHT + two.height + PANEL_GAP + SHADOW_MARGIN
                );
                assert_eq!(limited.y, short.y);
            }
        }
    }
}
