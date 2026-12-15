use crate::tiling::Rect;

pub(super) const BAR_HEIGHT: f64 = 32.0;

#[cfg(test)]
pub(super) const CAPSULE_ROW: f64 = 44.0;

pub(super) const SHADOW_BELOW: f64 = 24.0;

pub(super) const BENCH_HEIGHT: f64 = 124.0;

pub(super) const BENCH_MIN_WIDTH: f64 = 468.0;

pub(super) const NOTCH_TAB_SIDE: f64 = 150.0;

pub(super) const NOTCH_TAB_CAMERA: f64 = 240.0;

pub(super) const RAIL_WIDTH: f64 = 48.0;
pub(super) const CAMERA_ROW: f64 = 32.0;
pub(super) const NARROW_BELOW: f64 = 1500.0;
const WING_MARGIN: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    Capsules,
    CentreWing,
    Full,
    RailLeft,
    RailRight,
    NotchTab,
    /// A capsule row along the bottom of the display, with its shadow room
    /// above it.
    Bottom,
}

impl Layout {
    pub(super) fn parse(name: &str) -> Option<Self> {
        match name {
            "capsules" | "wings" => Some(Self::Capsules),
            "centre-wing" => Some(Self::CentreWing),
            "full" => Some(Self::Full),
            "rail-left" => Some(Self::RailLeft),
            "rail-right" => Some(Self::RailRight),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }

    pub(super) fn from_name(name: &str) -> Option<Self> {
        Self::parse(name).or_else(|| (name == Self::NotchTab.name()).then_some(Self::NotchTab))
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Capsules => "capsules",
            Self::CentreWing => "centre-wing",
            Self::Full => "full",
            Self::RailLeft => "rail-left",
            Self::RailRight => "rail-right",
            Self::NotchTab => "notch-tab",
            Self::Bottom => "bottom",
        }
    }

    #[cfg(test)]
    pub(super) fn resolve(stored: &str) -> Self {
        Self::parse(stored).unwrap_or(Self::Capsules)
    }

    pub(super) fn is_rail(self) -> bool {
        matches!(self, Self::RailLeft | Self::RailRight)
    }
}

pub(super) fn is_narrow(width: f64) -> bool {
    width < NARROW_BELOW
}

pub(super) fn in_shadow_room(closed: Frame, margin: f64, pointer: (f64, f64)) -> bool {
    margin > 0.0
        && pointer.0 >= closed.x
        && pointer.0 < closed.x + closed.width
        && pointer.1 >= closed.y
        && pointer.1 < closed.y + margin
}

/// The most parts a page may report for one bar: three islands, with room.
const MOST_PARTS: usize = 8;

/// The parts a page reported, each `(left, right)` in points, checked so a
/// bad report never shapes a bar.
pub(super) fn checked_parts(parts: Vec<(f64, f64)>) -> Result<Vec<(f64, f64)>, String> {
    if parts.len() > MOST_PARTS {
        return Err("A bar has at most eight parts.".into());
    }
    if parts
        .iter()
        .any(|&(left, right)| !left.is_finite() || !right.is_finite() || right <= left)
    {
        return Err("Each part must have a width.".into());
    }
    Ok(parts)
}

/// Whether the pointer is over a resting bar's window but beside the parts
/// the page drew, so a click there should reach the window beneath. Each
/// part is a span along the bar in points: `(left, right)` from the window's
/// left edge on a top or bottom bar, or `(top, bottom)` from its top edge on
/// a side rail, a window taller than it is wide. Frames and the pointer use
/// AppKit's origin at the bottom left. With no parts the whole window takes
/// clicks.
pub(super) fn beside_parts(closed: Frame, parts: &[(f64, f64)], pointer: (f64, f64)) -> bool {
    let along = if closed.height > closed.width {
        closed.y + closed.height - pointer.1
    } else {
        pointer.0 - closed.x
    };
    !parts.is_empty()
        && contains(closed, pointer)
        && !parts
            .iter()
            .any(|&(start, end)| along >= start && along < end)
}

