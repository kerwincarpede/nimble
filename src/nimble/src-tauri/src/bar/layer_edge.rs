//! Where a layer-shell bar sits and how much of its display it keeps clear.
//!
//! The shared layout reports a bar's reserved edge in desktop coordinates. A
//! layer surface instead anchors to one edge of its display and reserves an
//! exclusive zone measured in from that edge, so a top bar reserves its
//! height and a side rail its width. Kept apart from the Linux backend so
//! these rules are tested on every system.

use super::layout::{Frame, Reservation};
use crate::layer_shell::Edge;

/// The edge a bar anchors to and the space it keeps clear of other windows,
/// measured in from that edge of its own display. A display below another
/// subtracts the height above it. Without a reservation the bar keeps its
/// own height along the top.
pub(super) fn exclusive_zone(
    reservation: Reservation,
    full: Frame,
    desktop_top: f64,
    frame: Frame,
) -> (Edge, i32) {
    // Whole logical pixels for the compositor.
    #[allow(clippy::cast_possible_truncation)]
    let round = |value: f64| value.round() as i32;
    let (edge, zone) = if let Some(left) = reservation.left {
        (Edge::Left, left - round(full.x))
    } else if let Some(right) = reservation.right {
        (Edge::Right, round(full.x + full.width) - right)
    } else if let Some(start) = reservation.bottom {
        (Edge::Bottom, round(desktop_top - full.y) - start)
    } else {
        let display_top = round(desktop_top - (full.y + full.height));
        #[allow(clippy::cast_possible_truncation)]
        let own = frame.height.ceil() as i32;
        (
            Edge::Top,
            reservation.top.map_or(own, |bottom| bottom - display_top),
        )
    };
    (edge, zone.max(0))
}

/// The surface that holds `frames` against `edge` of `full`: the full width
/// of a top bar's display down to the lowest frame, or the full height of a
/// side rail's display in to the farthest frame.
pub(super) fn surface(full: Frame, edge: Edge, frames: &[Frame]) -> Frame {
    let top = full.y + full.height;
    let right = full.x + full.width;
    let reach = |measure: &dyn Fn(&Frame) -> f64| frames.iter().map(measure).fold(1.0, f64::max);
    match edge {
        Edge::Top => {
            let height = reach(&|frame| frame.height.max(top - frame.y));
            Frame {
                y: top - height,
                height,
                ..full
            }
        }
        Edge::Bottom => Frame {
            height: reach(&|frame| frame.height.max(frame.y + frame.height - full.y)),
            ..full
        },
        Edge::Left => Frame {
            width: reach(&|frame| frame.x + frame.width - full.x),
            ..full
        },
        Edge::Right => {
            let width = reach(&|frame| right - frame.x);
            Frame {
                x: right - width,
                width,
                ..full
            }
        }
    }
}

/// The part of the closed bar that takes clicks: the row it reserves along
/// the top or bottom, without the shadow beside it, or a side rail itself.
pub(super) fn strip(full: Frame, frame: Frame, edge: Edge, zone: i32) -> Frame {
    let height = f64::from(zone);
    match edge {
        Edge::Top => Frame {
            x: frame.x,
            y: full.y + full.height - height,
            width: frame.width,
            height,
        },
        Edge::Bottom => Frame {
            x: frame.x,
            y: full.y,
            width: frame.width,
            height,
        },
        Edge::Left | Edge::Right => frame,
    }
}

/// `frame` in pixels from the top-left of `surface`, the layer surface.
pub(super) fn local(surface: Frame, frame: Frame) -> (i32, i32, i32, i32) {
    let top = surface.y + surface.height;
    #[allow(clippy::cast_possible_truncation)]
    let round = |value: f64| value.round() as i32;
    (
        round(frame.x - surface.x),
        round(top - frame.y - frame.height),
        round(frame.width),
        round(frame.height),
    )
}

