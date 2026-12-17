use super::super::appbar::{self, ScreenRect};
use super::super::island::Drawn;
use super::super::layout::{Frame, Layout, Reservation};
use super::super::panels::OpenPanel;
use crate::tiling::Rect;
use crate::x11_displays::Strut;

pub(in crate::bar) fn to_frame(bounds: Rect, desktop_height: i32, scale: f64) -> Frame {
    Frame {
        x: f64::from(bounds.x) / scale,
        y: f64::from(desktop_height - bounds.bottom()) / scale,
        width: f64::from(bounds.width) / scale,
        height: f64::from(bounds.height) / scale,
    }
}

pub(in crate::bar) fn to_bounds(frame: Frame, desktop_height: i32, scale: f64) -> Rect {
    let width = (frame.width * scale).round() as i32;
    let height = (frame.height * scale).round() as i32;
    let x = (frame.x * scale).round() as i32;
    let y = desktop_height - (frame.y * scale).round() as i32 - height;
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub(in crate::bar) fn area_for_bar(display: Rect, clear: Rect) -> Rect {
    Rect {
        height: display.bottom() - clear.y,
        ..clear
    }
}

pub(super) fn strut_for(
    display: Rect,
    others: &[Rect],
    (desktop_width, desktop_height): (i32, i32),
    reservation: Reservation,
) -> Option<Strut> {
    let across = |other: &Rect| other.x < display.right() && other.right() > display.x;
    let down = |other: &Rect| other.y < display.bottom() && other.bottom() > display.y;
    let above = |other: &Rect| across(other) && other.bottom() <= display.y;
    let left_of = |other: &Rect| down(other) && other.right() <= display.x;
    let right_of = |other: &Rect| down(other) && other.x >= display.right();
    let below = |other: &Rect| across(other) && other.y >= display.bottom();
    let clamp = |value: i32| value.max(0) as u32;
    let rows = (clamp(display.y), clamp(display.bottom() - 1));
    let columns = (clamp(display.x), clamp(display.right() - 1));
    let mut strut = [0; 12];
    if let Some(edge) = reservation.top.filter(|_| !others.iter().any(above)) {
        strut[2] = clamp(edge);
        (strut[8], strut[9]) = columns;
    }
    if let Some(edge) = reservation.left.filter(|_| !others.iter().any(left_of)) {
        strut[0] = clamp(edge);
        (strut[4], strut[5]) = rows;
    }
    if let Some(edge) = reservation.right.filter(|_| !others.iter().any(right_of)) {
        strut[1] = clamp(desktop_width - edge);
        (strut[6], strut[7]) = rows;
    }
    if let Some(edge) = reservation.bottom.filter(|_| !others.iter().any(below)) {
        strut[3] = clamp(desktop_height - edge);
        (strut[10], strut[11]) = columns;
    }
    strut[..4].iter().any(|side| *side > 0).then_some(strut)
}

pub(super) fn scale_reservation(reservation: Reservation, scale: f64) -> Reservation {
    let px = |value: i32| (f64::from(value) * scale).round() as i32;
    Reservation {
        top: reservation.top.map(px),
        left: reservation.left.map(px),
        right: reservation.right.map(px),
        bottom: reservation.bottom.map(px),
    }
}

pub(in crate::bar) struct Shape<'a> {
    pub layout: Layout,
    pub closed: Rect,
    pub scale: f64,
    pub panel: Option<&'a OpenPanel>,
    pub card_start: Option<f64>,
    pub bench: bool,
    pub tab: Option<(f64, f64, f64)>,
    /// The parts of the bar the page drew, spans along it in points:
    /// `(left, right)`, or `(top, bottom)` on a rail; empty when the whole
    /// row takes clicks.
    pub parts: &'a [(f64, f64)],
    pub island: Option<Option<&'a Drawn>>,
}

