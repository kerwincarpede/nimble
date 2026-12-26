use std::collections::BTreeMap;

use super::tree::{Rect, WindowId};

const STEP: i32 = 25;
const LEAST: i32 = 200;
const REMEMBERED: usize = 200;
const MOVED: i32 = 8;

type Side = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snap {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    MiddleThird,
    RightThird,
    LeftTwoThirds,
    RightTwoThirds,
    Maximise,
    Centre,
    Shrink,
    Grow,
    Restore,
    PreviousDisplay,
    NextDisplay,
}

pub(crate) const NAMES: [(&str, Snap); 20] = [
    ("left", Snap::LeftHalf),
    ("right", Snap::RightHalf),
    ("top", Snap::TopHalf),
    ("bottom", Snap::BottomHalf),
    ("top-left", Snap::TopLeft),
    ("top-right", Snap::TopRight),
    ("bottom-left", Snap::BottomLeft),
    ("bottom-right", Snap::BottomRight),
    ("left-third", Snap::LeftThird),
    ("middle-third", Snap::MiddleThird),
    ("right-third", Snap::RightThird),
    ("left-two-thirds", Snap::LeftTwoThirds),
    ("right-two-thirds", Snap::RightTwoThirds),
    ("maximise", Snap::Maximise),
    ("centre", Snap::Centre),
    ("shrink", Snap::Shrink),
    ("grow", Snap::Grow),
    ("restore", Snap::Restore),
    ("previous-display", Snap::PreviousDisplay),
    ("next-display", Snap::NextDisplay),
];

impl Snap {
    pub fn parse(name: &str) -> Option<Self> {
        NAMES
            .iter()
            .find_map(|(known, snap)| (*known == name).then_some(*snap))
    }

    pub fn frame(self, from: Rect, area: Rect) -> Option<Rect> {
        let part = |x: (i32, i32, i32), y: (i32, i32, i32)| {
            let cut = |start: i32, length: i32, (first, last, of): (i32, i32, i32)| {
                let at = |n: i32| start + (i64::from(length) * i64::from(n) / i64::from(of)) as i32;
                (at(first), at(last) - at(first))
            };
            let (x, width) = cut(area.x, area.width, x);
            let (y, height) = cut(area.y, area.height, y);
            Rect {
                x,
                y,
                width,
                height,
            }
        };
        const ALL: (i32, i32, i32) = (0, 1, 1);
        const FIRST: (i32, i32, i32) = (0, 1, 2);
        const LAST: (i32, i32, i32) = (1, 2, 2);
        Some(match self {
            Self::LeftHalf => part(FIRST, ALL),
            Self::RightHalf => part(LAST, ALL),
            Self::TopHalf => part(ALL, FIRST),
            Self::BottomHalf => part(ALL, LAST),
            Self::TopLeft => part(FIRST, FIRST),
            Self::TopRight => part(LAST, FIRST),
            Self::BottomLeft => part(FIRST, LAST),
            Self::BottomRight => part(LAST, LAST),
            Self::LeftThird => part((0, 1, 3), ALL),
            Self::MiddleThird => part((1, 2, 3), ALL),
            Self::RightThird => part((2, 3, 3), ALL),
            Self::LeftTwoThirds => part((0, 2, 3), ALL),
            Self::RightTwoThirds => part((1, 3, 3), ALL),
            Self::Maximise => area,
            Self::Centre => {
                let (width, height) = (from.width.min(area.width), from.height.min(area.height));
                Rect {
                    x: area.x + (area.width - width) / 2,
                    y: area.y + (area.height - height) / 2,
                    width,
                    height,
                }
            }
            Self::Grow => resized(from, area, STEP),
            Self::Shrink => resized(from, area, -STEP),
            Self::Restore | Self::PreviousDisplay | Self::NextDisplay => return None,
        })
    }

    pub fn corrected(self, from: Rect, asked: Rect, settled: Rect, area: Rect) -> Option<Rect> {
        if (settled.x - asked.x).abs() > MOVED || (settled.y - asked.y).abs() > MOVED {
            return None;
        }
        let resizes = matches!(self, Self::Shrink | Self::Grow);
        let place = |from: Side, asked: Side, (start, length): Side, (low, room): Side| {
            let (around, across) = if resizes && length != asked.1 {
                from
            } else if length > asked.1 {
                asked
            } else {
                return start;
            };
            let start = around + across / 2 - length / 2;
            start.clamp(low, low + (room - length).max(0))
        };
        let [from, asked, now, area] =
            [from, asked, settled, area].map(|rect| ((rect.x, rect.width), (rect.y, rect.height)));
        let kept = Rect {
            x: place(from.0, asked.0, now.0, area.0),
            y: place(from.1, asked.1, now.1, area.1),
            ..settled
        };
        (kept != settled).then_some(kept)
    }
}

