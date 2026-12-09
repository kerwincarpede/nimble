#[cfg(target_os = "macos")]
pub(crate) const OBSERVER_LIMIT: usize = 12;

pub(crate) trait Watch {
    fn attach(&mut self);
    fn detach(&mut self);
    fn complete(&self) -> bool;
}

#[derive(Debug)]
pub(crate) struct PidCache<T> {
    entries: Vec<(i32, T)>,
    active: Option<i32>,
    limit: usize,
}

impl<T: Watch> PidCache<T> {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            active: None,
            limit: limit.max(1),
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
    pub(crate) fn replace(&mut self, next: T) -> bool {
        if self.0.as_ref() == Some(&next) {
            return false;
        }
        self.0 = Some(next);
        true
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
    }

    fn maker(log: &Log, complete: bool) -> impl Fn(i32) -> Option<Fake> + '_ {
        move |pid| {
            log.borrow_mut().push(format!("create {pid}"));
            Some(Fake {
                pid,
                complete,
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
        assert!(watched.replace(10));
        assert!(!watched.replace(10));
        assert!(watched.replace(11));
        assert!(watched.replace(10));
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