pub(in crate::bar) fn hits(window: Rect, shape: &Shape<'_>) -> Vec<Rect> {
    let sized = |bounds: Rect| ScreenRect {
        left: 0,
        top: 0,
        right: bounds.width,
        bottom: bounds.height,
    };
    if let (Some(drawn), Some(panel)) = (shape.island, shape.panel) {
        let rects = appbar::island_open_hits(
            shape.layout,
            sized(window),
            sized(shape.closed),
            shape.scale,
            panel,
            shape.parts,
            drawn,
        );
        return rects
            .into_iter()
            .map(|hit| Rect {
                x: hit.left,
                y: hit.top,
                width: hit.width().max(0),
                height: hit.height().max(0),
            })
            .collect();
    }
    let rects = appbar::hit_rects(
        shape.layout,
        sized(window),
        sized(shape.closed),
        shape.scale,
        shape.panel,
        shape.card_start,
        shape.bench,
    )
    .unwrap_or_else(|| vec![sized(window)]);
    let rects = match shape.tab.filter(|_| shape.layout == Layout::NotchTab) {
        Some(tab) => appbar::tab_hits(rects, tab, shape.scale),
        None if appbar::narrows_to_parts(shape.layout) => {
            appbar::part_hits(rects, shape.parts, shape.scale, shape.layout.is_rail())
        }
        None => rects,
    };
    rects
        .into_iter()
        .map(|hit| Rect {
            x: hit.left,
            y: hit.top,
            width: hit.width().max(0),
            height: hit.height().max(0),
        })
        .collect()
}

pub(super) fn painted(
    window: Rect,
    hits: &[Rect],
    notice: Option<appbar::NoticeCard>,
    scale: f64,
) -> Vec<Rect> {
    let room = ScreenRect {
        left: 0,
        top: 0,
        right: window.width,
        bottom: window.height,
    };
    let notice = notice
        .map(|card| appbar::notice_area(card, room, scale))
        .map(|area| Rect {
            x: area.left,
            y: area.top,
            width: area.width().max(0),
            height: area.height().max(0),
        });
    hits.iter().copied().chain(notice).collect()
}

pub(super) fn takes_click(window: Rect, hits: &[Rect], (x, y): (i32, i32)) -> bool {
    hits.iter()
        .any(|hit| hit.contains(x - window.x, y - window.y))
}

pub(in crate::bar) fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect {
        x,
        y,
        width: a.right().max(b.right()) - x,
        height: a.bottom().max(b.bottom()) - y,
    }
}

pub(in crate::bar) fn clamp_to(bounds: Rect, area: Option<Rect>) -> Rect {
    let Some(area) = area else {
        return bounds;
    };
    let width = bounds.width.min(area.width);
    let height = bounds.height.min(area.height);
    Rect {
        x: bounds.x.clamp(area.x, area.right() - width),
        y: bounds.y.clamp(area.y, area.bottom() - height),
        width,
        height,
    }
}

pub(super) fn holds_centre(display: Rect, window: Rect) -> bool {
    let (x, y) = window.centre();
    display.contains(x, y)
}

pub(super) fn has_fullscreen(display: Rect, windows: &[Rect]) -> bool {
    windows.iter().any(|window| holds_centre(display, *window))
}

#[cfg(test)]
mod tests {
    use super::super::super::layout::{self, Geometry};
    use super::super::super::panels::PanelId;
    use super::super::super::placement::detail_frame;
    use super::*;

    #[test]
    fn an_east_rail_reserves_the_desktop_s_right_edge() {
        let east = Rect {
            x: 1280,
            y: 0,
            width: 1280,
            height: 800,
        };
        let west = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let strut = strut_for(
            east,
            &[west],
            (2560, 800),
            Reservation {
                right: Some(2508),
                ..Reservation::default()
            },
        )
        .expect("the east rail reserves its edge");
        assert_eq!(strut[1], 52);
        assert_eq!((strut[6], strut[7]), (0, 799));
        assert_eq!(strut[0], 0, "and not the side facing the west display");
    }

    #[test]
    fn a_top_and_a_bottom_bar_on_one_display_each_reserve_their_own_edge() {
        let one = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let top = strut_for(
            one,
            &[],
            (1280, 800),
            Reservation {
                top: Some(32),
                ..Reservation::default()
            },
        )
        .expect("the top bar reserves the top");
        assert_eq!((top[2], top[3]), (32, 0));
        assert_eq!((top[8], top[9]), (0, 1279));
        let bottom = strut_for(
            one,
            &[],
            (1280, 800),
            Reservation {
                bottom: Some(800 - 60),
                ..Reservation::default()
            },
        )
        .expect("the bottom bar reserves the bottom");
        assert_eq!((bottom[2], bottom[3]), (0, 60));
        assert_eq!((bottom[10], bottom[11]), (0, 1279));
    }

