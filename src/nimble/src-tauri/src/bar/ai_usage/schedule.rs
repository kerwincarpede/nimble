use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::ProviderId;

const MINUTE: Duration = Duration::from_secs(60);

fn floor(id: ProviderId) -> Duration {
    match id {
        ProviderId::Claude => 10 * MINUTE,
        _ => Duration::ZERO,
    }
}

fn refresh_gap(id: ProviderId) -> Duration {
    match id {
        ProviderId::Claude => 2 * MINUTE,
        _ => Duration::ZERO,
    }
}

fn backoff(strikes: u32) -> Duration {
    10 * MINUTE * strikes.clamp(1, 3)
}

#[derive(Clone, Copy)]
pub(super) enum Trigger {
    Interval,
    Panel,
    Refresh,
}

#[derive(Default)]
struct Entry {
    tracked: bool,
    checked: Option<Instant>,
    running: Option<u64>,
    refresh_queued: bool,
    strikes: u32,
    resting_until: Option<Instant>,
}

/// One check of one account. It counts even if the account is paused or
/// removed while it runs, so the account is not checked again too soon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Job {
    pub account: String,
    pub provider: ProviderId,
    pub serial: u64,
}

#[derive(Default)]
pub(super) struct Schedule {
    entries: BTreeMap<String, (ProviderId, Entry)>,
    serial: u64,
}

impl Schedule {
    pub fn configure(&mut self, accounts: &[(String, ProviderId)]) {
        for (_, entry) in self.entries.values_mut() {
            entry.tracked = false;
        }
        for (id, provider) in accounts {
            let kept = self
                .entries
                .entry(id.clone())
                .or_insert_with(|| (*provider, Entry::default()));
            if kept.0 != *provider {
                *kept = (*provider, Entry::default());
            }
            kept.1.tracked = true;
        }
        for (_, entry) in self.entries.values_mut() {
            entry.refresh_queued &= entry.tracked;
        }
    }

    pub fn checked_before(&mut self, id: &str, at: Instant) {
        if let Some((_, entry)) = self.entries.get_mut(id)
            && entry.checked.is_none()
        {
            entry.checked = Some(at);
        }
    }

    pub fn rest_before(&mut self, id: &str, now: Instant, seconds: u64) {
        if let Some((_, entry)) = self.entries.get_mut(id)
            && entry.resting_until.is_none()
        {
            entry.resting_until = Some(now + Duration::from_secs(seconds).min(backoff(3)));
        }
    }

    pub fn start(
        &mut self,
        trigger: Trigger,
        visible: bool,
        interval: Duration,
        now: Instant,
    ) -> Vec<Job> {
        let mut jobs = Vec::new();
        for (account, (provider, entry)) in &mut self.entries {
            let id = *provider;
            if !entry.tracked {
                continue;
            }
            if entry.running.is_some() {
                entry.refresh_queued |= matches!(trigger, Trigger::Refresh);
                continue;
            }
            if entry.resting_until.is_some_and(|until| now < until) {
                continue;
            }
            let due = interval.max(floor(id));
            let cooldown = match trigger {
                Trigger::Interval => visible.then_some(due),
                Trigger::Panel => Some(due),
                Trigger::Refresh => Some(refresh_gap(id)),
            };
            let queued = entry.refresh_queued
                && entry
                    .checked
                    .is_none_or(|checked| now.duration_since(checked) >= refresh_gap(id));
            if queued
                || cooldown.is_some_and(|cooldown| {
                    entry
                        .checked
                        .is_none_or(|checked| now.duration_since(checked) >= cooldown)
                })
            {
                self.serial += 1;
                entry.running = Some(self.serial);
                entry.refresh_queued = false;
                jobs.push(Job {
                    account: account.clone(),
                    provider: id,
                    serial: self.serial,
                });
            }
        }
        jobs
    }

    pub fn finish(&mut self, job: &Job, rate_limited: bool, now: Instant) -> bool {
        let Some((_, entry)) = self.entries.get_mut(&job.account) else {
            return false;
        };
        if entry.running != Some(job.serial) {
            return false;
        }
        entry.running = None;
        entry.checked = Some(now);
        if rate_limited {
            entry.strikes += 1;
            entry.resting_until = Some(now + backoff(entry.strikes));
        } else {
            entry.strikes = 0;
            entry.resting_until = None;
        }
        true
    }