/// The parts of a closed bar's reserved strip that take clicks: the parts
/// the page drew, or the whole strip when the page reported none. Each part
/// is a span along the bar in points: `(left, right)` from the bar's left
/// edge, or `(top, bottom)` from its top edge on a side rail, a bar taller
/// than it is wide. Frames here have their origin at the bottom left.
pub(super) fn drawn(strip: Frame, closed: Frame, parts: &[(f64, f64)]) -> Vec<Frame> {
    if parts.is_empty() {
        return vec![strip];
    }
    let vertical = closed.height > closed.width;
    parts
        .iter()
        .map(|&(start, end)| {
            if vertical {
                let top = closed.y + closed.height;
                let y = (top - end).max(strip.y);
                let end = (top - start).min(strip.y + strip.height);
                Frame {
                    y,
                    height: end - y,
                    ..strip
                }
            } else {
                let x = (closed.x + start).max(strip.x);
                let end = (closed.x + end).min(strip.x + strip.width);
                Frame {
                    x,
                    width: end - x,
                    ..strip
                }
            }
        })
        .filter(|part| part.width > 0.0 && part.height > 0.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pill_or_islands_take_clicks_only_where_drawn_on_a_layer_shell_bar() {
        let full = Frame {
            x: 1920.0,
            y: 0.0,
            width: 2560.0,
            height: 1440.0,
        };
        // Pill's row: 6 + 32 + 8 points, with shadow room below.
        let frame = Frame {
            x: 1920.0,
            y: 1370.0,
            width: 2560.0,
            height: 70.0,
        };
        let strip = strip(full, frame, Edge::Top, 46);
        let resting = surface(full, Edge::Top, &[frame]);
        let pill = drawn(strip, frame, &[(1080.0, 1480.0)]);
        assert_eq!(
            pill.iter()
                .map(|part| local(resting, *part))
                .collect::<Vec<_>>(),
            vec![(1080, 0, 400, 46)],
            "only the pill takes clicks; the row beside it lets them through"
        );
        let islands = drawn(
            strip,
            frame,
            &[(8.0, 380.0), (1180.0, 1380.0), (2200.0, 2552.0)],
        );
        assert_eq!(
            islands
                .iter()
                .map(|part| local(resting, *part))
                .collect::<Vec<_>>(),
            vec![(8, 0, 372, 46), (1180, 0, 200, 46), (2200, 0, 352, 46)]
        );
        assert_eq!(
            drawn(strip, frame, &[]),
            vec![strip],
            "no parts: the whole strip"
        );
        let bottom = Frame { y: 0.0, ..frame };
        let low = super::strip(full, bottom, Edge::Bottom, 46);
        let parts = drawn(low, bottom, &[(1080.0, 1480.0)]);
        assert_eq!((parts[0].y, parts[0].height), (low.y, low.height));
        // A left rail's capsules run down it from its top.
        let rail = Frame {
            x: 8.0,
            y: 8.0,
            width: 48.0,
            height: 1424.0,
        };
        let left = super::strip(full, rail, Edge::Left, 56);
        let capsules = drawn(left, rail, &[(0.0, 160.0), (1200.0, 1424.0)]);
        assert_eq!(
            capsules
                .iter()
                .map(|part| (part.x, part.y, part.height))
                .collect::<Vec<_>>(),
            vec![(left.x, 1272.0, 160.0), (left.x, 8.0, 224.0)]
        );
    }

    const FULL: Frame = Frame {
        x: 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };

    fn rail(x: f64) -> Frame {
        Frame {
            x,
            y: 8.0,
            width: 44.0,
            height: 1064.0,
        }
    }

    #[test]
    fn a_left_rail_reserves_its_own_left_edge_not_the_display_height() {
        let reservation = Reservation {
            left: Some(1920 + 52),
            ..Reservation::default()
        };
        let frame = rail(1928.0);
        assert_eq!(
            exclusive_zone(reservation, FULL, 1080.0, frame),
            (Edge::Left, 52)
        );
        let surface = surface(FULL, Edge::Left, &[frame]);
        assert_eq!(
            (surface.x, surface.width, surface.height),
            (1920.0, 52.0, 1080.0)
        );
        assert_eq!(local(surface, frame), (8, 8, 44, 1064));
        assert_eq!(strip(FULL, frame, Edge::Left, 52), frame);
    }

    #[test]
    fn a_right_rail_reserves_its_own_right_edge_and_grows_left_for_a_panel() {
        let reservation = Reservation {
            right: Some(3840 - 52),
            ..Reservation::default()
        };
        let frame = rail(3840.0 - 8.0 - 44.0);
        assert_eq!(
            exclusive_zone(reservation, FULL, 1080.0, frame),
            (Edge::Right, 52)
        );
        let closed = surface(FULL, Edge::Right, &[frame]);
        assert_eq!((closed.x, closed.width), (3840.0 - 52.0, 52.0));
        assert_eq!(local(closed, frame), (0, 8, 44, 1064));
        let panel = Frame {
            x: 3400.0,
            y: 600.0,
            width: 380.0,
            height: 400.0,
        };
        let open = surface(FULL, Edge::Right, &[frame, panel]);
        assert_eq!((open.x, open.width), (3400.0, 440.0));
        assert_eq!(local(open, frame).0, 388);
        assert_eq!(local(open, panel), (0, 80, 380, 400));
    }

    #[test]
    fn a_top_bar_reserves_its_height_from_its_own_display_top() {
        let frame = Frame {
            x: 1920.0,
            y: 1040.0,
            width: 1920.0,
            height: 40.0,
        };
        let below = Frame { y: 0.0, ..FULL };
        // On a display 1080 below the desktop top, the shared layout reports
        // the bar's bottom edge 1080 + 40 down.
        let reservation = Reservation {
            top: Some(1080 + 40),
            ..Reservation::default()
        };
        assert_eq!(
            exclusive_zone(reservation, below, 2160.0, Frame { y: 0.0, ..frame }),
            (Edge::Top, 40)
        );
        assert_eq!(
            exclusive_zone(
                Reservation::default(),
                FULL,
                1080.0,
                Frame {
                    height: 31.4,
                    ..frame
                }
            ),
            (Edge::Top, 32)
        );
        let surface = surface(FULL, Edge::Top, &[frame]);
        assert_eq!((surface.width, surface.height), (1920.0, 40.0));
        assert_eq!(local(surface, frame), (0, 0, 1920, 40));
    }

    #[test]
    fn a_bottom_bar_reserves_its_row_from_its_own_display_bottom() {
        let reservation = Reservation {
            bottom: Some(1080 - 44),
            ..Reservation::default()
        };
        let full = Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let frame = Frame {
            height: 68.0,
            ..full
        };
        assert_eq!(
            exclusive_zone(reservation, full, 1080.0, frame),
            (Edge::Bottom, 44)
        );
    }

    #[test]
    fn a_top_bar_surface_grows_down_to_hold_a_panel() {
        let frame = Frame {
            x: 2400.0,
            y: 1010.0,
            width: 720.0,
            height: 70.0,
        };
        let panel = Frame {
            x: 2700.0,
            y: 600.0,
            width: 320.0,
            height: 400.0,
        };
        let open = surface(FULL, Edge::Top, &[frame, panel]);
        assert_eq!((open.y, open.height), (600.0, 480.0));
        assert_eq!(local(open, panel), (780, 80, 320, 400));
        assert_eq!(
            strip(FULL, frame, Edge::Top, 46),
            Frame {
                x: 2400.0,
                y: 1034.0,
                width: 720.0,
                height: 46.0
            }
        );
    }
    #[test]
    fn a_bottom_bar_takes_clicks_and_grows_up_from_its_own_display_bottom() {
        let frame = Frame {
            x: 1932.0,
            y: 12.0,
            width: 1896.0,
            height: 40.0,
        };
        let strip = strip(FULL, frame, Edge::Bottom, 52);
        assert_eq!((strip.y, strip.height), (0.0, 52.0), "not the top row");
        assert_eq!((strip.x, strip.width), (frame.x, frame.width));
        let panel = Frame {
            y: 52.0,
            height: 300.0,
            ..frame
        };
        let held = surface(FULL, Edge::Bottom, &[frame, panel]);
        assert_eq!((held.y, held.height), (0.0, 352.0));
        assert_eq!((held.x, held.width), (FULL.x, FULL.width));
    }
}