    const LEFT: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    const RIGHT: Rect = Rect {
        x: 1920,
        y: 0,
        width: 1280,
        height: 1024,
    };
    const BELOW: Rect = Rect {
        x: 0,
        y: 1080,
        width: 1920,
        height: 1080,
    };

    fn top(edge: i32) -> Reservation {
        Reservation {
            top: Some(edge),
            ..Reservation::default()
        }
    }

    #[test]
    fn frames_round_trip_between_x11_and_shared_coordinates() {
        let bar = Rect {
            x: 1920,
            y: 0,
            width: 1280,
            height: 38,
        };
        let frame = to_frame(bar, 1080, 1.0);
        assert_eq!(frame.y, 1042.0);
        assert_eq!(to_bounds(frame, 1080, 1.0), bar);
        let scaled = to_frame(bar, 1080, 2.0);
        assert_eq!(scaled.height, 19.0);
        assert_eq!(to_bounds(scaled, 1080, 2.0), bar);
    }

    #[test]
    fn a_bar_sits_below_the_desktops_own_panel_and_reserves_both() {
        let clear = Rect {
            y: 28,
            height: 1012,
            ..LEFT
        };
        let full = to_frame(area_for_bar(LEFT, clear), 1080, 1.0);
        let visible = to_frame(clear, 1080, 1.0);
        let place = |kind| layout::geometry_with_row(kind, full, visible, 0.0, 1080.0, 40.0);
        let Geometry { frame, reservation } = place(Layout::Full);
        let bar = to_bounds(frame, 1080, 1.0);
        assert_eq!(bar.y, 28);
        assert_eq!(reservation.top, Some(bar.bottom()));
        let rail = to_bounds(place(Layout::RailLeft).frame, 1080, 1.0);
        assert_eq!((rail.y, rail.bottom()), (28, 1040));
    }

    #[test]
    fn a_bar_on_the_top_edge_of_the_desktop_sets_a_strut_for_its_own_display() {
        let strut = strut_for(RIGHT, &[LEFT], (3200, 1080), top(38)).expect("a top edge strut");
        assert_eq!(strut[2], 38);
        assert_eq!((strut[8], strut[9]), (1920, 3199));
    }

    #[test]
    fn a_bar_under_another_display_leaves_the_space_to_tiling() {
        assert_eq!(strut_for(BELOW, &[LEFT], (1920, 2160), top(1118)), None);
    }

    #[test]
    fn a_bottom_bar_sets_a_bottom_strut_for_its_own_display() {
        let bottom = Reservation {
            bottom: Some(1080 - 44),
            ..Reservation::default()
        };
        let strut = strut_for(LEFT, &[RIGHT], (3200, 1080), bottom).expect("a bottom strut");
        assert_eq!(strut[3], 44);
        assert_eq!((strut[10], strut[11]), (0, 1919));
    }

    #[test]
    fn side_bars_set_struts_only_on_outer_edges() {
        let left = Reservation {
            left: Some(1920 + 48),
            ..Reservation::default()
        };
        assert_eq!(strut_for(RIGHT, &[LEFT], (3200, 1080), left), None);
        let right = Reservation {
            right: Some(3200 - 48),
            ..Reservation::default()
        };
        let strut = strut_for(RIGHT, &[LEFT], (3200, 1080), right).expect("a right edge strut");
        assert_eq!(strut[1], 48);
        assert_eq!((strut[6], strut[7]), (0, 1023));
    }

    fn open(layout: Layout, closed: Rect, display: Rect, id: PanelId) -> (Rect, OpenPanel) {
        let frame = |bounds| to_frame(bounds, 1080, 1.0);
        let (opened, panel) =
            detail_frame(frame(closed), frame(display), layout, id, 1, 1, Some(200.0));
        (to_bounds(opened, 1080, 1.0), panel)
    }