fn resized(from: Rect, area: Rect, step: i32) -> Rect {
    let side = |start: i32, length: i32, low: i32, room: i32| {
        let next = (length + 2 * step).clamp(LEAST.min(length).min(room), room);
        let start = start - (next - length) / 2;
        (start.clamp(low, low + room - next), next)
    };
    let (x, width) = side(from.x, from.width, area.x, area.width);
    let (y, height) = side(from.y, from.height, area.y, area.height);
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn carry(frame: Rect, from: Rect, to: Rect) -> Rect {
    let scale = |value: i32, from: i32, to: i32| {
        (i64::from(value) * i64::from(to) / i64::from(from.max(1))) as i32
    };
    let width = scale(frame.width, from.width, to.width).clamp(1, to.width.max(1));
    let height = scale(frame.height, from.height, to.height).clamp(1, to.height.max(1));
    let x = to.x + scale(frame.x - from.x, from.width, to.width);
    let y = to.y + scale(frame.y - from.y, from.height, to.height);
    Rect {
        x: x.clamp(to.x, to.x + (to.width - width).max(0)),
        y: y.clamp(to.y, to.y + (to.height - height).max(0)),
        width,
        height,
    }
}

struct Snapped {
    original: Rect,
    asked: Rect,
    settled: Rect,
}

#[derive(Default)]
pub struct Originals(BTreeMap<WindowId, Snapped>);

impl Originals {
    pub fn snapped(&mut self, id: WindowId, from: Rect, asked: Rect, settled: Rect) {
        let original = match self.0.get(&id) {
            Some(last)
                if near(last.asked, from)
                    || near(last.settled, from)
                    || held_bigger(last.asked, from) =>
            {
                last.original
            }
            _ => from,
        };
        if self.0.len() >= REMEMBERED && !self.0.contains_key(&id) {
            self.0.pop_first();
        }
        self.0.insert(
            id,
            Snapped {
                original,
                asked,
                settled,
            },
        );
    }

    pub fn moved(&mut self, id: WindowId, settled: Rect) {
        if let Some(last) = self.0.get_mut(&id) {
            last.settled = settled;
        }
    }

    pub fn within_limits(&self, id: WindowId, from: Rect, to: Rect) -> Rect {
        let Some(last) = self.0.get(&id) else {
            return to;
        };
        let side = |from: Side, to: Side, asked: i32, settled: i32| {
            let refused = from.1 == settled
                && ((asked <= to.1 && to.1 < settled) || (settled < to.1 && to.1 <= asked));
            if refused { from } else { to }
        };
        let (x, width) = side(
            (from.x, from.width),
            (to.x, to.width),
            last.asked.width,
            last.settled.width,
        );
        let (y, height) = side(
            (from.y, from.height),
            (to.y, to.height),
            last.asked.height,
            last.settled.height,
        );
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    pub fn original(&self, id: WindowId) -> Option<Rect> {
        self.0.get(&id).map(|snapped| snapped.original)
    }

    pub fn forget(&mut self, id: WindowId) {
        self.0.remove(&id);
    }

    pub fn retain(&mut self, open: impl Fn(WindowId) -> bool) {
        self.0.retain(|id, _| open(*id));
    }
}

const CLOSE: i32 = 24;

fn held_bigger(asked: Rect, now: Rect) -> bool {
    (asked.x - now.x).abs() <= CLOSE
        && (asked.y - now.y).abs() <= CLOSE
        && now.width >= asked.width - CLOSE
        && now.height >= asked.height - CLOSE
}

fn near(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() <= CLOSE
        && (a.y - b.y).abs() <= CLOSE
        && (a.width - b.width).abs() <= CLOSE
        && (a.height - b.height).abs() <= CLOSE
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 100,
        y: 30,
        width: 1000,
        height: 701,
    };
    const FROM: Rect = Rect {
        x: 200,
        y: 100,
        width: 400,
        height: 300,
    };

    fn at(snap: &str) -> Rect {
        Snap::parse(snap).unwrap().frame(FROM, AREA).unwrap()
    }

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn parts_share_their_edges_and_fill_the_display() {
        assert_eq!(at("left"), rect(100, 30, 500, 701));
        assert_eq!(at("right"), rect(600, 30, 500, 701));
        assert_eq!(at("top"), rect(100, 30, 1000, 350));
        assert_eq!(at("bottom"), rect(100, 380, 1000, 351));
        assert_eq!(at("top-left"), rect(100, 30, 500, 350));
        assert_eq!(at("bottom-right"), rect(600, 380, 500, 351));
        assert_eq!(at("left-third"), rect(100, 30, 333, 701));
        assert_eq!(at("middle-third"), rect(433, 30, 333, 701));
        assert_eq!(at("right-third"), rect(766, 30, 334, 701));
        assert_eq!(at("left-two-thirds"), rect(100, 30, 666, 701));
        assert_eq!(at("right-two-thirds"), rect(433, 30, 667, 701));
        assert_eq!(at("maximise"), AREA);
        assert_eq!(at("centre"), rect(400, 230, 400, 300));
    }

    #[test]
    fn growing_stops_at_the_display_and_shrinking_at_a_usable_size() {
        assert_eq!(at("grow"), rect(175, 75, 450, 350));
        assert_eq!(at("shrink"), rect(225, 125, 350, 250));
        assert_eq!(Snap::Grow.frame(AREA, AREA), Some(AREA));
        let small = rect(300, 300, 210, 180);
        let next = Snap::Shrink.frame(small, AREA).unwrap();
        assert_eq!(next, rect(305, 300, 200, 180));
        assert_eq!(Snap::Shrink.frame(next, AREA), Some(next));
    }

    #[test]
    fn a_display_move_keeps_the_part_of_the_display() {
        let other = rect(1100, 0, 2000, 1402);
        assert_eq!(carry(at("right"), AREA, other), rect(2100, 0, 1000, 1402));
    }

    #[test]
    fn restore_goes_back_to_before_the_first_snap_unless_the_window_was_moved() {
        let mut originals = Originals::default();
        originals.snapped(1, FROM, at("left"), at("left"));
        originals.snapped(1, at("left"), at("right"), at("right"));
        assert_eq!(originals.original(1), Some(FROM));
        originals.forget(1);
        assert_eq!(originals.original(1), None);
        originals.snapped(1, FROM, at("left"), at("left"));
        let dragged = rect(500, 400, 300, 300);
        originals.snapped(1, dragged, at("left"), at("left"));
        assert_eq!(originals.original(1), Some(dragged));
        originals.forget(1);
        originals.snapped(1, FROM, at("left"), at("left"));
        originals.retain(|id| id != 1);
        assert_eq!(originals.original(1), None);
    }

    #[test]
    fn a_window_that_refuses_the_size_still_restores_to_before_the_first_snap() {
        let mut originals = Originals::default();
        let wide = |snap: &str| Rect {
            width: 500,
            ..at(snap)
        };
        originals.snapped(1, FROM, at("left-third"), FROM);
        originals.snapped(
            1,
            wide("left-third"),
            at("right-third"),
            rect(600, 30, 500, 701),
        );
        originals.snapped(1, rect(600, 30, 500, 701), at("left"), at("left"));
        assert_eq!(originals.original(1), Some(FROM));
        originals.forget(1);
    }

    #[test]
    fn every_name_reads_back() {
        for (name, snap) in NAMES {
            assert_eq!(Snap::parse(name), Some(snap));
        }
        assert_eq!(Snap::parse("middle"), None);
    }

    #[test]
    fn a_refused_size_keeps_the_window_against_its_edge_or_round_its_centre() {
        let corrected =
            |snap: Snap, asked: Rect, settled: Rect| snap.corrected(FROM, asked, settled, AREA);
        let right = at("right-third");
        let wide = Rect {
            width: 600,
            ..right
        };
        assert_eq!(
            corrected(Snap::RightThird, right, wide),
            Some(rect(500, 30, 600, 701))
        );
        assert_eq!(corrected(Snap::RightThird, right, right), None);
        let stale = rect(200, 100, 600, 300);
        assert_eq!(corrected(Snap::RightThird, right, stale), None);
        let narrow = Rect {
            width: 300,
            ..right
        };
        assert_eq!(corrected(Snap::RightThird, right, narrow), None);

        let smaller = at("shrink");
        let refused = Rect {
            width: 400,
            ..smaller
        };
        assert_eq!(
            corrected(Snap::Shrink, smaller, refused),
            Some(rect(200, 125, 400, 250))
        );
        let larger = at("grow");
        let refused = Rect {
            width: 400,
            ..larger
        };
        assert_eq!(
            corrected(Snap::Grow, larger, refused),
            Some(rect(200, 75, 400, 350))
        );
    }

    #[test]
    fn a_size_the_app_just_refused_is_not_asked_for_again() {
        let mut originals = Originals::default();
        let smaller = at("shrink");
        assert_eq!(originals.within_limits(1, FROM, smaller), smaller);
        let settled = rect(200, 125, 400, 250);
        originals.snapped(1, FROM, smaller, settled);
        let next = Snap::Shrink.frame(settled, AREA).unwrap();
        assert_eq!(
            originals.within_limits(1, settled, next),
            rect(200, 150, 400, 200)
        );
        let larger = Snap::Grow.frame(settled, AREA).unwrap();
        assert_eq!(originals.within_limits(1, settled, larger), larger);
    }
}
