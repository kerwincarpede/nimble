// macOS uses only the settle wait; the polling helpers serve Linux and Windows.
#![cfg_attr(target_os = "macos", allow(dead_code))]

use std::time::{Duration, Instant};

pub(crate) const FIRST_STEP: Duration = Duration::from_millis(2);

#[derive(Debug, Clone)]
pub(crate) struct Backoff {
    next: Duration,
    cap: Duration,
}

impl Backoff {
    pub(crate) fn new(cap: Duration) -> Self {
        Self {
            next: FIRST_STEP.min(cap),
            cap,
        }
    }

    pub(crate) fn step(&mut self) -> Duration {
        let step = self.next;
        self.next = (self.next * 2).min(self.cap);
        step
    }
}

pub(crate) fn wait_until(ready: impl FnMut() -> bool, limit: Duration, cap: Duration) -> bool {
    wait_with(ready, limit, cap, Instant::now, std::thread::sleep)
}

pub(crate) fn holds(ready: impl FnMut() -> bool, settle: Duration, cap: Duration) -> bool {
    hold_with(ready, settle, cap, Instant::now, std::thread::sleep)
}

pub(crate) trait Clock: Send {
    fn now(&self) -> Instant;
    fn sleep(&self, step: Duration);
}

pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, step: Duration) {
        std::thread::sleep(step);
    }
}

pub(crate) struct Rest {
    pub hold: Duration,
    pub limit: Duration,
    pub poll: Duration,
}

pub(crate) fn wait_still<T: PartialEq, E>(
    clock: &dyn Clock,
    rest: &Rest,
    read: impl FnMut() -> Result<T, E>,
) -> Result<(), E> {
    wait_rest(clock, rest, None, |_| false, read)
}

#[cfg(target_os = "linux")]
pub(crate) fn wait_placed<T: PartialEq, E>(
    clock: &dyn Clock,
    rest: &Rest,
    before: &T,
    reached: impl Fn(&T) -> bool,
    read: impl FnMut() -> Result<T, E>,
) -> Result<(), E> {
    wait_rest(clock, rest, Some(before), reached, read)
}

