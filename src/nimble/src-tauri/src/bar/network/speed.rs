use std::time::{Duration, Instant};

use serde::Serialize;

const SHORTEST: Duration = Duration::from_millis(800);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Counters {
    pub interface: String,
    pub received: u64,
    pub sent: u64,
    pub wraps_at: Option<u64>,
}

impl Counters {
    fn since(&self, last: &Self) -> Option<(u64, u64)> {
        let gained = |before: u64, after: u64| {
            after.checked_sub(before).or_else(|| {
                let wraps_at = self.wraps_at?;
                (after + wraps_at)
                    .checked_sub(before)
                    .filter(|gained| *gained < wraps_at / 2)
            })
        };
        (last.interface == self.interface).then_some(())?;
        Some((
            gained(last.received, self.received)?,
            gained(last.sent, self.sent)?,
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Speed {
    pub download: u64,
    pub upload: u64,
}

#[derive(Default)]
pub(super) struct Meter {
    last: Option<(Counters, Instant)>,
    speed: Option<Speed>,
}

impl Meter {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn measure(&mut self, counters: Option<Counters>, now: Instant) -> Option<Speed> {
        let Some(counters) = counters else {
            self.reset();
            return None;
        };
        if let Some((last, at)) = &self.last
            && let Some((received, sent)) = counters.since(last)
        {
            let elapsed = now.saturating_duration_since(*at);
            if elapsed < SHORTEST {
                return self.speed;
            }
            let per_second = |gained: u64| (gained as f64 / elapsed.as_secs_f64()) as u64;
            self.speed = Some(Speed {
                download: per_second(received),
                upload: per_second(sent),
            });
        } else {
            self.speed = None;
        }
        self.last = Some((counters, now));
        self.speed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counters(interface: &str, received: u64, sent: u64) -> Option<Counters> {
        Some(Counters {
            interface: interface.into(),
            received,
            sent,
            wraps_at: None,
        })
    }

    #[test]
    fn totals_that_wrap_at_4_gib_keep_the_speed_and_a_restart_does_not() {
        const FULL: u64 = 1 << 32;
        let wrapping = |received, sent| {
            counters("en0", received, sent).map(|counters| Counters {
                wraps_at: Some(FULL),
                ..counters
            })
        };
        let mut meter = Meter::default();
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        meter.measure(wrapping(FULL - 60_000_000, 1_000), at(0));
        assert_eq!(
            meter.measure(wrapping(40_000_000, 2_000), at(1)),
            Some(Speed {
                download: 100_000_000,
                upload: 1_000
            })
        );
        assert_eq!(
            meter.measure(wrapping(0, 0), at(2)),
            None,
            "a small total that falls has started again"
        );
    }

    #[test]
    fn measures_between_two_samples_and_starts_again_on_another_connection() {
        let mut meter = Meter::default();
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        assert_eq!(meter.measure(counters("en0", 1_000, 100), at(0.0)), None);
        let first = Some(Speed {
            download: 1_000,
            upload: 50,
        });
        assert_eq!(meter.measure(counters("en0", 3_000, 200), at(2.0)), first);
        assert_eq!(
            meter.measure(counters("en0", 90_000, 200), at(2.1)),
            first,
            "a change soon after a sample waits for the next one"
        );
        assert_eq!(
            meter.measure(counters("en0", 3_000, 200), at(3.0)),
            Some(Speed {
                download: 0,
                upload: 0
            })
        );
        assert_eq!(meter.measure(counters("en5", 9_000, 900), at(4.0)), None);
        assert_eq!(
            meter.measure(counters("en5", 10, 10), at(5.0)),
            None,
            "counters that restart give no speed"
        );
        assert_eq!(meter.measure(None, at(6.0)), None);
        assert_eq!(meter.measure(counters("en5", 20, 20), at(7.0)), None);
    }
}