    fn shape(layout: Layout, closed: Rect) -> Shape<'static> {
        Shape {
            layout,
            closed,
            scale: 1.0,
            panel: None,
            card_start: None,
            bench: false,
            tab: None,
            parts: &[],
            island: None,
        }
    }

    #[test]
    fn clicks_beside_an_open_panel_reach_the_app_beneath() {
        let closed = Rect { height: 38, ..LEFT };
        let (window, panel) = open(Layout::Full, closed, LEFT, PanelId::Clock);
        let hits = hits(
            window,
            &Shape {
                panel: Some(&panel),
                card_start: Some(1500.0),
                ..shape(Layout::Full, closed)
            },
        );
        assert!(takes_click(window, &hits, (5, 10)));
        assert!(takes_click(window, &hits, (1600, 120)));
        assert!(!takes_click(window, &hits, (200, 120)));
        assert!(!takes_click(window, &hits, (1600, 700)));
    }

    #[test]
    fn clicks_pass_through_the_shadow_room_under_a_capsule_row() {
        let closed = Rect { height: 62, ..LEFT };
        let hits = hits(closed, &shape(Layout::Capsules, closed));
        assert!(takes_click(closed, &hits, (600, 37)));
        assert!(!takes_click(closed, &hits, (600, 38)));
    }

    #[test]
    fn a_rails_workspace_tab_takes_clicks_only_where_it_is_drawn() {
        let window = Rect {
            x: 560,
            width: 800,
            height: 38,
            ..LEFT
        };
        let hits = hits(
            window,
            &Shape {
                tab: Some((300.0, 200.0, 30.0)),
                parts: &[],
                ..shape(Layout::NotchTab, window)
            },
        );
        assert!(takes_click(window, &hits, (560 + 300, 10)));
        assert!(!takes_click(window, &hits, (560 + 299, 10)));
        assert!(!takes_click(window, &hits, (560 + 310, 31)));
    }

    #[test]
    fn clicks_beside_a_pill_or_between_islands_reach_the_app_beneath() {
        // Pill's row across the top: 6 + 32 + 8 points and 24 of shadow.
        let closed = Rect { height: 70, ..LEFT };
        let pill = hits(
            closed,
            &Shape {
                parts: &[(700.0, 1100.0)],
                ..shape(Layout::Capsules, closed)
            },
        );
        assert!(takes_click(closed, &pill, (800, 20)), "on the pill");
        assert!(!takes_click(closed, &pill, (300, 20)), "beside it");
        assert!(!takes_click(closed, &pill, (800, 60)), "its shadow");
        let bottom = Rect { y: 1010, ..closed };
        let islands = hits(
            bottom,
            &Shape {
                parts: &[(8.0, 380.0), (800.0, 1000.0), (1500.0, 1912.0)],
                ..shape(Layout::Bottom, bottom)
            },
        );
        assert!(
            takes_click(bottom, &islands, (900, 1060)),
            "on the middle island"
        );
        assert!(
            !takes_click(bottom, &islands, (600, 1060)),
            "between islands"
        );
        let tab = hits(
            closed,
            &Shape {
                parts: &[(700.0, 1100.0)],
                ..shape(Layout::Full, closed)
            },
        );
        assert!(
            takes_click(closed, &tab, (300, 20)),
            "a full-length bar keeps its row"
        );
    }

    #[test]
    fn a_fullscreen_app_keeps_its_bar_hidden_while_another_display_has_focus() {
        let fullscreen = [LEFT];
        assert!(has_fullscreen(LEFT, &fullscreen));
        assert!(!has_fullscreen(RIGHT, &fullscreen));
        assert!(has_fullscreen(RIGHT, &[LEFT, RIGHT]));
        assert!(!has_fullscreen(LEFT, &[]));
    }

    #[test]
    fn a_right_rail_panel_stays_on_its_display() {
        let display = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let wide = Rect {
            x: 822,
            y: 0,
            width: 800,
            height: 800,
        };
        let kept = clamp_to(wide, Some(display));
        assert_eq!(kept.right(), 1280);
        assert_eq!(kept.width, 800);
        let rail = Rect {
            x: 1232,
            y: 0,
            width: 48,
            height: 800,
        };
        assert_eq!(clamp_to(rail, Some(display)), rail);
        assert_eq!(clamp_to(wide, None), wide);
    }
}
