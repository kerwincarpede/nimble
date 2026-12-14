// Where a preset's bars sit on a display and the room they keep clear of
// tiled windows. Pure geometry in screen points; the platform bars place
// windows and reserve edges from it.

use super::bar_presets::{Align, Bar, Edge, Fallback, Finish, Length};
use crate::tiling::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    pub fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// Where Outer side resolved on one display, for "Outer side · left here".
/// It points away from the other displays: left when they all sit to the
/// right, right when they all sit to the left, else the bar's fallback.
pub fn resolve_side(edge: Edge, fallback: Fallback, screen: Rect, others: &[Rect]) -> Side {
    match edge {
        Edge::Top => Side::Top,
        Edge::Bottom => Side::Bottom,
        Edge::Left => Side::Left,
        Edge::Right => Side::Right,
        Edge::Outer => {
            let centre = |r: &Rect| i64::from(r.x) * 2 + i64::from(r.width);
            let here = centre(&screen);
            let beside = others
                .iter()
                .filter(|other| {
                    let top = other.y.max(screen.y);
                    let bottom = (other.y + other.height).min(screen.y + screen.height);
                    bottom > top && **other != screen
                })
                .collect::<Vec<_>>();
            let left = beside.iter().any(|other| centre(other) < here);
            let right = beside.iter().any(|other| centre(other) > here);
            match (left, right) {
                (false, true) => Side::Left,
                (true, false) => Side::Right,
                _ => match fallback {
                    Fallback::Left => Side::Left,
                    Fallback::Right => Side::Right,
                },
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub side: Side,
    /// The bar's window frame. Islands groups sit inside it.
    pub frame: Rect,
    pub radius: i32,
    pub finish: Finish,
    /// Islands draws each zone as its own group with no bar surface.
    pub islands: bool,
    /// How far tiled windows stay from this edge: margin, thickness and gap.
    pub reserve: i32,
}

fn signed(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Places one bar. `content` is the length its capsules need, which only Fit
/// to content uses; `top_inset` keeps a top bar below the macOS menu bar.
pub fn place(bar: &Bar, side: Side, screen: Rect, content: i32, top_inset: i32) -> Placement {
    let thickness = signed(bar.thickness);
    let full = bar.length == Length::Full;
    let margin = if full { 0 } else { signed(bar.margin) };
    let radius = if full { 0 } else { signed(bar.radius) };
    let area = Rect {
        x: screen.x,
        y: screen.y + top_inset,
        width: screen.width,
        height: (screen.height - top_inset).max(0),
    };
    let along = if side.is_vertical() {
        area.height
    } else {
        area.width
    };
    let span = (along - margin * 2).max(0);
    let (offset, length) = if bar.length == Length::Fit {
        let length = content.clamp(thickness, span.max(thickness));
        let offset = match bar.align {
            Align::Start => margin,
            Align::Centre => margin + (span - length) / 2,
            Align::End => along - margin - length,
        };
        (offset, length)
    } else {
        (margin, span)
    };
    let frame = match side {
        Side::Top => Rect {
            x: area.x + offset,
            y: area.y + margin,
            width: length,
            height: thickness,
        },
        Side::Bottom => Rect {
            x: area.x + offset,
            y: area.y + area.height - margin - thickness,
            width: length,
            height: thickness,
        },
        Side::Left => Rect {
            x: area.x + margin,
            y: area.y + offset,
            width: thickness,
            height: length,
        },
        Side::Right => Rect {
            x: area.x + area.width - margin - thickness,
            y: area.y + offset,
            width: thickness,
            height: length,
        },
    };
    Placement {
        side,
        frame,
        radius,
        finish: if full { bar.finish } else { Finish::Plain },
        islands: bar.length == Length::Islands,
        reserve: margin + thickness + signed(bar.gap),
    }
}

/// Why a display cannot draw one of `bars` as planned: a second bar on an
/// edge another bar already holds.
/// `sides` is where each bar resolved on this display.
pub fn unplaced_reason(bars: &[Bar], sides: &[Side]) -> Option<String> {
    for (index, side) in sides.iter().enumerate().take(bars.len()) {
        if sides[..index].contains(side) {
            return Some(
                "Two of this preset's bars land on the same edge here, so this display shows only the first.".into(),
            );
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0,
        y: 0,
        width: 2560,
        height: 1440,
    };

    fn bar(edge: Edge, length: Length) -> Bar {
        Bar {
            edge,
            length,
            thickness: 44,
            gap: 10,
            margin: 8,
            radius: 14,
            ..Bar::default()
        }
    }

    fn right_of(screen: Rect) -> Rect {
        Rect {
            x: screen.x + screen.width,
            ..screen
        }
    }

    #[test]
    fn outer_side_points_away_from_the_display_beside_it() {
        let right = right_of(SCREEN);
        assert_eq!(
            resolve_side(Edge::Outer, Fallback::Left, SCREEN, &[right]),
            Side::Left
        );
        assert_eq!(
            resolve_side(Edge::Outer, Fallback::Left, right, &[SCREEN]),
            Side::Right
        );
        assert_eq!(
            resolve_side(Edge::Outer, Fallback::Right, SCREEN, &[]),
            Side::Right
        );
        let middle = right_of(SCREEN);
        let far = right_of(middle);
        assert_eq!(
            resolve_side(Edge::Outer, Fallback::Left, middle, &[SCREEN, far]),
            Side::Left
        );
        let above = Rect {
            y: -1440,
            x: 2560,
            ..SCREEN
        };
        assert_eq!(
            resolve_side(Edge::Outer, Fallback::Right, SCREEN, &[above]),
            Side::Right
        );
    }

    #[test]
    fn a_full_length_side_bar_runs_edge_to_edge_with_square_ends() {
        let placed = place(&bar(Edge::Left, Length::Full), Side::Left, SCREEN, 0, 0);
        assert_eq!(
            placed.frame,
            Rect {
                x: 0,
                y: 0,
                width: 44,
                height: 1440
            }
        );
        assert_eq!(placed.radius, 0);
        assert_eq!(placed.reserve, 54);
    }

    #[test]
    fn a_floating_bar_is_inset_by_its_margin_and_keeps_its_corners() {
        let placed = place(&bar(Edge::Top, Length::Floating), Side::Top, SCREEN, 0, 25);
        assert_eq!(
            placed.frame,
            Rect {
                x: 8,
                y: 33,
                width: 2544,
                height: 44
            }
        );
        assert_eq!(placed.radius, 14);
        assert_eq!(placed.reserve, 62);
        let right = place(
            &bar(Edge::Right, Length::Floating),
            Side::Right,
            SCREEN,
            0,
            0,
        );
        assert_eq!(right.frame.x, 2560 - 8 - 44);
        assert_eq!(right.frame.height, 1424);
    }

    #[test]
    fn fit_to_content_sizes_one_pill_at_its_alignment() {
        let mut fit = bar(Edge::Bottom, Length::Fit);
        let centred = place(&fit, Side::Bottom, SCREEN, 400, 0);
        assert_eq!(centred.frame.width, 400);
        assert_eq!(centred.frame.x, 8 + (2544 - 400) / 2);
        assert_eq!(centred.frame.y, 1440 - 8 - 44);
        fit.align = Align::End;
        assert_eq!(
            place(&fit, Side::Bottom, SCREEN, 400, 0).frame.x,
            2560 - 8 - 400
        );
        fit.align = Align::Start;
        assert_eq!(
            place(&fit, Side::Bottom, SCREEN, 99_999, 0).frame.width,
            2544
        );
    }

    #[test]
    fn islands_have_no_surface_and_only_full_length_keeps_its_finish() {
        let mut islands = bar(Edge::Top, Length::Islands);
        islands.finish = Finish::Curved;
        let placed = place(&islands, Side::Top, SCREEN, 0, 0);
        assert!(placed.islands);
        assert_eq!(placed.finish, Finish::Plain);
        let mut frame = bar(Edge::Top, Length::Full);
        frame.finish = Finish::Curved;
        assert_eq!(
            place(&frame, Side::Top, SCREEN, 0, 0).finish,
            Finish::Curved
        );
    }

    #[test]
    fn a_display_says_when_it_cannot_draw_a_preset_as_planned() {
        let top = bar(Edge::Top, Length::Floating);
        let bottom = bar(Edge::Bottom, Length::Floating);
        assert_eq!(
            unplaced_reason(std::slice::from_ref(&top), &[Side::Top]),
            None
        );
        assert_eq!(
            unplaced_reason(&[bar(Edge::Left, Length::Full)], &[Side::Left]),
            None
        );
        assert_eq!(
            unplaced_reason(std::slice::from_ref(&bottom), &[Side::Bottom]),
            None,
            "a bottom bar is placed on the bottom edge"
        );
        assert_eq!(
            unplaced_reason(&[bar(Edge::Top, Length::Fit)], &[Side::Top]),
            None,
            "a centred fit-to-content top bar is the content-sized pill"
        );
        let start = Bar {
            align: Align::Start,
            ..bar(Edge::Top, Length::Fit)
        };
        assert_eq!(
            unplaced_reason(&[start], &[Side::Top]),
            None,
            "a fit-to-content bar sits at its own alignment"
        );
        assert_eq!(
            unplaced_reason(&[bar(Edge::Left, Length::Fit)], &[Side::Left]),
            None,
            "and so does a fit-to-content side bar"
        );
        assert_eq!(
            unplaced_reason(&[top.clone(), bottom], &[Side::Top, Side::Bottom]),
            None,
            "a display shows several bars on different edges"
        );
        let outer = bar(Edge::Outer, Length::Full);
        assert!(
            unplaced_reason(&[top, outer], &[Side::Top, Side::Top])
                .unwrap()
                .contains("same edge"),
            "an outer bar that lands on another bar's edge is left out"
        );
        assert_eq!(unplaced_reason(&[], &[]), None);
    }
}
