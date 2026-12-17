//! Parked bar windows and the window-address-to-label map, kept apart from
//! the native window code so every system can share and test them.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub(super) const PARK_TTL: Duration = Duration::from_secs(30);
pub(super) const MAX_PARKED: usize = 2;

struct ParkedEntry<T> {
    item: T,
    parked_at: Instant,
}

pub(super) struct ParkedPool<T> {
    entries: BTreeMap<String, ParkedEntry<T>>,
}

impl<T> Default for ParkedPool<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }
}

impl<T> ParkedPool<T> {
    pub(super) fn insert(&mut self, label: String, item: T, now: Instant) {
        self.entries.insert(
            label,
            ParkedEntry {
                item,
                parked_at: now,
            },
        );
    }

    pub(super) fn remove(&mut self, label: &str) -> Option<T> {
        self.entries.remove(label).map(|entry| entry.item)
    }

    #[cfg(test)]
    pub(super) fn get_mut(&mut self, label: &str) -> Option<&mut T> {
        self.entries.get_mut(label).map(|entry| &mut entry.item)
    }

    #[cfg(test)]
    pub(super) fn contains_key(&self, label: &str) -> bool {
        self.entries.contains_key(label)
    }

    pub(super) fn evict(
        &mut self,
        now: Instant,
        ttl: Duration,
        max: usize,
        can_evict: impl Fn(&T) -> bool,
    ) -> Vec<(String, T)> {
        let mut evicted = Vec::new();
        let expired: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                can_evict(&entry.item) && now.saturating_duration_since(entry.parked_at) >= ttl
            })
            .map(|(label, _)| label.clone())
            .collect();
        for label in expired {
            if let Some(entry) = self.entries.remove(&label) {
                evicted.push((label, entry.item));
            }
        }
        while self.entries.len() > max {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, entry)| can_evict(&entry.item))
                .min_by_key(|(_, entry)| entry.parked_at)
                .map(|(label, _)| label.clone());
            let Some(label) = oldest else {
                break;
            };
            if let Some(entry) = self.entries.remove(&label) {
                evicted.push((label, entry.item));
            }
        }
        evicted
    }

    pub(super) fn next_deadline(
        &self,
        ttl: Duration,
        can_evict: impl Fn(&T) -> bool,
    ) -> Option<Instant> {
        self.entries
            .values()
            .filter(|entry| can_evict(&entry.item))
            .map(|entry| entry.parked_at + ttl)
            .min()
    }
}

#[derive(Default)]
pub(super) struct Labels(BTreeMap<usize, String>);

impl Labels {
    pub(super) fn remember(&mut self, address: usize, label: &str) {
        self.0.retain(|_, known| known != label);
        self.0.insert(address, label.to_owned());
    }

    pub(super) fn get(&self, address: usize) -> Option<&str> {
        self.0.get(&address).map(String::as_str)
    }

    pub(super) fn forget(&mut self, label: &str) {
        self.0.retain(|_, known| known != label);
    }
}

/// Which bar holds the keyboard and the token that watches for a click
/// away from it. Only one bar holds it at a time.
pub(super) struct Monitoring<T> {
    pub(super) active: Option<(String, T)>,
}

impl<T> Default for Monitoring<T> {
    fn default() -> Self {
        Self { active: None }
    }
}

impl<T> Monitoring<T> {
    pub(super) fn start(&mut self, label: String, token: T) -> Option<T> {
        self.active.replace((label, token)).map(|(_, old)| old)
    }

    pub(super) fn stop(&mut self) -> Option<(String, T)> {
        self.active.take()
    }

    pub(super) fn stop_for(&mut self, label: &str) -> Option<(String, T)> {
        if self
            .active
            .as_ref()
            .is_some_and(|(owner, _)| owner == label)
        {
            self.active.take()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resigning_panel_finds_its_label_by_address() {
        let mut labels = Labels::default();
        labels.remember(0x10, "bar-a");
        labels.remember(0x20, "bar-b");
        assert_eq!(labels.get(0x10), Some("bar-a"));
        assert_eq!(labels.get(0x30), None);
        labels.remember(0x30, "bar-a");
        assert_eq!(labels.get(0x10), None);
        assert_eq!(labels.get(0x30), Some("bar-a"));
        labels.forget("bar-b");
        assert_eq!(labels.get(0x20), None);
        assert_eq!(labels.get(0x30), Some("bar-a"));
    }

    #[test]
    fn parked_pool_respects_ttl_cap_protection_and_reuse() {
        let t0 = Instant::now();
        let mut pool = ParkedPool::<bool>::default();
        pool.insert("bar-a".into(), false, t0);
        pool.insert("bar-b".into(), false, t0 + Duration::from_secs(5));
        pool.insert("bar-c".into(), true, t0 + Duration::from_secs(10));

        let evicted = pool.evict(
            t0 + Duration::from_secs(12),
            PARK_TTL,
            MAX_PARKED,
            |protected| !*protected,
        );
        assert_eq!(evicted, vec![("bar-a".into(), false)]);
        assert!(!pool.contains_key("bar-a"));
        assert!(pool.contains_key("bar-b"));
        assert!(pool.contains_key("bar-c"));
        assert_eq!(
            pool.next_deadline(PARK_TTL, |protected| !*protected),
            Some(t0 + Duration::from_secs(5) + PARK_TTL)
        );

        let expired = pool.evict(
            t0 + Duration::from_secs(45),
            PARK_TTL,
            MAX_PARKED,
            |protected| !*protected,
        );
        assert_eq!(expired, vec![("bar-b".into(), false)]);
        assert!(pool.contains_key("bar-c"));
        assert_eq!(pool.next_deadline(PARK_TTL, |protected| !*protected), None);

        *pool.get_mut("bar-c").unwrap() = false;
        let finished = pool.evict(
            t0 + Duration::from_secs(45),
            PARK_TTL,
            MAX_PARKED,
            |protected| !*protected,
        );
        assert_eq!(finished, vec![("bar-c".into(), false)]);
        assert!(pool.remove("bar-c").is_none());
    }

    #[test]
    fn only_one_monitor_exists_and_stopping_takes_it_once() {
        let mut monitoring = Monitoring::<u32>::default();
        assert_eq!(monitoring.stop(), None);
        assert_eq!(monitoring.start("bar-a".into(), 1), None);
        assert_eq!(monitoring.start("bar-b".into(), 2), Some(1));
        assert_eq!(monitoring.stop(), Some(("bar-b".into(), 2)));
        assert_eq!(monitoring.stop(), None);
    }

    #[test]
    fn hiding_one_bar_keeps_the_monitor_of_the_bar_with_the_keyboard() {
        let mut monitoring = Monitoring::<u32>::default();
        assert_eq!(monitoring.stop_for("bar-a"), None);
        monitoring.start("bar-a".into(), 1);
        assert_eq!(monitoring.stop_for("bar-b"), None);
        assert_eq!(monitoring.stop_for("bar-a"), Some(("bar-a".into(), 1)));
        assert_eq!(monitoring.stop_for("bar-a"), None);
    }
}
