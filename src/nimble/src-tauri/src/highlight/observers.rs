use std::time::{Duration, Instant};

#[cfg(any(test, target_os = "macos"))]
pub(crate) fn poll_wait(immediate: bool, retry: Option<Duration>, fallback: Duration) -> Duration {
    if immediate {
        Duration::ZERO
    } else {
        retry.map_or(fallback, |wait| wait.min(fallback))
    }
}

#[cfg(target_os = "macos")]
pub(crate) const OBSERVER_LIMIT: usize = 12;

const REGISTERED: [i32; 4] = [0, -25207, -25208, -25209];
const FIRST_RETRY: Duration = Duration::from_millis(250);
const RETRIES: u32 = 6;

pub(crate) trait Watch {
    fn attach(&mut self);
    fn detach(&mut self);
    fn complete(&self) -> bool;
    fn retry(&mut self);
}

#[derive(Debug)]
pub(crate) struct Registration {
    missing: Vec<&'static str>,
}

impl Registration {
    pub(crate) fn new(names: &[&'static str], mut register: impl FnMut(&str) -> i32) -> Self {
        Self {
            missing: names
                .iter()
                .copied()
                .filter(|name| !REGISTERED.contains(&register(name)))
                .collect(),
        }
    }

    pub(crate) fn retry(&mut self, mut register: impl FnMut(&str) -> i32) {
        let accepted = self
            .missing
            .iter()
            .take_while(|name| REGISTERED.contains(&register(name)))
            .count();
        self.missing.drain(..accepted);
    }

    pub(crate) fn complete(&self) -> bool {
        self.missing.is_empty()
    }
}

#[derive(Debug)]
struct Retries {
    due: Instant,
    made: u32,
}

impl Retries {
    fn starting(now: Instant) -> Self {
        Self {
            due: now + FIRST_RETRY,
            made: 0,
        }
    }

    fn wait(&self, now: Instant) -> Option<Duration> {
        (self.made < RETRIES).then(|| self.due.saturating_duration_since(now))
    }

    fn take(&mut self, now: Instant) -> bool {
        if self.wait(now) != Some(Duration::ZERO) {
            return false;
        }
        self.made += 1;
        self.due = now + FIRST_RETRY * 2_u32.pow(self.made);
        true
    }
}

#[derive(Debug)]
pub(crate) struct PidCache<T> {
    entries: Vec<(i32, T)>,
    active: Option<i32>,
    limit: usize,
    retries: Option<Retries>,
}

impl<T: Watch> PidCache<T> {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            active: None,
            limit: limit.max(1),
            retries: None,
        }
    }

    pub(crate) fn activate(
        &mut self,
        pid: Option<i32>,
        make: impl FnOnce(i32) -> Option<T>,
    ) -> bool {
        if self.active == pid {
            return false;
        }
        if let Some(previous) = self.active_entry_mut() {
            previous.detach();
        }
        self.active = pid;
        self.retries = None;
        if let Some(pid) = pid {
            self.attach(pid, make);
        }
        true
    }

    pub(crate) fn ensure(&mut self, make: impl FnOnce(i32) -> Option<T>) {
        if let Some(pid) = self.active
            && self.active_entry().is_none()
        {
            self.attach(pid, make);
        }
    }

    pub(crate) fn retry(&mut self, now: Instant) -> bool {
        if self.active_entry().is_none_or(Watch::complete) {
            self.retries = None;
            return false;
        }
        if !self
            .retries
            .get_or_insert_with(|| Retries::starting(now))
            .take(now)
        {
            return false;
        }
        if let Some(entry) = self.active_entry_mut() {
            entry.retry();
        }
        true
    }

    pub(crate) fn retry_wait(&self, now: Instant) -> Option<Duration> {
        self.retries.as_ref()?.wait(now)
    }

    pub(crate) fn active_for(&self, pid: i32) -> Option<&T> {
        (self.active == Some(pid))
            .then(|| self.active_entry())
            .flatten()
    }

    pub(crate) fn retain(&mut self, alive: impl Fn(i32) -> bool) {
        self.entries.retain(|(pid, _)| alive(*pid));
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.active = None;
        self.retries = None;
    }

    #[cfg(test)]
    fn pids(&self) -> Vec<i32> {
        self.entries.iter().map(|(pid, _)| *pid).collect()
    }

    fn active_entry(&self) -> Option<&T> {
        let pid = self.active?;
        self.entries
            .iter()
            .find(|(cached, _)| *cached == pid)
            .map(|(_, entry)| entry)
    }

    fn active_entry_mut(&mut self) -> Option<&mut T> {
        let pid = self.active?;
        self.entries
            .iter_mut()
            .find(|(cached, _)| *cached == pid)
            .map(|(_, entry)| entry)
    }

    fn attach(&mut self, pid: i32, make: impl FnOnce(i32) -> Option<T>) {
        let reused = self
            .entries
            .iter()
            .position(|(cached, _)| *cached == pid)
            .map(|index| self.entries.remove(index).1)
            .filter(Watch::complete);
        let Some(mut entry) = reused.or_else(|| make(pid)) else {
            return;
        };
        entry.attach();
        self.entries.push((pid, entry));
        while self.entries.len() > self.limit {
            self.entries.remove(0);
        }
    }
}