/// Where the pointer sits inside a window, in points from its top-left, or
/// `None` outside it. Frames and the pointer use AppKit's bottom-left origin.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn inside(frame: Frame, pointer: (f64, f64)) -> Option<(f64, f64)> {
    contains(frame, pointer).then_some((pointer.0 - frame.x, frame.y + frame.height - pointer.1))
}

pub(super) fn contains(frame: Frame, pointer: (f64, f64)) -> bool {
    pointer.0 >= frame.x
        && pointer.0 < frame.x + frame.width
        && pointer.1 >= frame.y
        && pointer.1 < frame.y + frame.height
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reservation {
    pub top: Option<i32>,
    pub left: Option<i32>,
    pub right: Option<i32>,
    /// Where a bottom bar's reserved row starts, from the desktop's top.
    pub bottom: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    pub frame: Frame,
    pub reservation: Reservation,
}

#[cfg(test)]
pub(super) fn geometry(
    layout: Layout,
    full: Frame,
    visible: Frame,
    notch_height: f64,
    desktop_top: f64,
) -> Geometry {
    geometry_with_row(
        layout,
        full,
        visible,
        notch_height,
        desktop_top,
        CAPSULE_ROW,
    )
}

pub(super) fn geometry_with_row(
    layout: Layout,
    full: Frame,
    visible: Frame,
    notch_height: f64,
    desktop_top: f64,
    capsule_row: f64,
) -> Geometry {
    let top = full.y + full.height;
    let below = |height: f64| (desktop_top - top + height).ceil() as i32;
    if layout.is_rail() {
        let x = if layout == Layout::RailLeft {
            visible.x
        } else {
            visible.x + visible.width - RAIL_WIDTH
        };
        return Geometry {
            frame: Frame {
                x,
                y: visible.y,
                width: RAIL_WIDTH,
                height: top - visible.y,
            },
            reservation: Reservation {
                top: (notch_height > 0.0).then(|| below(CAMERA_ROW.max(notch_height))),
                left: (layout == Layout::RailLeft).then(|| (x + RAIL_WIDTH).ceil() as i32),
                right: (layout == Layout::RailRight).then(|| x.floor() as i32),
                bottom: None,
            },
        };
    }
    if layout == Layout::NotchTab {
        let height = capsule_row.max(1.0).max(notch_height);
        let width = (2.0 * NOTCH_TAB_SIDE + NOTCH_TAB_CAMERA).min(full.width);
        return Geometry {
            frame: Frame {
                x: full.x + (full.width - width) / 2.0,
                y: top - height,
                width,
                height,
            },
            reservation: Reservation {
                top: (notch_height <= 0.0).then(|| below(height)),
                ..Reservation::default()
            },
        };
    }
    if layout == Layout::Bottom {
        let row = capsule_row.max(1.0);
        return Geometry {
            frame: Frame {
                x: full.x,
                y: visible.y,
                width: full.width,
                height: row + SHADOW_BELOW,
            },
            reservation: Reservation {
                bottom: Some((desktop_top - visible.y - row).floor() as i32),
                ..Reservation::default()
            },
        };
    }
    let row = if layout == Layout::Capsules {
        capsule_row.max(1.0)
    } else {
        BAR_HEIGHT
    };
    let height = row.max(notch_height);
    let margin = if layout == Layout::Capsules {
        SHADOW_BELOW
    } else {
        0.0
    };
    Geometry {
        frame: Frame {
            x: full.x,
            y: top - height - margin,
            width: full.width,
            height: height + margin,
        },
        reservation: Reservation {
            top: Some(below(height)),
            ..Reservation::default()
        },
    }
}

/// A rail `thickness` wide that keeps tiled windows `gap` further away, for a
/// side bar from a preset. A floating rail stands `margin` off its edge and
/// the display's top and bottom; a full-length one passes 0. Other layouts
/// are left as they are.
pub(super) fn fit_rail(geometry: Geometry, layout: Layout, visible: Frame, rail: Rail) -> Geometry {
    let Geometry {
        mut frame,
        mut reservation,
    } = geometry;
    let Rail {
        thickness,
        gap,
        margin,
        above,
        below,
    } = rail;
    if layout.is_rail() && (above > 0.0 || below > 0.0) {
        // Frames grow upwards from the desktop's bottom edge.
        let height = (frame.height - above - below).max(thickness);
        frame.y += below;
        frame.height = height;
    }
    if layout.is_rail() && margin > 0.0 {
        let height = (frame.height - 2.0 * margin).max(thickness);
        frame.y += (frame.height - height) / 2.0;
        frame.height = height;
    }
    match layout {
        Layout::RailLeft => {
            frame.x = visible.x + margin;
            frame.width = thickness;
            reservation.left = Some((frame.x + thickness + gap).ceil() as i32);
        }
        Layout::RailRight => {
            frame.x = visible.x + visible.width - margin - thickness;
            frame.width = thickness;
            reservation.right = Some((frame.x - gap).floor() as i32);
        }
        _ => {}
    }
    Geometry { frame, reservation }
}

/// A full-length top bar `thickness` tall, from a preset, in place of the
/// standard bar height. It still clears the notch.
pub(super) fn fit_full(
    geometry: Geometry,
    full: Frame,
    notch_height: f64,
    desktop_top: f64,
    thickness: f64,
) -> Geometry {
    let top = full.y + full.height;
    if geometry.reservation.bottom.is_some() {
        // A full-length bottom bar: its row sits on the bottom edge.
        let height = thickness.max(1.0);
        let bottom = geometry.frame.y;
        return Geometry {
            frame: Frame {
                height: height + SHADOW_BELOW,
                ..geometry.frame
            },
            reservation: Reservation {
                bottom: Some((desktop_top - bottom - height).floor() as i32),
                ..geometry.reservation
            },
        };
    }
    let height = thickness.max(1.0).max(notch_height);
    Geometry {
        frame: Frame {
            y: top - height,
            height,
            ..geometry.frame
        },
        reservation: Reservation {
            top: Some((desktop_top - top + height).ceil() as i32),
            ..geometry.reservation
        },
    }
}

pub(super) fn clear_of_camera(
    reservation: Reservation,
    full: Frame,
    camera: f64,
    desktop_top: f64,
) -> Reservation {
    if camera <= 0.0 || reservation.bottom.is_some() {
        return reservation;
    }
    let under = (desktop_top - full.y - full.height + camera).ceil() as i32;
    Reservation {
        top: Some(reservation.top.map_or(under, |top| top.max(under))),
        ..reservation
    }
}

/// A side bar's size from its preset, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rail {
    pub thickness: f64,
    pub gap: f64,
    /// How far a floating rail stands off its edges; 0 for full length.
    pub margin: f64,
    /// Room a top bar and a bottom bar of the same preset keep, so the rail
    /// starts below the one and ends above the other.
    pub above: f64,
    pub below: f64,
}

