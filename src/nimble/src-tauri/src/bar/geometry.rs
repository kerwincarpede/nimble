// Where a preset's bars sit on a display and the room they keep clear of
// tiled windows. Pure geometry in screen points; the platform bars place
// windows and reserve edges from it.
#![cfg_attr(not(test), allow(dead_code))]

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

/// Room kept clear of tiled windows on each edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

impl Room {
    /// Every bar's room together; a display can show several bars.
    pub fn of(placements: &[Placement]) -> Self {
        let mut room = Self::default();
        for placement in placements {
            let edge = match placement.side {
                Side::Top => &mut room.top,
                Side::Bottom => &mut room.bottom,
                Side::Left => &mut room.left,
                Side::Right => &mut room.right,
            };
            *edge = (*edge).max(placement.reserve);
        }
        room
    }

    /// What is left of `screen` for tiled windows.
    pub fn work_area(self, screen: Rect) -> Rect {
        Rect {
            x: screen.x + self.left,
            y: screen.y + self.top,
            width: (screen.width - self.left - self.right).max(0),
            height: (screen.height - self.top - self.bottom).max(0),
        }
    }
}

/// Places a preset's bars on one display, one bar per side: a later bar that
/// lands on a side already taken is dropped. Side bars start below a top bar
/// and end above a bottom bar so they never overlap.
pub fn place_all(
    bars: &[Bar],
    screen: Rect,
    others: &[Rect],
    content: impl Fn(usize) -> i32,
    top_inset: i32,
) -> Vec<Placement> {
    let mut sides = Vec::new();
    for bar in bars {
        let side = resolve_side(bar.edge, bar.fallback, screen, others);
        if !sides.iter().any(|(taken, _)| *taken == side) {
            sides.push((side, bar));
        }
    }
    let across = |side: Side| {
        sides
            .iter()
            .find(|(taken, _)| *taken == side)
            .map(|(_, bar)| place(bar, side, screen, 0, top_inset).reserve)
            .unwrap_or(0)
    };
    let (above, below) = (across(Side::Top), across(Side::Bottom));
    sides
        .iter()
        .enumerate()
        .map(|(index, (side, bar))| {
            if side.is_vertical() && (above > 0 || below > 0) {
                let inner = Rect {
                    x: screen.x,
                    y: screen.y + top_inset + above,
                    width: screen.width,
                    height: (screen.height - top_inset - above - below).max(0),
                };
                place(bar, *side, inner, content(index), 0)
            } else {
                place(bar, *side, screen, content(index), top_inset)
            }
        })
        .collect()
}

/// What the desktop lets Nimble place. GNOME on Wayland has no layer-shell,
/// so Nimble can only show its floating top bar there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Desktop {
    pub any_edge: bool,
    pub name: &'static str,
}

/// Why a preset falls back to Floating bar on this desktop, or `None` when
/// every bar in it can be placed.
pub fn fallback_reason(bars: &[Bar], desktop: Desktop) -> Option<String> {
    if desktop.any_edge {
        return None;
    }
    let floating_top = |bar: &Bar| bar.edge == Edge::Top && bar.length == Length::Floating;
    (!bars.iter().all(floating_top)).then(|| {
        format!(
            "{} can only show a floating bar at the top, so this display uses Floating bar.",
            desktop.name
        )
    })
}

/// Why a display cannot draw one of `bars` as planned: a fit-to-content bar
/// it cannot size, or a second bar on an edge another bar already holds.
/// `sides` is where each bar resolved on this display.
pub fn unplaced_reason(bars: &[Bar], sides: &[Side]) -> Option<String> {
    for (index, (bar, side)) in bars.iter().zip(sides).enumerate() {
        if sides[..index].contains(side) {
            return Some(
                "Two of this preset's bars land on the same edge here, so this display shows only the first.".into(),
            );
        }
        if bar.length == Length::Fit && side.is_vertical() {
            return Some(
                "Nimble runs a fit-to-content side bar along its whole edge for now.".into(),
            );
        }
        if bar.length == Length::Fit && *side == Side::Bottom {
            return Some(
                "Nimble runs a fit-to-content bottom bar along its whole edge for now.".into(),
            );
        }
        if bar.length == Length::Fit && bar.align != Align::Centre {
            return Some("Nimble centres a fit-to-content bar at the top for now.".into());
        }
    }
    None
}

/// A side bar stacks its content: the clock shows hours over minutes.
pub fn stacked_clock(hours: &str, minutes: &str) -> [String; 2] {
    [hours.to_string(), minutes.to_string()]
}

/// A side bar shows a reading as its icon over a short value.
pub fn stacked_value(value: &str, limit: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(limit)
        .collect()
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
    fn several_bars_keep_their_room_clear_and_side_bars_fit_between() {
        let top = bar(Edge::Top, Length::Full);
        let left = bar(Edge::Left, Length::Full);
        let again = bar(Edge::Left, Length::Floating);
        let placed = place_all(&[top, left, again], SCREEN, &[], |_| 0, 0);
        assert_eq!(placed.len(), 2, "one bar per side");
        assert_eq!(placed[1].frame.y, 54);
        assert_eq!(placed[1].frame.height, 1440 - 54);
        let room = Room::of(&placed);
        assert_eq!(
            room,
            Room {
                top: 54,
                left: 54,
                ..Room::default()
            }
        );
        assert_eq!(
            room.work_area(SCREEN),
            Rect {
                x: 54,
                y: 54,
                width: 2506,
                height: 1386
            }
        );
    }

    #[test]
    fn a_desktop_that_cannot_place_side_bars_says_why_it_falls_back() {
        let gnome = Desktop {
            any_edge: false,
            name: "GNOME on Wayland",
        };
        let reason = fallback_reason(&[bar(Edge::Outer, Length::Full)], gnome).unwrap();
        assert!(reason.starts_with("GNOME on Wayland can only show"));
        assert_eq!(
            fallback_reason(&[bar(Edge::Top, Length::Floating)], gnome),
            None
        );
        let layer_shell = Desktop {
            any_edge: true,
            name: "Sway",
        };
        assert_eq!(
            fallback_reason(&[bar(Edge::Left, Length::Full)], layer_shell),
            None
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
        assert!(unplaced_reason(&[start], &[Side::Top]).is_some());
        assert!(unplaced_reason(&[bar(Edge::Left, Length::Fit)], &[Side::Left]).is_some());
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

    #[test]
    fn side_bars_stack_their_content() {
        assert_eq!(
            stacked_clock("09", "41"),
            ["09".to_string(), "41".to_string()]
        );
        assert_eq!(stacked_value("42 %", 3), "42%");
    }
}
