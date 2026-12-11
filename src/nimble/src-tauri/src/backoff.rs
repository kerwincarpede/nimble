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

#[cfg(target_os = "linux")]
pub(crate) fn wait_still<T: PartialEq>(
    read: impl Fn() -> T,
    settle: Duration,
    limit: Duration,
    cap: Duration,
) {
    let mut last = read();
    wait_until(
        || {
            let still = holds(|| read() == last, settle, cap);
            last = read();
            still
        },
        limit,
        cap,
    );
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
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct FakeClock {
        start: Instant,
        now: Cell<Instant>,
        sleeps: RefCell<Vec<Duration>>,
    }

    impl FakeClock {
        fn new() -> Self {
            let start = Instant::now();
            Self {
                start,
                now: Cell::new(start),
                sleeps: RefCell::default(),
            }
        }

        fn now(&self) -> Instant {
            self.now.get()
        }

        fn sleep(&self, step: Duration) {
            self.sleeps.borrow_mut().push(step);
            self.now.set(self.now.get() + step);
        }

        fn elapsed(&self) -> Duration {
            self.now.get() - self.start
        }

        fn sleeps(&self) -> Vec<u64> {
            self.sleeps
                .borrow()
                .iter()
                .map(|step| step.as_millis() as u64)
                .collect()
        }
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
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
}
