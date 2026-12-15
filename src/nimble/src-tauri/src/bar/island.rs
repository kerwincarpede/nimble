#![cfg_attr(
    not(any(target_os = "macos", target_os = "linux", target_os = "windows")),
    allow(dead_code)
)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Deserialize;

use super::layout::Frame;

pub(super) const MOST_DRAWN: usize = 8;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FitPhase {
    #[default]
    Measured,
    Grow,
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    pub height: f64,
    pub phase: FitPhase,
    pub seq: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DrawnRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Drawn {
    pub session: u64,
    pub rects: Vec<DrawnRect>,
}

pub(super) fn checked_drawn(rects: Vec<(f64, f64, f64, f64)>) -> Result<Vec<DrawnRect>, String> {
    if rects.len() > MOST_DRAWN {
        return Err("An island draws at most eight parts.".into());
    }
    rects
        .into_iter()
        .map(|(x, y, width, height)| {
            if [x, y, width, height].iter().all(|value| value.is_finite())
                && width >= 0.0
                && height >= 0.0
            {
                Ok(DrawnRect {
                    x,
                    y,
                    width,
                    height,
                })
            } else {
                Err("Each drawn part must have a place and a size.".to_owned())
            }
        })
        .collect()
}

#[derive(Debug, Default)]
pub(super) struct Sequence(BTreeMap<String, (u64, u64)>);

impl Sequence {
    pub(super) fn accept(&mut self, label: &str, session: u64, seq: u64) -> bool {
        match self.0.get(label) {
            Some(&(last_session, last)) if last_session == session && seq <= last => false,
            Some(&(last_session, _)) if last_session > session => false,
            _ => {
                self.0.insert(label.to_owned(), (session, seq));
                true
            }
        }
    }
}

static FITS: Mutex<Sequence> = Mutex::new(Sequence(BTreeMap::new()));
static DRAWS: Mutex<Sequence> = Mutex::new(Sequence(BTreeMap::new()));

pub(super) fn fresh_fit(label: &str, session: u64, seq: Option<u64>) -> bool {
    seq.is_none_or(|seq| {
        FITS.lock()
            .unwrap_or_else(|p| p.into_inner())
            .accept(label, session, seq)
    })
}

pub(super) fn fresh_drawing(label: &str, session: u64, seq: u64) -> bool {
    DRAWS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .accept(label, session, seq)
}

pub(super) fn fitted_island_frame(
    current: Option<Frame>,
    computed: Frame,
    phase: FitPhase,
) -> Frame {
    match (current, phase) {
        (Some(current), FitPhase::Grow) => super::placement::switching_frame(current, computed),
        _ => computed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(y: f64, height: f64) -> Frame {
        Frame {
            x: 0.0,
            y,
            width: 1512.0,
            height,
        }
    }

    #[test]
    fn only_the_latest_measurement_of_a_session_counts() {
        let mut seen = Sequence::default();
        assert!(seen.accept("bar", 4, 2));
        assert!(!seen.accept("bar", 4, 1), "a late earlier measurement");
        assert!(!seen.accept("bar", 4, 2), "the same one twice");
        assert!(seen.accept("bar", 4, 3));
        assert!(!seen.accept("bar", 3, 9), "a session already replaced");
        assert!(seen.accept("bar", 5, 1), "a new session starts again");
        assert!(seen.accept("other", 1, 1));
    }

    #[test]
    fn a_growing_fit_keeps_the_room_a_switch_needs_and_only_a_settled_one_shrinks() {
        let overview = frame(300.0, 682.0);
        let capped = frame(386.0, 596.0);
        assert_eq!(
            fitted_island_frame(Some(overview), capped, FitPhase::Grow),
            overview
        );
        assert_eq!(
            fitted_island_frame(Some(overview), capped, FitPhase::Settled),
            capped
        );
        let taller = frame(100.0, 882.0);
        assert_eq!(
            fitted_island_frame(Some(overview), taller, FitPhase::Grow),
            taller
        );
        assert_eq!(fitted_island_frame(None, capped, FitPhase::Grow), capped);
    }

    #[test]
    fn drawn_parts_must_be_real_rectangles() {
        assert_eq!(
            checked_drawn(vec![(1.0, 2.0, 3.0, 4.0)]).unwrap(),
            vec![DrawnRect {
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0
            }]
        );
        assert!(checked_drawn(vec![(f64::NAN, 0.0, 1.0, 1.0)]).is_err());
        assert!(checked_drawn(vec![(0.0, 0.0, -1.0, 1.0)]).is_err());
        assert!(checked_drawn(vec![(0.0, 0.0, 1.0, 1.0); 9]).is_err());
    }
}