#[derive(Debug)]
pub(crate) struct LastWatched<T>(Option<T>);

impl<T> Default for LastWatched<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: PartialEq> LastWatched<T> {
    /// Registers `next` unless it is already watched. A window whose app
    /// refused, such as one too busy to answer, is not kept, so the next
    /// read asks again.
    pub(crate) fn watch(&mut self, next: T, register: impl FnOnce(&T) -> i32) {
        if self.0.as_ref() == Some(&next) {
            return;
        }
        let accepted = REGISTERED.contains(&register(&next));
        self.0 = accepted.then_some(next);
    }
}

#[cfg(unix)]
pub(crate) fn alive(pid: i32) -> bool {
    pid > 0
        && (unsafe { libc::kill(pid, 0) } == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type Log = Rc<RefCell<Vec<String>>>;

    struct Fake {
        pid: i32,
        complete: bool,
        accepts_retry: bool,
        log: Log,
    }

    impl Watch for Fake {
        fn attach(&mut self) {
            self.log.borrow_mut().push(format!("attach {}", self.pid));
        }

        fn detach(&mut self) {
            self.log.borrow_mut().push(format!("detach {}", self.pid));
        }

        fn complete(&self) -> bool {
            self.complete
        }

        fn retry(&mut self) {
            self.log.borrow_mut().push(format!("retry {}", self.pid));
            self.complete = self.accepts_retry;
        }
    }

    fn stubborn(log: &Log) -> impl Fn(i32) -> Option<Fake> + '_ {
        move |pid| {
            let mut fake = maker(log, false)(pid)?;
            fake.accepts_retry = false;
            Some(fake)
        }
    }

    fn maker(log: &Log, complete: bool) -> impl Fn(i32) -> Option<Fake> + '_ {
        move |pid| {
            log.borrow_mut().push(format!("create {pid}"));
            Some(Fake {
                pid,
                complete,
                accepts_retry: true,
                log: log.clone(),
            })
        }
    }

    fn take(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.borrow_mut())
    }

    #[test]
    fn switching_back_to_an_app_reuses_its_observer() {
        let log = Log::default();
        let mut cache = PidCache::new(4);
        assert!(cache.activate(Some(1), maker(&log, true)));
        assert!(cache.activate(Some(2), maker(&log, true)));
        assert_eq!(
            take(&log),
            ["create 1", "attach 1", "detach 1", "create 2", "attach 2"]
        );
        assert!(cache.activate(Some(1), maker(&log, true)));
        assert!(!cache.activate(Some(1), maker(&log, true)));
        assert_eq!(take(&log), ["detach 2", "attach 1"]);
        assert!(cache.active_for(1).is_some());
        assert!(cache.active_for(2).is_none());
    }

    #[test]
    fn only_the_front_app_s_observer_stays_attached() {
        let log = Log::default();
        let mut cache = PidCache::new(4);
        for pid in [1, 2, 3, 1, 2] {
            cache.activate(Some(pid), maker(&log, true));
        }
        let mut attached = Vec::new();
        for entry in take(&log) {
            match entry.split_once(' ') {
                Some(("attach", pid)) => attached.push(pid.to_owned()),
                Some(("detach", pid)) => {
                    assert_eq!(attached.pop().as_deref(), Some(pid));
                }
                _ => {}
            }
        }
        assert_eq!(attached, ["2"]);
        assert!(cache.activate(None, maker(&log, true)));
        assert_eq!(take(&log), ["detach 2"]);
        assert!(cache.active_for(2).is_none());
    }

    #[test]
    fn the_cache_forgets_its_least_recent_app_beyond_its_limit() {
        let log = Log::default();
        let mut cache = PidCache::new(3);
        for pid in [1, 2, 3, 1, 4] {
            cache.activate(Some(pid), maker(&log, true));
        }
        assert_eq!(cache.pids(), [3, 1, 4]);
        take(&log);
        cache.activate(Some(2), maker(&log, true));
        assert_eq!(take(&log), ["detach 4", "create 2", "attach 2"]);
    }

    #[test]
    fn an_observer_that_missed_a_notification_is_made_again() {
        let log = Log::default();
        let mut cache = PidCache::new(4);
        cache.activate(Some(1), maker(&log, false));
        cache.activate(Some(2), maker(&log, true));
        take(&log);
        cache.activate(Some(1), maker(&log, true));
        assert_eq!(take(&log), ["detach 2", "create 1", "attach 1"]);
    }

    #[test]
    fn a_refused_notification_is_retried_while_its_app_stays_in_front() {
        let log = Log::default();
        let start = Instant::now();
        let mut cache = PidCache::new(4);
        cache.activate(Some(1), maker(&log, false));
        take(&log);
        assert!(!cache.retry(start));
        assert_eq!(cache.retry_wait(start), Some(FIRST_RETRY));
        assert!(take(&log).is_empty());
        assert!(cache.retry(start + FIRST_RETRY));
        assert_eq!(take(&log), ["retry 1"]);
        assert!(!cache.retry(start + FIRST_RETRY * 10));
        assert_eq!(cache.retry_wait(start + FIRST_RETRY * 10), None);
        assert!(take(&log).is_empty());
    }

    #[test]
    fn retries_back_off_and_stop_until_the_app_comes_to_the_front_again() {
        let log = Log::default();
        let start = Instant::now();
        let mut cache = PidCache::new(4);
        cache.activate(Some(1), stubborn(&log));
        let tried = |cache: &mut PidCache<Fake>, from: Instant| -> Vec<u64> {
            (0..6000)
                .map(|tick| tick * 10)
                .filter(|millis| cache.retry(from + Duration::from_millis(*millis)))
                .collect()
        };
        assert_eq!(
            tried(&mut cache, start),
            [250, 750, 1750, 3750, 7750, 15750]
        );
        let later = start + Duration::from_secs(120);
        assert_eq!(cache.retry_wait(later), None);
        cache.activate(Some(2), maker(&log, true));
        assert!(!cache.retry(later));
        cache.activate(Some(1), stubborn(&log));
        assert_eq!(tried(&mut cache, later).len(), 6);
    }

    #[test]
    fn retries_stop_when_the_app_quits_or_leaves_the_front() {
        let log = Log::default();
        let start = Instant::now();
        let later = start + FIRST_RETRY * 100;
        let mut cache = PidCache::new(4);
        for leave in [
            (|cache| cache.retain(|_| false)) as fn(&mut PidCache<Fake>),
            |cache| cache.clear(),
            |cache| {
                cache.activate(None, |_| None);
            },
        ] {
            cache.clear();
            cache.activate(Some(1), stubborn(&log));
            assert!(!cache.retry(start));
            take(&log);
            leave(&mut cache);
            assert!(!cache.retry(later));
            assert_eq!(cache.retry_wait(later), None);
            assert!(!take(&log).contains(&"retry 1".to_owned()));
        }
    }

    #[test]
    fn a_complete_observer_never_asks_for_a_retry() {
        let log = Log::default();
        let start = Instant::now();
        let mut cache = PidCache::new(4);
        assert!(!cache.retry(start));
        cache.activate(Some(1), maker(&log, true));
        assert!(!cache.retry(start + FIRST_RETRY * 100));
        assert_eq!(cache.retry_wait(start), None);
        assert_eq!(take(&log), ["create 1", "attach 1"]);
    }

    #[test]
    fn only_refused_notifications_are_registered_again() {
        const CANNOT_COMPLETE: i32 = -25204;
        let mut registration = Registration::new(&["focused", "main", "moved"], |name| {
            if name == "moved" { 0 } else { CANNOT_COMPLETE }
        });
        assert!(!registration.complete());
        let mut asked = Vec::new();
        registration.retry(|name| {
            asked.push(name.to_owned());
            CANNOT_COMPLETE
        });
        assert_eq!(asked, ["focused"]);
        asked.clear();
        registration.retry(|name| {
            asked.push(name.to_owned());
            0
        });
        assert_eq!(asked, ["focused", "main"]);
        assert!(registration.complete());
    }

    #[test]
    fn a_notification_an_app_lacks_or_already_has_counts_as_registered() {
        for code in [0, -25207, -25208, -25209] {
            assert!(Registration::new(&["focused"], |_| code).complete());
        }
        assert!(!Registration::new(&["focused"], |_| -25204).complete());
    }

    #[test]
    fn closed_apps_are_pruned_and_a_failed_observer_is_retried_later() {
        let log = Log::default();
        let mut cache = PidCache::new(4);
        cache.activate(Some(1), maker(&log, true));
        cache.activate(Some(2), |_| None);
        assert!(cache.active_for(2).is_none());
        cache.ensure(maker(&log, true));
        assert!(cache.active_for(2).is_some());
        cache.retain(|pid| pid != 1);
        assert_eq!(cache.pids(), [2]);
        cache.clear();
        assert!(cache.pids().is_empty());
        assert!(cache.activate(Some(2), maker(&log, true)));
    }

    #[test]
    fn a_window_is_watched_once_until_focus_moves_to_another() {
        let mut watched = LastWatched::default();
        let mut asked = Vec::new();
        for window in [10, 10, 11, 10] {
            watched.watch(window, |window| {
                asked.push(*window);
                0
            });
        }
        assert_eq!(asked, [10, 11, 10]);
    }

    #[test]
    fn a_window_whose_app_refused_is_asked_again() {
        let mut watched = LastWatched::default();
        let mut asked = 0;
        watched.watch(10, |_| {
            asked += 1;
            -25204
        });
        watched.watch(10, |_| {
            asked += 1;
            0
        });
        watched.watch(10, |_| {
            asked += 1;
            0
        });
        assert_eq!(asked, 2);
    }

    #[test]
    fn poll_wait_skips_sleeping_when_work_is_already_ready() {
        let idle = Duration::from_millis(250);
        let retry = Some(Duration::from_millis(40));
        assert_eq!(poll_wait(true, retry, idle), Duration::ZERO);
        assert_eq!(poll_wait(true, None, idle), Duration::ZERO);
        assert_eq!(poll_wait(false, retry, idle), Duration::from_millis(40));
        assert_eq!(poll_wait(false, Some(Duration::from_secs(1)), idle), idle);
        assert_eq!(poll_wait(false, None, idle), idle);
    }

    #[cfg(unix)]
    #[test]
    fn a_running_process_is_alive_and_a_finished_one_is_not() {
        assert!(alive(std::process::id() as i32));
        assert!(!alive(0));
        assert!(!alive(-1));
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id() as i32;
        child.wait().unwrap();
        assert!(!alive(pid));
    }
}