    /// Starts one account's check now, unless it is already running or
    /// still waiting after a 429. Other accounts are left alone.
    pub fn start_one(&mut self, id: &str, now: Instant) -> Option<Job> {
        let (provider, entry) = self.entries.get_mut(id)?;
        if !entry.tracked
            || entry.running.is_some()
            || entry.resting_until.is_some_and(|until| now < until)
        {
            return None;
        }
        self.serial += 1;
        entry.running = Some(self.serial);
        entry.refresh_queued = false;
        Some(Job {
            account: id.to_owned(),
            provider: *provider,
            serial: self.serial,
        })
    }

    pub fn resting_until(&self, id: &str) -> Option<Instant> {
        self.entries.get(id)?.1.resting_until
    }

    pub fn running(&self) -> bool {
        self.entries
            .values()
            .any(|(_, entry)| entry.tracked && entry.running.is_some())
    }

    pub fn next(&self, interval: Duration, now: Instant) -> Option<Instant> {
        self.entries
            .values()
            .filter(|(_, entry)| entry.tracked && entry.running.is_none())
            .map(|&(id, ref entry)| {
                let due = entry.checked.map_or(now, |at| at + interval.max(floor(id)));
                entry.resting_until.map_or(due, |until| due.max(until))
            })
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ProviderId::{Claude, Codex};

    fn accounts(ids: &[ProviderId]) -> Vec<(String, ProviderId)> {
        ids.iter().map(|&id| (id.id().to_owned(), id)).collect()
    }
    use Trigger::{Interval, Panel, Refresh};

    const FIVE_MINUTES: Duration = Duration::from_secs(300);

    fn at(now: Instant, secs: u64) -> Instant {
        now + Duration::from_secs(secs)
    }

    #[test]
    fn checks_only_configured_providers_while_visible_and_respects_the_interval() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        let start = |schedule: &mut Schedule, visible, secs| {
            schedule.start(Interval, visible, FIVE_MINUTES, at(now, secs))
        };
        assert!(start(&mut schedule, true, 0).is_empty());
        schedule.configure(&accounts(&[Codex, Codex]));
        assert!(start(&mut schedule, false, 0).is_empty());
        let jobs = start(&mut schedule, true, 0);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].provider, Codex);
        assert!(start(&mut schedule, true, 1).is_empty());
        assert_eq!(schedule.next(FIVE_MINUTES, now), None);
        assert!(schedule.finish(&jobs[0], false, now));
        assert_eq!(schedule.next(FIVE_MINUTES, now), Some(at(now, 300)));
        assert!(start(&mut schedule, true, 299).is_empty());
        assert!(start(&mut schedule, false, 300).is_empty());
        assert_eq!(start(&mut schedule, true, 300).len(), 1);
    }

    #[test]
    fn claude_is_checked_at_most_every_ten_minutes() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Claude, Codex]));
        let jobs = schedule.start(Interval, true, FIVE_MINUTES, now);
        for job in jobs {
            assert!(schedule.finish(&job, false, now));
        }
        let five = schedule.start(Interval, true, FIVE_MINUTES, at(now, 300));
        assert_eq!(
            five.iter().map(|job| job.provider).collect::<Vec<_>>(),
            [Codex]
        );
        assert!(schedule.finish(&five[0], false, at(now, 300)));
        assert_eq!(
            schedule.next(FIVE_MINUTES, at(now, 300)),
            Some(at(now, 600))
        );
        let ten = schedule.start(Interval, true, FIVE_MINUTES, at(now, 600));
        assert_eq!(ten.len(), 2);
    }

    #[test]
    fn opening_the_panel_only_runs_checks_that_are_due() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Codex]));
        let jobs = schedule.start(Panel, true, FIVE_MINUTES, now);
        assert_eq!(jobs.len(), 1, "a provider never checked is due");
        assert!(schedule.finish(&jobs[0], false, now));
        assert!(
            schedule
                .start(Panel, true, FIVE_MINUTES, at(now, 120))
                .is_empty()
        );
        assert_eq!(
            schedule
                .start(Panel, false, FIVE_MINUTES, at(now, 300))
                .len(),
            1
        );
    }

    #[test]
    fn refresh_waits_two_minutes_after_a_claude_check_but_not_for_others() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Claude, Codex]));
        for job in schedule.start(Interval, true, FIVE_MINUTES, now) {
            assert!(schedule.finish(&job, false, now));
        }
        let early = schedule.start(Refresh, true, FIVE_MINUTES, at(now, 60));
        assert_eq!(
            early.iter().map(|job| job.provider).collect::<Vec<_>>(),
            [Codex]
        );
        assert!(schedule.finish(&early[0], false, at(now, 60)));
        let later = schedule.start(Refresh, true, FIVE_MINUTES, at(now, 120));
        assert_eq!(later.len(), 2);
    }

    #[test]
    fn a_rate_limited_provider_rests_longer_each_time_until_a_check_succeeds() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Codex]));
        let mut clock = 0;
        for rest in [600, 1200, 1800, 1800] {
            let jobs = schedule.start(Refresh, true, FIVE_MINUTES, at(now, clock));
            assert_eq!(jobs.len(), 1);
            assert!(schedule.finish(&jobs[0], true, at(now, clock)));
            assert_eq!(schedule.resting_until("codex"), Some(at(now, clock + rest)));
            assert!(
                schedule
                    .start(Refresh, true, FIVE_MINUTES, at(now, clock + rest - 1))
                    .is_empty()
            );
            assert_eq!(
                schedule.next(FIVE_MINUTES, at(now, clock)),
                Some(at(now, clock + rest))
            );
            clock += rest;
        }
        let jobs = schedule.start(Refresh, true, FIVE_MINUTES, at(now, clock));
        assert!(schedule.finish(&jobs[0], false, at(now, clock)));
        assert_eq!(schedule.resting_until("codex"), None);
    }

    #[test]
    fn a_check_from_before_a_restart_is_not_repeated_until_due() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Codex]));
        schedule.checked_before("codex", now);
        assert!(
            schedule
                .start(Interval, true, FIVE_MINUTES, at(now, 60))
                .is_empty()
        );
        assert_eq!(
            schedule
                .start(Interval, true, FIVE_MINUTES, at(now, 300))
                .len(),
            1
        );
    }

    #[test]
    fn queues_refresh_during_a_check_and_uses_the_check_of_an_account_added_back() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Claude, Codex]));
        let jobs = schedule.start(Interval, true, FIVE_MINUTES, now);
        assert!(schedule.start(Refresh, true, FIVE_MINUTES, now).is_empty());
        schedule.configure(&accounts(&[Claude]));
        schedule.configure(&accounts(&[Claude, Codex]));
        assert!(schedule.finish(&jobs[0], false, now));
        assert!(schedule.start(Panel, true, FIVE_MINUTES, now).is_empty());
        assert!(schedule.finish(&jobs[1], false, now));
        assert!(
            schedule
                .start(Interval, false, FIVE_MINUTES, now)
                .is_empty()
        );
        let next = schedule.start(Interval, false, FIVE_MINUTES, at(now, 120));
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].provider, Claude);
        assert_ne!(next[0], jobs[0]);
    }

    #[test]
    fn two_accounts_of_one_provider_keep_their_own_checks_backoff_and_removal() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        let both = [("codex".to_owned(), Codex), ("codex-2".to_owned(), Codex)];
        schedule.configure(&both);
        let jobs = schedule.start(Interval, true, FIVE_MINUTES, now);
        assert_eq!(
            jobs.iter()
                .map(|job| job.account.as_str())
                .collect::<Vec<_>>(),
            ["codex", "codex-2"]
        );
        assert!(schedule.finish(&jobs[0], true, now));
        assert_eq!(schedule.resting_until("codex"), Some(at(now, 600)));
        assert_eq!(schedule.resting_until("codex-2"), None);
        schedule.configure(&both[..1]);
        assert!(!schedule.running());
        assert!(
            schedule.finish(&jobs[1], false, now),
            "a removed account's check still counts"
        );
        assert_eq!(schedule.next(FIVE_MINUTES, now), Some(at(now, 600)));
        schedule.configure(&both);
        let again = schedule.start(Interval, true, FIVE_MINUTES, at(now, 300));
        assert_eq!(
            again
                .iter()
                .map(|job| job.account.as_str())
                .collect::<Vec<_>>(),
            ["codex-2"],
            "the resting account waits while the re-added one is checked"
        );
    }

    #[test]
    fn starting_one_account_leaves_the_others_and_keeps_a_429_wait() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        schedule.configure(&accounts(&[Codex, Claude]));
        let job = schedule.start_one("codex", now).unwrap();
        assert_eq!(job.account, "codex");
        assert!(schedule.start_one("codex", now).is_none());
        assert!(schedule.finish(&job, true, now));
        assert!(schedule.start_one("codex", at(now, 599)).is_none());
        assert!(schedule.start_one("codex", at(now, 600)).is_some());
        assert!(schedule.start_one("missing", now).is_none());
        let others = schedule.start(Interval, false, FIVE_MINUTES, now);
        assert!(others.is_empty(), "nothing else starts while hidden");
    }
}