#[cfg(target_os = "linux")]
pub(crate) fn wait_settled<T: PartialEq>(
    clock: &dyn Clock,
    rest: &Rest,
    before: &T,
    reached: impl Fn(&T) -> bool,
    astray_hold: Duration,
    read: impl Fn() -> T,
) -> bool {
    let mut since = clock.now();
    let deadline = since + rest.limit;
    let mut backoff = Backoff::new(rest.poll);
    let mut last = read();
    loop {
        let at = clock.now();
        let hold = match reached(&last) {
            true => Some(rest.hold),
            false => (last != *before).then_some(astray_hold),
        };
        if hold.is_some_and(|hold| at - since >= hold) {
            return true;
        }
        if at >= deadline {
            return false;
        }
        clock.sleep(backoff.step().min(deadline - at));
        let now = read();
        if now != last {
            last = now;
            since = clock.now();
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn wait_home<T: PartialEq, E>(
    clock: &dyn Clock,
    rest: &Rest,
    home: Option<&T>,
    hold: Duration,
    read: impl FnMut() -> Result<T, E>,
) -> Result<(), E> {
    let since = std::cell::Cell::new(None);
    let home_for_long = |now: &T| {
        if Some(now) != home {
            since.set(None);
            return false;
        }
        let at = clock.now();
        let back = since.get().unwrap_or(at);
        since.set(Some(back));
        at - back >= hold
    };
    wait_rest(clock, rest, None, home_for_long, read)
}

fn wait_rest<T: PartialEq, E>(
    clock: &dyn Clock,
    rest: &Rest,
    before: Option<&T>,
    reached: impl Fn(&T) -> bool,
    mut read: impl FnMut() -> Result<T, E>,
) -> Result<(), E> {
    let mut since = clock.now();
    let deadline = since + rest.limit;
    let mut backoff = Backoff::new(rest.poll);
    let mut last = read()?;
    loop {
        let at = clock.now();
        let started = before.is_none_or(|before| last != *before);
        if reached(&last) || (started && at - since >= rest.hold) || at >= deadline {
            return Ok(());
        }
        clock.sleep(backoff.step().min(deadline - at));
        let now = read()?;
        if now != last {
            last = now;
            since = clock.now();
        }
    }
}

fn wait_with(
    mut ready: impl FnMut() -> bool,
    limit: Duration,
    cap: Duration,
    now: impl Fn() -> Instant,
    mut sleep: impl FnMut(Duration),
) -> bool {
    let deadline = now() + limit;
    let mut backoff = Backoff::new(cap);
    loop {
        if ready() {
            return true;
        }
        let at = now();
        if at >= deadline {
            return false;
        }
        sleep(backoff.step().min(deadline - at));
    }
}

fn hold_with(
    mut ready: impl FnMut() -> bool,
    settle: Duration,
    cap: Duration,
    now: impl Fn() -> Instant,
    mut sleep: impl FnMut(Duration),
) -> bool {
    let deadline = now() + settle;
    let mut backoff = Backoff::new(cap);
    let mut at = now();
    while at < deadline {
        sleep(backoff.step().min(deadline - at));
        if !ready() {
            return false;
        }
        at = now();
    }
    true
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::cell::{Cell, RefCell};

    pub(crate) struct FakeClock {
        start: Instant,
        now: Cell<Instant>,
        sleeps: RefCell<Vec<Duration>>,
    }

    impl FakeClock {
        pub(crate) fn new() -> Self {
            let start = Instant::now();
            Self {
                start,
                now: Cell::new(start),
                sleeps: RefCell::default(),
            }
        }

        pub(crate) fn now(&self) -> Instant {
            self.now.get()
        }

        pub(crate) fn sleep(&self, step: Duration) {
            self.sleeps.borrow_mut().push(step);
            self.now.set(self.now.get() + step);
        }

        pub(crate) fn elapsed(&self) -> Duration {
            self.now.get() - self.start
        }

        pub(crate) fn sleeps(&self) -> Vec<u64> {
            self.sleeps
                .borrow()
                .iter()
                .map(|step| step.as_millis() as u64)
                .collect()
        }
    }

    impl Clock for FakeClock {
        fn now(&self) -> Instant {
            self.now()
        }

        fn sleep(&self, step: Duration) {
            self.sleep(step);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fake::FakeClock, *};
    use std::cell::Cell;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_window_that_stalls_halfway_to_its_place_is_waited_for() {
        let rest = Rest {
            hold: ms(60),
            limit: ms(600),
            poll: ms(15),
        };
        let settle = |stall: u64, lands: i32| {
            let clock = FakeClock::new();
            let position = || {
                let after = clock.elapsed().as_millis() as u64;
                match after {
                    0..10 => 0,
                    10..30 => 20,
                    _ if after < 30 + stall => 50,
                    _ => lands,
                }
            };
            let settled = wait_settled(&clock, &rest, &0, |&at| at == 100, ms(200), position);
            (settled, position(), clock.elapsed())
        };
        for stall in [0, 20, 100, 180] {
            let (settled, position, waited) = settle(stall, 100);
            assert!(settled, "{stall}");
            assert_eq!(position, 100, "{stall}");
            assert!(waited < ms(30 + stall + 60 + 30), "{stall}: {waited:?}");
        }
        let (settled, position, waited) = settle(0, 70);
        assert!(settled);
        assert_eq!(position, 70);
        assert!(waited < ms(300), "{waited:?}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_window_that_never_moves_is_reported_at_the_limit() {
        let rest = Rest {
            hold: ms(60),
            limit: ms(600),
            poll: ms(15),
        };
        let clock = FakeClock::new();
        assert!(!wait_settled(
            &clock,
            &rest,
            &0,
            |&at| at == 100,
            ms(200),
            || 0
        ));
        assert_eq!(clock.elapsed(), ms(600));
    }

    #[test]
    fn steps_double_from_two_milliseconds_up_to_the_cap() {
        let mut backoff = Backoff::new(ms(15));
        let steps: Vec<u64> = (0..6).map(|_| backoff.step().as_millis() as u64).collect();
        assert_eq!(steps, [2, 4, 8, 15, 15, 15]);
        assert_eq!(Backoff::new(ms(1)).step(), ms(1));
    }

    #[test]
    fn a_ready_condition_returns_without_sleeping() {
        let clock = FakeClock::new();
        assert!(wait_with(
            || true,
            ms(160),
            ms(15),
            || clock.now(),
            |step| clock.sleep(step)
        ));
        assert!(clock.sleeps().is_empty());
    }

    #[test]
    fn focus_that_lands_after_five_milliseconds_is_seen_well_before_a_flat_poll() {
        let clock = FakeClock::new();
        let landed = clock.now() + ms(5);
        assert!(wait_with(
            || clock.now() >= landed,
            ms(160),
            ms(15),
            || clock.now(),
            |step| clock.sleep(step)
        ));
        assert_eq!(clock.sleeps(), [2, 4]);
        assert!(clock.elapsed() < ms(15));
    }

    #[test]
    fn waiting_gives_up_exactly_at_the_limit_after_a_last_check() {
        let clock = FakeClock::new();
        let checks = Cell::new(0);
        assert!(!wait_with(
            || {
                checks.set(checks.get() + 1);
                false
            },
            ms(40),
            ms(15),
            || clock.now(),
            |step| clock.sleep(step)
        ));
        assert_eq!(clock.sleeps(), [2, 4, 8, 15, 11]);
        assert_eq!(clock.elapsed(), ms(40));
        assert_eq!(checks.get(), 6);
    }

    #[test]
    fn a_hold_checks_throughout_the_settle_time() {
        let clock = FakeClock::new();
        let checks = Cell::new(0);
        assert!(hold_with(
            || {
                checks.set(checks.get() + 1);
                true
            },
            ms(30),
            ms(15),
            || clock.now(),
            |step| clock.sleep(step)
        ));
        assert_eq!(clock.sleeps(), [2, 4, 8, 15, 1]);
        assert_eq!(clock.elapsed(), ms(30));
        assert_eq!(checks.get(), 5);
    }

    #[test]
    fn a_hold_fails_as_soon_as_focus_is_taken_back() {
        let clock = FakeClock::new();
        let lost = clock.now() + ms(5);
        assert!(!hold_with(
            || clock.now() < lost,
            ms(30),
            ms(15),
            || clock.now(),
            |step| clock.sleep(step)
        ));
        assert_eq!(clock.elapsed(), ms(6));
    }

    #[test]
    fn real_waits_stay_within_their_limit() {
        let started = Instant::now();
        assert!(!wait_until(|| false, ms(20), ms(8)));
        assert!(started.elapsed() >= ms(20));
        assert!(holds(|| true, ms(5), ms(4)));
    }

    const REST: Rest = Rest {
        hold: Duration::from_millis(60),
        limit: Duration::from_millis(600),
        poll: Duration::from_millis(15),
    };

    fn reads(
        values: &[u32],
        then: Result<u32, &'static str>,
    ) -> impl FnMut() -> Result<u32, &'static str> {
        let mut values = values.iter().copied();
        move || values.next().map_or(then, Ok)
    }

    #[test]
    fn stillness_counts_from_the_last_change() {
        let clock = FakeClock::new();
        assert_eq!(wait_still(&clock, &REST, reads(&[1, 2, 3], Ok(4))), Ok(()));
        assert!(clock.elapsed() >= ms(14 + 60) && clock.elapsed() < ms(14 + 75));

        let clock = FakeClock::new();
        let mut value = 0;
        let restless = || {
            value += 1;
            Ok::<_, ()>(value)
        };
        assert_eq!(wait_still(&clock, &REST, restless), Ok(()));
        assert_eq!(clock.elapsed(), REST.limit);
    }

    #[test]
    fn waiting_for_stillness_stops_at_the_first_failed_read() {
        let clock = FakeClock::new();
        assert_eq!(
            wait_still(&clock, &REST, reads(&[1, 2], Err("gone"))),
            Err("gone")
        );
        assert_eq!(clock.sleeps(), [2, 4]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_window_that_is_home_is_waited_for_only_briefly() {
        let hold = ms(12);
        let waited = |home: Option<u32>, values: &[u32], then| {
            let clock = FakeClock::new();
            let result = wait_home(&clock, &REST, home.as_ref(), hold, reads(values, then));
            assert_eq!(result, Ok(()));
            clock.elapsed()
        };
        assert_eq!(waited(Some(9), &[], Ok(9)), ms(14), "already home");
        assert_eq!(
            waited(Some(9), &[1, 2, 3, 4, 5], Ok(9)),
            ms(2 + 4 + 8 + 15 + 15 + 15),
            "slides home"
        );
        assert_eq!(
            waited(Some(9), &[9, 9, 1, 2], Ok(9)),
            ms(2 + 4 + 8 + 15 + 15),
            "slides home from a late start"
        );
        assert!(
            waited(Some(9), &[1, 2], Ok(3)) >= REST.hold,
            "rests elsewhere"
        );
        assert_eq!(waited(None, &[1, 2], Ok(9)), {
            let clock = FakeClock::new();
            wait_still(&clock, &REST, reads(&[1, 2], Ok(9))).unwrap();
            clock.elapsed()
        });
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_placement_waits_to_start_and_ends_once_it_lands_or_rests_elsewhere() {
        let placed = |values: &[u32], then| {
            let clock = FakeClock::new();
            let result = wait_placed(&clock, &REST, &1, |now| *now == 9, reads(values, then));
            assert_eq!(result, Ok(()));
            clock.elapsed()
        };
        assert_eq!(placed(&[9], Ok(0)), ms(0));
        assert_eq!(placed(&[1, 1, 5, 9], Ok(0)), ms(14));
        assert!(placed(&[1, 1], Ok(5)) < ms(100));
        assert_eq!(placed(&[], Ok(1)), REST.limit);
    }
}
