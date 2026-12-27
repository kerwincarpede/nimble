use std::ops::Range;

use super::{
    Rect,
    paint::{Content, Ring, Trail},
};

const GAP: usize = 4;
const BLEED: usize = 1;
const GRAIN: f64 = 1024.0;
const LONGEST: usize = 16384;
const LENGTH_STEP: usize = 256;

pub(crate) fn covered_rows(height: i32, ring: Range<i32>) -> (i32, i32) {
    let bare_top = ring.end >= height && ring.start > 0;
    (i32::from(bare_top), (height - 1).max(1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Span {
    Start,
    Stretch,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tile {
    across: Span,
    down: Span,
}

const fn tile(across: Span, down: Span) -> Tile {
    Tile { across, down }
}

pub(crate) const TILES: [Tile; 8] = [
    tile(Span::Start, Span::Start),
    tile(Span::Stretch, Span::Start),
    tile(Span::End, Span::Start),
    tile(Span::Start, Span::Stretch),
    tile(Span::End, Span::Stretch),
    tile(Span::Start, Span::End),
    tile(Span::Stretch, Span::End),
    tile(Span::End, Span::End),
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Extent {
    pub start: f64,
    pub end: f64,
}

impl Extent {
    fn snapped(start: f64, length: f64) -> Self {
        let snap = |value: f64| (value * GRAIN).round() / GRAIN;
        Self {
            start: snap(start),
            end: snap(start + length),
        }
    }

    fn towards(self, to: Self, progress: f64) -> Self {
        Self {
            start: self.start + (to.start - self.start) * progress,
            end: self.end + (to.end - self.end) * progress,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Spot {
    pub across: Extent,
    pub down: Extent,
}

impl Spot {
    #[cfg(target_os = "windows")]
    pub(crate) fn whole(width: f64, height: f64) -> Self {
        Self {
            across: Extent::snapped(0.0, width),
            down: Extent::snapped(0.0, height),
        }
    }

    pub(crate) fn towards(self, to: Self, progress: f64) -> Self {
        Self {
            across: self.across.towards(to.across, progress),
            down: self.down.towards(to.down, progress),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    pub offset: f64,
    pub clip: Extent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bitmap {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub(crate) fn of(content: Content) -> Self {
        let (width, height) = content.size();
        let mut pixels = vec![0; width * height * 4];
        content.paint(&mut pixels, &mut Trail::zeroed(width, height));
        Self {
            width,
            height,
            pixels,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    ring: Ring,
    corner: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tiled {
    pub look: Look,
    pub spot: Spot,
}

impl Tiled {
    pub(crate) fn of(ring: Ring) -> Option<Self> {
        if !ring.spans_are_exact() {
            return None;
        }
        let frame = ring.frame();
        let spot = Spot {
            across: Extent::snapped(frame.x, frame.width),
            down: Extent::snapped(frame.y, frame.height),
        };
        let (outside, inside) = ring.reach();
        let margin = outside.ceil() as usize + 1;
        let corner = margin + inside.ceil() as usize + 1;
        let side = corner * 2 + GAP;
        let sample = |extent: Extent| {
            let start = margin as f64 + extent.start.rem_euclid(1.0);
            let end = (side - margin - 1) as f64 + extent.end.rem_euclid(1.0);
            (start, end - start)
        };
        let ((x, width), (y, height)) = (sample(spot.across), sample(spot.down));
        let fits = |extent: Extent, length: f64| extent.end - extent.start >= length;
        if !fits(spot.across, width) || !fits(spot.down, height) {
            return None;
        }
        Some(Self {
            look: Look {
                ring: ring.around(Rect {
                    x,
                    y,
                    width,
                    height,
                }),
                corner,
            },
            spot,
        })
    }
}

impl Look {
    fn side(&self) -> usize {
        self.corner * 2 + GAP
    }

    fn placed(&self, span: Span, sample: (f64, f64), at: Extent) -> Placed {
        let (corner, bleed) = (self.corner as f64, BLEED as f64);
        let first = at.start - sample.0;
        let last = at.end - (sample.0 + sample.1) + self.side() as f64;
        let (offset, start, end) = match span {
            Span::Start => (first, 0.0, corner),
            Span::Stretch => (
                first + corner - bleed,
                bleed,
                bleed + last - first - corner * 2.0,
            ),
            Span::End => (last - corner - bleed, bleed, bleed + corner),
        };
        Placed {
            offset,
            clip: Extent { start, end },
        }
    }

    pub(crate) fn place(&self, tile: Tile, spot: Spot) -> [Placed; 2] {
        let frame = self.ring.frame();
        [
            self.placed(tile.across, (frame.x, frame.width), spot.across),
            self.placed(tile.down, (frame.y, frame.height), spot.down),
        ]
    }

    pub(crate) fn lengths(&self, spots: &[Spot]) -> Option<[usize; 2]> {
        let stretched = tile(Span::Stretch, Span::Stretch);
        let mut lengths = [0; 2];
        for spot in spots {
            for (length, placed) in lengths.iter_mut().zip(self.place(stretched, *spot)) {
                let needed = placed.clip.end.ceil().max(0.0) as usize + BLEED;
                *length = needed.next_multiple_of(LENGTH_STEP).max(*length);
            }
        }
        lengths
            .iter()
            .all(|length| *length <= LONGEST)
            .then_some(lengths)
    }

    pub(crate) fn bitmaps(&self, lengths: [usize; 2]) -> [Bitmap; 8] {
        let side = self.side();
        let sheet = Bitmap::of(Content::around(side, side, self.ring)).pixels;
        let sources = |span: Span, length: usize| -> Vec<usize> {
            let edge = self.corner + BLEED;
            match span {
                Span::Start => (0..edge).collect(),
                Span::Stretch => vec![side / 2; length],
                Span::End => (side - edge..side).collect(),
            }
        };
        TILES.map(|tile| {
            let columns = sources(tile.across, lengths[0]);
            let rows = sources(tile.down, lengths[1]);
            let mut pixels = Vec::with_capacity(columns.len() * rows.len() * 4);
            for row in &rows {
                let row = &sheet[row * side * 4..][..side * 4];
                for column in &columns {
                    pixels.extend_from_slice(&row[column * 4..][..4]);
                }
            }
            Bitmap {
                width: columns.len(),
                height: rows.len(),
                pixels,
            }
        })
    }
}

pub(crate) fn ease_out(from: f64, to: f64, seconds: f64) -> [f32; 4] {
    let change = to - from;
    [
        from as f32,
        (3.0 * change / seconds) as f32,
        (-3.0 * change / seconds.powi(2)) as f32,
        (change / seconds.powi(3)) as f32,
    ]
}

pub(crate) fn eased(elapsed: f64, seconds: f64) -> f64 {
    1.0 - (1.0 - (elapsed / seconds).clamp(0.0, 1.0)).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::highlight::{HighlightSettings, HighlightState, Mark, Placement, Roundness};

    const AREA: (usize, usize) = (900, 640);

    fn state(settings: HighlightSettings, rect: Rect) -> HighlightState {
        HighlightState {
            visible: true,
            rect: Some(rect),
            settings,
            desk_color: None,
            signal: None,
            solid: false,
            moving: false,
            mark: true,
            fill: None,
            label: String::new(),
            serial: 1,
            corner_radius: None,
        }
    }

    fn settings() -> HighlightSettings {
        HighlightSettings {
            enabled: true,
            ..HighlightSettings::default()
        }
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn tiled(state: &HighlightState, scale: f64) -> Option<Tiled> {
        Tiled::of(Ring::resolve(AREA.0, AREA.1, state, scale, true, None)?)
    }

    fn composed(tiled: &Tiled) -> Vec<u8> {
        let mut screen = vec![0u8; AREA.0 * AREA.1 * 4];
        let mut covered = vec![false; AREA.0 * AREA.1];
        let bitmaps = tiled
            .look
            .bitmaps(tiled.look.lengths(&[tiled.spot]).unwrap());
        for (tile, bitmap) in TILES.into_iter().zip(bitmaps) {
            let [across, down] = tiled.look.place(tile, tiled.spot);
            for value in [across.offset, down.offset, across.clip.end, down.clip.end] {
                assert_eq!(value.fract(), 0.0, "tiles rest on whole pixels");
            }
            assert!(across.clip.end as usize <= bitmap.width);
            assert!(down.clip.end as usize <= bitmap.height);
            for row in down.clip.start as i64..down.clip.end as i64 {
                for column in across.clip.start as i64..across.clip.end as i64 {
                    let x = across.offset as i64 + column;
                    let y = down.offset as i64 + row;
                    if x < 0 || y < 0 || x >= AREA.0 as i64 || y >= AREA.1 as i64 {
                        continue;
                    }
                    let at = y as usize * AREA.0 + x as usize;
                    assert!(!covered[at], "two tiles cover {x},{y}");
                    covered[at] = true;
                    let source = (row as usize * bitmap.width + column as usize) * 4;
                    screen[at * 4..][..4].copy_from_slice(&bitmap.pixels[source..][..4]);
                }
            }
        }
        screen
    }

    fn painted(state: &HighlightState, scale: f64) -> Vec<u8> {
        let mut screen = vec![0u8; AREA.0 * AREA.1 * 4];
        crate::highlight::paint::rasterize_overlay(
            &mut screen,
            AREA.0,
            AREA.1,
            state,
            scale,
            true,
            None,
        );
        screen
    }

    #[test]
    fn the_window_never_covers_a_whole_display() {
        assert_eq!(covered_rows(1080, 100..700), (0, 1079));
        assert_eq!(covered_rows(1080, 0..700), (0, 1079));
        assert_eq!(covered_rows(1080, 100..1080), (1, 1079));
        assert_eq!(covered_rows(1080, 0..1080), (0, 1079));
    }

    #[test]
    fn the_tiles_look_just_like_the_painted_mark() {
        let marks = [(Mark::Frame, 0), (Mark::Frame, 80), (Mark::Aura, 0)];
        let places = [Placement::Outside, Placement::Center, Placement::Inside];
        let rects = [
            rect(120.0, 80.0, 400.0, 300.0),
            rect(0.0, 0.0, 480.0, 400.0),
            rect(-60.0, 90.0, 400.0, 300.0),
            rect(33.375, 21.75, 380.25, 290.875),
        ];
        for (mark, blend) in marks {
            for placement in places {
                for (width, scale) in [(1, 1.0), (2, 1.25), (3, 1.5), (6, 1.0)] {
                    for (radius, opacity) in [(0, 100), (16, 60)] {
                        for rect in rects {
                            let state = state(
                                HighlightSettings {
                                    mark,
                                    blend,
                                    placement,
                                    width,
                                    opacity,
                                    roundness: Roundness::Pixels(radius),
                                    ..settings()
                                },
                                rect,
                            );
                            let shown = composed(&tiled(&state, scale).expect("room for tiles"));
                            let worst = shown
                                .iter()
                                .zip(&painted(&state, scale))
                                .map(|(shown, painted)| shown.abs_diff(*painted))
                                .max();
                            assert!(worst <= Some(1), "{worst:?} off for {state:?} at {scale}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_window_of_another_size_needs_no_new_paint() {
        let look = |rect| tiled(&state(settings(), rect), 1.0).unwrap().look;
        let before = look(rect(20.0, 20.0, 300.0, 200.0));
        assert_eq!(before, look(rect(340.0, 60.0, 500.0, 480.0)));
        assert_ne!(before, look(rect(340.5, 60.0, 500.0, 480.0)));
    }

    #[test]
    fn the_tiles_stay_joined_on_the_way() {
        let from = tiled(&state(settings(), rect(20.0, 20.0, 300.0, 200.0)), 1.0).unwrap();
        let to = tiled(&state(settings(), rect(341.0, 63.0, 500.0, 480.0)), 1.0).unwrap();
        for step in 0..=20 {
            let spot = from.spot.towards(to.spot, f64::from(step) / 20.0);
            let edges = |span| {
                let [across, _] = to.look.place(tile(span, Span::Start), spot);
                (
                    across.offset + across.clip.start,
                    across.offset + across.clip.end,
                )
            };
            let (first, middle, last) =
                (edges(Span::Start), edges(Span::Stretch), edges(Span::End));
            assert!((first.1 - middle.0).abs() < 1e-9);
            assert!((middle.1 - last.0).abs() < 1e-9);
            assert!(middle.1 > middle.0);
        }
    }

    #[test]
    fn a_dashed_or_tiny_mark_has_no_tiles() {
        let mut paused = state(settings(), rect(20.0, 20.0, 300.0, 200.0));
        paused.signal = Some("paused");
        assert_eq!(tiled(&paused, 1.0), None);
        let tiny = state(settings(), rect(20.0, 20.0, 24.0, 200.0));
        assert_eq!(tiled(&tiny, 1.0), None);
    }

    #[test]
    fn a_stretch_longer_than_a_surface_can_be_is_refused() {
        let look = tiled(&state(settings(), rect(20.0, 20.0, 300.0, 200.0)), 1.0)
            .unwrap()
            .look;
        let wide = Spot {
            across: Extent {
                start: 0.0,
                end: 20_000.0,
            },
            down: Extent {
                start: 0.0,
                end: 200.0,
            },
        };
        assert_eq!(look.lengths(&[wide]), None);
    }

    #[test]
    fn the_curve_given_to_windows_is_the_one_nimble_reads_back() {
        let seconds = 0.14;
        let [constant, linear, square, cube] = ease_out(100.0, 740.0, seconds).map(f64::from);
        for step in 0..=14 {
            let t = f64::from(step) * 0.01;
            let shown = constant + linear * t + square * t * t + cube * t * t * t;
            let read = 100.0 + 640.0 * eased(t, seconds);
            assert!((shown - read).abs() < 0.01, "{shown} and {read} at {t}");
        }
    }
}