pub(super) fn centre_wing_limit(row: Frame, visible: Frame, notch_offset: f64) -> Frame {
    let centre = row.x + row.width / 2.0 + notch_offset;
    let left = row.x.max(visible.x);
    let right = (row.x + row.width).min(visible.x + visible.width);
    let width = (2.0 * ((centre - left).min(right - centre) - WING_MARGIN))
        .floor()
        .max(1.0);
    Frame {
        x: centre - width / 2.0,
        width,
        ..row
    }
}

pub(super) fn fit_wing(limit: Frame, width: f64) -> Frame {
    let width = width.ceil().clamp(1.0, limit.width);
    Frame {
        x: limit.x + (limit.width - width) / 2.0,
        width,
        ..limit
    }
}

pub(super) fn bench_frame(closed: Frame, layout: Layout, wing_limit: Option<Frame>) -> Frame {
    if layout.is_rail() {
        return closed;
    }
    if layout == Layout::Bottom {
        // A bottom bar grows up from its edge.
        return Frame {
            height: closed.height.max(BENCH_HEIGHT),
            ..closed
        };
    }
    let top = closed.y + closed.height;
    let height = closed.height.max(BENCH_HEIGHT);
    let y = top - height;
    if let Some(limit) = wing_limit {
        let width = closed.width.max(BENCH_MIN_WIDTH).min(limit.width);
        return Frame {
            x: limit.x + (limit.width - width) / 2.0,
            y,
            width,
            height,
        };
    }
    Frame {
        y,
        height,
        ..closed
    }
}

