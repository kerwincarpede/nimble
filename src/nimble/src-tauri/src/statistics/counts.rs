use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

pub(super) const LAYOUTS: [&str; 7] = [
    "tiles",
    "split",
    "main-and-stack",
    "accordion",
    "scrolling",
    "zones",
    "float",
];

pub(super) const PANELS: [&str; 11] = [
    "overview",
    "cpu",
    "memory",
    "ai",
    "network",
    "bluetooth",
    "teams",
    "github",
    "battery",
    "volume",
    "clock",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feature {
    WorkspaceSwitch,
    WindowFocusMove,
    Snap,
    LeaderCut,
    BenchOpen,
    Cli,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Counts {
    pub workspace_switch: u32,
    pub window_focus_move: u32,
    pub snap: u32,
    pub leader_cut: u32,
    pub bench_open: u32,
    pub cli: u32,
    pub layouts: BTreeSet<String>,
    pub panels_opened: BTreeSet<String>,
    pub unclean_exit: bool,
    pub config_error: bool,
    pub permission_missing: bool,
}

impl Counts {
    pub fn merge(&mut self, other: Self) {
        for (total, more) in [
            (&mut self.workspace_switch, other.workspace_switch),
            (&mut self.window_focus_move, other.window_focus_move),
            (&mut self.snap, other.snap),
            (&mut self.leader_cut, other.leader_cut),
            (&mut self.bench_open, other.bench_open),
            (&mut self.cli, other.cli),
        ] {
            *total = total.saturating_add(more);
        }
        self.layouts.extend(other.layouts);
        self.panels_opened.extend(other.panels_opened);
        self.unclean_exit |= other.unclean_exit;
        self.config_error |= other.config_error;
        self.permission_missing |= other.permission_missing;
    }
}

#[derive(Default)]
pub(super) struct Counter {
    counting: AtomicBool,
    features: [AtomicU32; 6],
    layouts: AtomicU32,
    panels: AtomicU32,
}

impl Counter {
    const fn new() -> Self {
        Self {
            counting: AtomicBool::new(false),
            features: [const { AtomicU32::new(0) }; 6],
            layouts: AtomicU32::new(0),
            panels: AtomicU32::new(0),
        }
    }

    pub fn turn(&self, on: bool) {
        if on && self.counting.load(Ordering::Relaxed) {
            return;
        }
        self.counting.store(false, Ordering::Relaxed);
        self.take();
        self.counting.store(on, Ordering::Relaxed);
    }

    pub fn add(&self, feature: Feature) {
        if self.counting.load(Ordering::Relaxed) {
            self.features[feature as usize].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn add_layout(&self, name: &str) {
        self.mark(&self.layouts, &LAYOUTS, name);
    }

    pub fn add_panel(&self, name: &str) {
        self.mark(&self.panels, &PANELS, name);
    }

    fn mark(&self, seen: &AtomicU32, names: &[&str], name: &str) {
        if self.counting.load(Ordering::Relaxed)
            && let Some(at) = names.iter().position(|known| *known == name)
        {
            seen.fetch_or(1 << at, Ordering::Relaxed);
        }
    }

    pub fn take(&self) -> Counts {
        let feature = |feature: Feature| self.features[feature as usize].swap(0, Ordering::Relaxed);
        Counts {
            workspace_switch: feature(Feature::WorkspaceSwitch),
            window_focus_move: feature(Feature::WindowFocusMove),
            snap: feature(Feature::Snap),
            leader_cut: feature(Feature::LeaderCut),
            bench_open: feature(Feature::BenchOpen),
            cli: feature(Feature::Cli),
            layouts: named(&self.layouts, &LAYOUTS),
            panels_opened: named(&self.panels, &PANELS),
            ..Counts::default()
        }
    }
}

fn named(seen: &AtomicU32, names: &[&str]) -> BTreeSet<String> {
    let seen = seen.swap(0, Ordering::Relaxed);
    names
        .iter()
        .enumerate()
        .filter(|(at, _)| seen & (1 << at) != 0)
        .map(|(_, name)| (*name).to_owned())
        .collect()
}

#[cfg(not(test))]
static COUNTER: Counter = Counter::new();

#[cfg(test)]
thread_local! {
    static COUNTER: Counter = const { Counter::new() };
}

#[cfg(not(test))]
pub(super) fn with_counter<T>(read: impl FnOnce(&Counter) -> T) -> T {
    read(&COUNTER)
}

#[cfg(test)]
pub(super) fn with_counter<T>(read: impl FnOnce(&Counter) -> T) -> T {
    COUNTER.with(|counter| read(counter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_counted_until_counting_is_turned_on() {
        let counter = Counter::new();
        counter.add(Feature::Snap);
        counter.add_layout("tiles");
        counter.add_panel("ai");
        counter.turn(true);
        assert_eq!(counter.take(), Counts::default());
    }

    #[test]
    fn turning_counting_off_forgets_what_was_counted() {
        let counter = Counter::new();
        counter.turn(true);
        counter.add(Feature::Snap);
        counter.turn(false);
        counter.turn(true);
        assert_eq!(counter.take(), Counts::default());
    }

    #[test]
    fn counts_are_taken_once_and_unknown_names_are_ignored() {
        let counter = Counter::new();
        counter.turn(true);
        counter.add(Feature::WorkspaceSwitch);
        counter.add(Feature::WorkspaceSwitch);
        counter.turn(true);
        counter.add_layout("zones");
        counter.add_layout("My zones");
        counter.add_panel("clock");
        counter.add_panel("aiUsage");
        let taken = counter.take();
        assert_eq!(taken.workspace_switch, 2);
        assert_eq!(taken.layouts, BTreeSet::from(["zones".to_owned()]));
        assert_eq!(taken.panels_opened, BTreeSet::from(["clock".to_owned()]));
        assert_eq!(counter.take(), Counts::default());
    }
}
