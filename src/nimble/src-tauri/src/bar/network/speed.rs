use std::time::{Duration, Instant};

use serde::Serialize;

const SHORTEST: Duration = Duration::from_millis(800);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Counters {
    pub interface: String,
    pub received: u64,
    pub sent: u64,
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
            && last.interface == counters.interface
            && last.received <= counters.received
            && last.sent <= counters.sent
        {
            let elapsed = now.saturating_duration_since(*at);
            if elapsed < SHORTEST {
                return self.speed;
            }
            let per_second =
                |before: u64, after: u64| ((after - before) as f64 / elapsed.as_secs_f64()) as u64;
            self.speed = Some(Speed {
                download: per_second(last.received, counters.received),
                upload: per_second(last.sent, counters.sent),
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
        })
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