pub(super) fn reserve(visible: Rect, reservation: &Reservation) -> Rect {
    let mut area = visible;
    if let Some(bottom) = reservation.top {
        area = reserve_top(area, bottom);
    }
    if let Some(edge) = reservation.left {
        let inset = edge.saturating_sub(area.x).clamp(0, area.width.max(0));
        area.x += inset;
        area.width -= inset;
    }
    if let Some(edge) = reservation.right {
        let end = area.x.saturating_add(area.width);
        let inset = end.saturating_sub(edge).clamp(0, area.width.max(0));
        area.width -= inset;
    }
    if let Some(edge) = reservation.bottom {
        let end = area.y.saturating_add(area.height);
        let inset = end.saturating_sub(edge).clamp(0, area.height.max(0));
        area.height -= inset;
    }
    area
}

pub(super) fn reserve_top(mut visible: Rect, bottom: i32) -> Rect {
    let inset = bottom
        .saturating_sub(visible.y)
        .clamp(0, visible.height.max(0));
    visible.y += inset;
    visible.height -= inset;
    visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_inside_a_window_counts_from_its_top_left() {
        let bar = Frame {
            x: 1512.0,
            y: 1050.0,
            width: 1920.0,
            height: 30.0,
        };
        assert_eq!(inside(bar, (1600.0, 1070.0)), Some((88.0, 10.0)));
        assert_eq!(inside(bar, (1600.0, 1049.0)), None);
        assert_eq!(inside(bar, (1511.0, 1070.0)), None);
    }

    const AREA: Rect = Rect {
        x: 0,
        y: 38,
        width: 1440,
        height: 862,
    };

    #[test]
    fn unknown_layouts_fall_back_to_the_display_default() {
        assert_eq!(Layout::resolve("rail-left"), Layout::RailLeft);
        assert_eq!(Layout::resolve("sideways"), Layout::Capsules);
        assert_eq!(Layout::resolve("auto"), Layout::Capsules);
        assert_eq!(Layout::resolve(""), Layout::Capsules);
        assert_eq!(Layout::resolve("wings"), Layout::Capsules);
        assert_eq!(Layout::resolve("full"), Layout::Full);
        for layout in [
            Layout::Capsules,
            Layout::CentreWing,
            Layout::Full,
            Layout::RailLeft,
            Layout::RailRight,
        ] {
            assert_eq!(Layout::parse(layout.name()), Some(layout));
        }
        assert!(Layout::RailRight.is_rail() && !Layout::Full.is_rail());
    }

    #[test]
    fn a_rail_keeps_its_workspaces_in_a_notch_tab_at_the_top() {
        let notched = geometry_with_row(Layout::NotchTab, MACBOOK, MACBOOK, 38.0, 982.0, 44.0);
        assert_eq!(notched.frame, frame(756.0 - 270.0, 938.0, 540.0, 44.0));
        assert_eq!(notched.reservation, Reservation::default());
        let external = geometry_with_row(Layout::NotchTab, MACBOOK, MACBOOK, 0.0, 982.0, 40.0);
        assert_eq!(external.reservation.top, Some(40));
        assert_eq!(Layout::parse("notch-tab"), None);
        assert_eq!(Layout::from_name("notch-tab"), Some(Layout::NotchTab));
        assert_eq!(Layout::from_name("rail-left"), Some(Layout::RailLeft));
    }

    #[test]
    fn reserve_only_the_part_of_the_bar_inside_the_work_area() {
        let work_area = Rect {
            x: -1440,
            y: 50,
            width: 1440,
            height: 850,
        };
        assert_eq!(reserve_top(work_area, 44), work_area);
        assert_eq!(
            reserve_top(work_area, 60),
            Rect {
                y: 60,
                height: 840,
                ..work_area
            },
        );
        assert_eq!(
            reserve_top(work_area, 1000),
            Rect {
                y: 900,
                height: 0,
                ..work_area
            },
        );
    }

    #[test]
    fn rails_take_their_edge_and_the_camera_row() {
        let left = Reservation {
            top: Some(32),
            left: Some(48),
            right: None,
            bottom: None,
        };
        assert_eq!(
            reserve(AREA, &left),
            Rect {
                x: 48,
                width: 1392,
                ..AREA
            }
        );
        let right = Reservation {
            top: Some(70),
            left: None,
            right: Some(1392),
            bottom: None,
        };
        assert_eq!(
            reserve(AREA, &right),
            Rect {
                y: 70,
                height: 830,
                width: 1392,
                ..AREA
            }
        );
        assert_eq!(reserve(AREA, &Reservation::default()), AREA);
    }

    fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    const MACBOOK: Frame = Frame {
        x: 0.0,
        y: 0.0,
        width: 1512.0,
        height: 982.0,
    };

    #[test]
    fn a_left_rail_starts_after_a_dock_on_the_left() {
        let visible = frame(70.0, 0.0, 1442.0, 950.0);
        let placed = geometry(Layout::RailLeft, MACBOOK, visible, 0.0, 982.0);
        assert_eq!(placed.frame, frame(70.0, 0.0, 48.0, 982.0));
        assert_eq!(
            placed.reservation,
            Reservation {
                top: None,
                left: Some(118),
                right: None,
                bottom: None,
            }
        );
        let right = geometry(Layout::RailRight, MACBOOK, visible, 0.0, 982.0);
        assert_eq!(right.frame, frame(1464.0, 0.0, 48.0, 982.0));
        assert_eq!(right.reservation.right, Some(1464));
    }

    #[test]
    fn a_right_rail_ends_before_a_dock_on_the_right_and_a_bottom_dock_shortens_it() {
        let visible = frame(0.0, 0.0, 1442.0, 950.0);
        let placed = geometry(Layout::RailRight, MACBOOK, visible, 0.0, 982.0);
        assert_eq!(placed.frame, frame(1394.0, 0.0, 48.0, 982.0));
        assert_eq!(placed.reservation.right, Some(1394));
        let bottom = frame(0.0, 60.0, 1512.0, 890.0);
        let placed = geometry(Layout::RailLeft, MACBOOK, bottom, 0.0, 982.0);
        assert_eq!(placed.frame, frame(0.0, 60.0, 48.0, 922.0));
        assert_eq!(placed.reservation.left, Some(48));
    }

    #[test]
    fn only_a_display_with_a_camera_reserves_the_row_under_it() {
        let plain = geometry(Layout::RailLeft, MACBOOK, MACBOOK, 0.0, 982.0);
        assert_eq!(plain.reservation.top, None);
        let notched = geometry(Layout::RailLeft, MACBOOK, MACBOOK, 38.0, 982.0);
        assert_eq!(notched.reservation.top, Some(38));
        let short = geometry(Layout::RailRight, MACBOOK, MACBOOK, 20.0, 982.0);
        assert_eq!(short.reservation.top, Some(32));
    }

    #[test]
    fn a_secondary_display_uses_its_own_origin_and_the_primary_height() {
        let external = frame(1512.0, 500.0, 2560.0, 1440.0);
        let visible = frame(1512.0, 500.0, 2560.0, 1410.0);
        let left = geometry(Layout::RailLeft, external, visible, 0.0, 982.0);
        assert_eq!(left.frame, frame(1512.0, 500.0, 48.0, 1440.0));
        assert_eq!(left.reservation.left, Some(1560));
        let right = geometry(Layout::RailRight, external, visible, 0.0, 982.0);
        assert_eq!(right.frame.x, 4024.0);
        assert_eq!(right.reservation.right, Some(4024));
        let bar = geometry(Layout::Full, external, visible, 0.0, 982.0);
        assert_eq!(bar.frame, frame(1512.0, 1908.0, 2560.0, 32.0));
        assert_eq!(bar.reservation.top, Some(-926));
    }

    #[test]
    fn the_centre_wing_fits_the_content_around_the_camera() {
        let visible = frame(70.0, 0.0, 1442.0, 944.0);
        let bar = geometry(Layout::CentreWing, MACBOOK, visible, 38.0, 982.0);
        let limit = centre_wing_limit(bar.frame, visible, 8.0);
        assert_eq!(limit, frame(82.0, 944.0, 1364.0, 38.0));
        assert_eq!(fit_wing(limit, 621.3), frame(453.0, 944.0, 622.0, 38.0));
        assert_eq!(fit_wing(limit, 2000.0), limit);
        assert_eq!(bar.reservation.top, Some(38));
    }

    #[test]
    fn the_external_wing_stays_at_its_displays_centre() {
        let external = frame(1512.0, 500.0, 2560.0, 1440.0);
        let visible = frame(1512.0, 560.0, 2560.0, 1350.0);
        let bar = geometry(Layout::CentreWing, external, visible, 0.0, 982.0);
        let limit = centre_wing_limit(bar.frame, visible, 0.0);
        assert_eq!(limit, frame(1524.0, 1908.0, 2536.0, 32.0));
        assert_eq!(fit_wing(limit, 500.0), frame(2542.0, 1908.0, 500.0, 32.0));
        assert_eq!(bar.reservation.top, Some(-926));
    }

    #[test]
    fn clicks_pass_through_only_the_shadow_room_under_the_row() {
        let window = frame(0.0, 914.0, 1512.0, 68.0);
        assert!(in_shadow_room(window, SHADOW_BELOW, (100.0, 920.0)));
        assert!(!in_shadow_room(window, SHADOW_BELOW, (100.0, 940.0)));
        assert!(!in_shadow_room(window, SHADOW_BELOW, (1600.0, 920.0)));
        assert!(!in_shadow_room(window, 0.0, (100.0, 920.0)));
    }

    #[test]
    fn a_click_beside_a_pill_or_between_islands_passes_through_on_macos() {
        // A Pill row across the top of a 2560-point display, origin bottom left.
        let window = Frame {
            x: 0.0,
            y: 1370.0,
            width: 2560.0,
            height: 70.0,
        };
        let pill = [(1080.0, 1480.0)];
        assert!(
            beside_parts(window, &pill, (300.0, 1420.0)),
            "beside the pill"
        );
        assert!(
            !beside_parts(window, &pill, (1200.0, 1420.0)),
            "on the pill"
        );
        assert!(
            !beside_parts(window, &pill, (300.0, 1300.0)),
            "below the window"
        );
        let islands = [(8.0, 380.0), (1180.0, 1380.0), (2200.0, 2552.0)];
        assert!(
            beside_parts(window, &islands, (900.0, 1420.0)),
            "between islands"
        );
        assert!(!beside_parts(window, &islands, (2300.0, 1420.0)));
        assert!(
            !beside_parts(window, &[], (300.0, 1420.0)),
            "no parts: it all takes clicks"
        );
        // A left rail 48 points wide on a 1440-point-tall display: parts run
        // down from its top.
        let rail = Frame {
            x: 8.0,
            y: 8.0,
            width: 48.0,
            height: 1424.0,
        };
        let capsules = [(0.0, 160.0), (1200.0, 1424.0)];
        assert!(
            !beside_parts(rail, &capsules, (30.0, 1400.0)),
            "on the top capsule"
        );
        assert!(
            beside_parts(rail, &capsules, (30.0, 800.0)),
            "in the empty run of the rail"
        );
        assert!(
            !beside_parts(rail, &capsules, (30.0, 100.0)),
            "on the bottom capsule"
        );
        assert_eq!(checked_parts(pill.to_vec()), Ok(pill.to_vec()));
        assert!(checked_parts(vec![(10.0, 5.0)]).is_err());
        assert!(checked_parts(vec![(f64::NAN, 5.0)]).is_err());
        assert!(checked_parts(vec![(0.0, 1.0); 9]).is_err());
        assert_eq!(checked_parts(Vec::new()), Ok(Vec::new()));
    }

    #[test]
    fn the_pointer_is_inside_a_window_up_to_its_far_edges() {
        let window = frame(0.0, 914.0, 1512.0, 68.0);
        assert!(contains(window, (0.0, 914.0)));
        assert!(contains(window, (1511.0, 981.0)));
        assert!(!contains(window, (1512.0, 920.0)));
        assert!(!contains(window, (100.0, 913.0)));
    }

    #[test]
    fn top_bars_cover_the_width_and_grow_to_the_camera() {
        let capsules = geometry(Layout::Capsules, MACBOOK, MACBOOK, 38.0, 982.0);
        assert_eq!(
            capsules.frame,
            frame(0.0, 938.0 - SHADOW_BELOW, 1512.0, 44.0 + SHADOW_BELOW)
        );
        assert_eq!(capsules.reservation.top, Some(44));
        let external = geometry(Layout::Capsules, MACBOOK, MACBOOK, 0.0, 982.0);
        assert_eq!(external.frame.height, CAPSULE_ROW + SHADOW_BELOW);
        let tall = geometry_with_row(Layout::Capsules, MACBOOK, MACBOOK, 38.0, 982.0, 48.0);
        let left = geometry_with_row(Layout::RailLeft, MACBOOK, MACBOOK, 0.0, 982.0, 48.0);
        let rail = Rail {
            thickness: 44.0,
            gap: 10.0,
            margin: 0.0,
            above: 0.0,
            below: 0.0,
        };
        let fitted = fit_rail(left, Layout::RailLeft, MACBOOK, rail);
        assert_eq!(fitted.frame.width, 44.0);
        assert_eq!(
            fitted.reservation.left,
            Some((MACBOOK.x + 54.0).ceil() as i32)
        );
        let right = geometry_with_row(Layout::RailRight, MACBOOK, MACBOOK, 0.0, 982.0, 48.0);
        let fitted = fit_rail(right, Layout::RailRight, MACBOOK, rail);
        assert_eq!(fitted.frame.x, MACBOOK.x + MACBOOK.width - 44.0);
        assert_eq!(
            fitted.reservation.right,
            Some((MACBOOK.x + MACBOOK.width - 54.0).floor() as i32)
        );
        assert_eq!(tall.frame.height, 48.0 + SHADOW_BELOW);
        assert_eq!(tall.reservation.top, Some(48));
        let full = geometry_with_row(Layout::Full, MACBOOK, MACBOOK, 0.0, 982.0, 48.0);
        assert_eq!(full.frame.height, BAR_HEIGHT);
        let full = geometry(Layout::Full, MACBOOK, MACBOOK, 0.0, 982.0);
        assert_eq!(full.frame.height, 32.0);
        assert_eq!(
            full.reservation,
            Reservation {
                top: Some(32),
                left: None,
                right: None,
                bottom: None,
            }
        );
    }

    #[test]
    fn bench_frame_expands_top_bars_downward_and_leaves_rails_alone() {
        let capsules = geometry(Layout::Capsules, MACBOOK, MACBOOK, 38.0, 982.0).frame;
        let expanded = bench_frame(capsules, Layout::Capsules, None);
        assert_eq!(expanded.x, capsules.x);
        assert_eq!(expanded.width, capsules.width);
        assert_eq!(expanded.height, BENCH_HEIGHT);
        assert_eq!(expanded.y + expanded.height, capsules.y + capsules.height);

        let limit = frame(82.0, 944.0, 1364.0, 38.0);
        let narrow_wing = fit_wing(limit, 240.0);
        let wing_expanded = bench_frame(narrow_wing, Layout::CentreWing, Some(limit));
        assert_eq!(wing_expanded.width, BENCH_MIN_WIDTH);
        assert_eq!(wing_expanded.height, BENCH_HEIGHT);
        assert_eq!(
            wing_expanded.x,
            limit.x + (limit.width - BENCH_MIN_WIDTH) / 2.0
        );
        assert_eq!(
            wing_expanded.y + wing_expanded.height,
            narrow_wing.y + narrow_wing.height
        );

        let rail = geometry(Layout::RailLeft, MACBOOK, MACBOOK, 38.0, 982.0).frame;
        assert_eq!(bench_frame(rail, Layout::RailLeft, None), rail);
    }

    #[test]
    fn simulated_notched_display_reserves_notch_and_centres_wing_around_camera() {
        let visible = frame(0.0, 70.0, 1512.0, 874.0);
        let full_bar = geometry(Layout::Full, MACBOOK, visible, 38.0, 982.0);
        assert_eq!(full_bar.frame.height, 38.0);
        assert_eq!(full_bar.reservation.top, Some(38));

        let work_area = Rect {
            x: 0,
            y: 38,
            width: 1512,
            height: 874,
        };
        assert_eq!(reserve(work_area, &full_bar.reservation), work_area);
        let raw_area = Rect {
            x: 0,
            y: 0,
            width: 1512,
            height: 912,
        };
        assert_eq!(
            reserve(raw_area, &full_bar.reservation),
            Rect {
                x: 0,
                y: 38,
                width: 1512,
                height: 874,
            }
        );

        let limit = centre_wing_limit(full_bar.frame, visible, 12.0);
        let fitted = fit_wing(limit, 520.0);
        assert_eq!(fitted.width, 520.0);
        assert_eq!(fitted.x + fitted.width / 2.0, MACBOOK.width / 2.0 + 12.0);

        let tab = geometry(Layout::NotchTab, MACBOOK, visible, 38.0, 982.0);
        assert_eq!(tab.frame.height, CAPSULE_ROW);
        assert_eq!(tab.reservation.top, None);
    }

    #[test]
    fn a_floating_rail_stands_off_its_edge_and_keeps_windows_past_it() {
        let rail = Rail {
            thickness: 44.0,
            gap: 8.0,
            margin: 8.0,
            above: 0.0,
            below: 0.0,
        };
        let left = geometry_with_row(Layout::RailLeft, MACBOOK, MACBOOK, 0.0, 982.0, 48.0);
        let floating = fit_rail(left, Layout::RailLeft, MACBOOK, rail);
        assert_eq!(floating.frame.x, MACBOOK.x + 8.0);
        assert_eq!(floating.frame.y, left.frame.y + 8.0);
        assert_eq!(floating.frame.height, left.frame.height - 16.0);
        assert_eq!(floating.reservation.left, Some((MACBOOK.x + 60.0) as i32));
        let right = geometry_with_row(Layout::RailRight, MACBOOK, MACBOOK, 0.0, 982.0, 48.0);
        let floating = fit_rail(right, Layout::RailRight, MACBOOK, rail);
        assert_eq!(floating.frame.x, MACBOOK.x + MACBOOK.width - 52.0);
        assert_eq!(
            floating.reservation.right,
            Some((MACBOOK.x + MACBOOK.width - 60.0) as i32)
        );
    }

    #[test]
    fn a_rail_starts_below_a_top_bar_and_ends_above_a_bottom_bar() {
        let rail = Rail {
            thickness: 44.0,
            gap: 8.0,
            margin: 0.0,
            above: 40.0,
            below: 60.0,
        };
        let left = geometry_with_row(Layout::RailLeft, MACBOOK, MACBOOK, 0.0, 982.0, 48.0);
        let stacked = fit_rail(left, Layout::RailLeft, MACBOOK, rail);
        assert_eq!(stacked.frame.y, left.frame.y + 60.0);
        assert_eq!(stacked.frame.height, left.frame.height - 100.0);
    }
}
