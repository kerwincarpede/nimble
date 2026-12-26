use std::{
    thread,
    time::{Duration, Instant},
};

use crate::{
    manager::WINDOW_MOVING,
    runtime::action::{Action, AppId, Platform, Target},
};

use super::{
    activation::{ItemResult, LayoutPlan, restore_item_placements, with_unambiguous},
    layout::{
        NO_FOLDER_WINDOW, NO_TITLED_WINDOW, NO_WINDOW, Placement, PlacementResult, Seeking,
        WINDOW_CHANGED, WindowAccess, restore_with_focus,
    },
};

pub(super) const FIRST_WAIT: Duration = Duration::from_secs(1);
pub(super) const FINAL_WAIT: Duration = Duration::from_secs(15);
const LATER_ITEM_WAIT: Duration = Duration::from_secs(4);

struct LateItem {
    id: String,
    app: AppId,
    folder: Option<String>,
    slots: Vec<Placement>,
    results: Vec<PlacementResult>,
    patience: Duration,
    launched: bool,
    seeking: Seeking,
}

impl LateItem {
    fn may_improve(&self, slot: usize) -> bool {
        missing(&self.results[slot]) || self.seeking.stopgaps.contains_key(&self.slots[slot].id)
    }

    fn unsettled(&self, slot: usize, settle: Duration) -> bool {
        missing(&self.results[slot])
            || self
                .seeking
                .stopgaps
                .get(&self.slots[slot].id)
                .is_some_and(|since| since.elapsed() < settle)
    }
}

pub(super) struct LatePlacements<'a, D: WindowAccess> {
    plan: &'a LayoutPlan<'a, D>,
    platform: Platform,
    poll: Duration,
    items: Vec<LateItem>,
    pub(super) settle: Duration,
    pub(super) focus: Option<(AppId, D::Handle)>,
}

fn missing(result: &PlacementResult) -> bool {
    let PlacementResult::Skipped { message } = result else {
        return false;
    };
    [NO_WINDOW, WINDOW_CHANGED, WINDOW_MOVING].contains(&message.as_str())
        || message.starts_with(NO_FOLDER_WINDOW)
        || message.starts_with(NO_TITLED_WINDOW)
        || message.starts_with("macOS Accessibility could not read")
        || message.starts_with("macOS did not finish reading")
}

impl<'a, D: WindowAccess> LatePlacements<'a, D> {
    pub(super) fn new(plan: &'a LayoutPlan<'a, D>, platform: Platform, poll: Duration) -> Self {
        Self {
            plan,
            platform,
            poll,
            items: Vec::new(),
            settle: LATER_ITEM_WAIT,
            focus: None,
        }
    }

    pub(super) fn place(
        &mut self,
        item: &Action,
        result: &ItemResult,
        wait: Duration,
        patience: Duration,
        check: impl Fn() -> Result<(), String>,
    ) -> Vec<PlacementResult> {
        let LayoutPlan::Selected {
            placements, lone, ..
        } = self.plan
        else {
            return Vec::new();
        };
        let Target::App { app, folder, .. } = item.targets.for_platform(self.platform) else {
            return restore_item_placements(self.plan, item, self.platform, result, false, check);
        };
        if !matches!(
            result,
            ItemResult::Reused | ItemResult::HandedOff | ItemResult::AlreadyRequested
        ) {
            return restore_item_placements(self.plan, item, self.platform, result, false, check);
        }
        let slots: Vec<Placement> = placements
            .iter()
            .filter(|placement| placement.item_id == item.id)
            .cloned()
            .collect();
        if slots.is_empty() {
            return Vec::new();
        }
        let results = slots
            .iter()
            .map(|_| PlacementResult::skipped(NO_WINDOW))
            .collect();
        self.items.push(LateItem {
            id: item.id.clone(),
            app: app.clone(),
            folder: folder.clone(),
            slots,
            results,
            patience,
            launched: !patience.is_zero(),
            seeking: Seeking::patient(lone, self.settle),
        });
        let index = self.items.len() - 1;
        self.attempt(index, wait, &check);
        self.items[index].results.clone()
    }

    pub(super) fn place_before_stopping(
        &mut self,
        item: &Action,
        result: &ItemResult,
        (wait, patience): (Duration, Duration),
        check: impl Fn() -> Result<(), String>,
        stopping: impl FnOnce() -> bool,
    ) -> Vec<PlacementResult> {
        let placed = self.place(item, result, wait, patience, &check);
        let Some(index) = self.items.iter().rposition(|late| late.id == item.id) else {
            return placed;
        };
        if !stopping() {
            return placed;
        }
        self.items[index].seeking.title_grace = Duration::ZERO;
        self.attempt(index, Duration::ZERO, &check);
        self.items[index].results.clone()
    }

    fn attempt(
        &mut self,
        index: usize,
        wait: Duration,
        check: &impl Fn() -> Result<(), String>,
    ) -> bool {
        let LayoutPlan::Selected {
            desktop,
            displays,
            ambiguous,
            tiling,
            ..
        } = self.plan
        else {
            return false;
        };
        let item = &mut self.items[index];
        let due: Vec<usize> = (0..item.slots.len())
            .filter(|&slot| item.may_improve(slot))
            .collect();
        if due.is_empty() || check().is_err() {
            return false;
        }
        let before = item.seeking.stopgaps.clone();
        let seeking = &mut item.seeking;
        let slots: Vec<&Placement> = due.iter().map(|&slot| &item.slots[slot]).collect();
        let (results, focus) = with_unambiguous(&slots, ambiguous, |safe| {
            restore_with_focus(
                desktop,
                &item.app,
                item.folder.as_deref(),
                safe,
                Ok(displays.to_vec()),
                wait,
                self.poll,
                self.platform,
                tiling,
                seeking,
                check,
            )
        });
        if !item.launched {
            item.seeking.stopgaps.clear();
        }
        let mut changed = false;
        for (slot, result) in due.into_iter().zip(results) {
            let id = &item.slots[slot].id;
            if before.contains_key(id) && item.seeking.stopgaps.contains_key(id) {
                continue;
            }
            changed |= item.results[slot] != result;
            item.results[slot] = result;
        }
        let replaced = before
            .keys()
            .any(|id| !item.seeking.stopgaps.contains_key(id))
            && self.focus.as_ref().is_some_and(|(app, _)| *app == item.app);
        if focus.is_some() && (self.focus.is_none() || replaced) {
            self.focus = focus.map(|handle| (item.app.clone(), handle));
        }
        changed
    }

    pub(super) fn after_item(
        &mut self,
        opened: bool,
        check: impl Fn() -> Result<(), String>,
        report: impl Fn(&str, &[PlacementResult]),
    ) {
        for index in 0..self.items.len() {
            if opened {
                let item = &mut self.items[index];
                item.patience = item.patience.max(LATER_ITEM_WAIT);
            }
            if self.attempt(index, Duration::ZERO, &check) {
                report(&self.items[index].id, &self.items[index].results);
            }
        }
    }

    pub(super) fn settle(
        &mut self,
        check: impl Fn() -> Result<(), String>,
        report: impl Fn(&str, &[PlacementResult]),
    ) -> Vec<PlacementResult> {
        self.finish(&check, &report);
        if let Err(reason) = check() {
            for item in self
                .items
                .iter_mut()
                .filter(|item| !item.patience.is_zero())
            {
                let mut stopped = false;
                for result in item.results.iter_mut().filter(|result| missing(result)) {
                    *result = PlacementResult::skipped(reason.clone());
                    stopped = true;
                }
                if stopped {
                    report(&item.id, &item.results);
                }
            }
        }
        self.results()
    }

    pub(super) fn finish(
        &mut self,
        check: impl Fn() -> Result<(), String>,
        report: impl Fn(&str, &[PlacementResult]),
    ) {
        let started = Instant::now();
        while check().is_ok() {
            let mut waiting = false;
            for index in 0..self.items.len() {
                if started.elapsed() >= self.items[index].patience {
                    self.items[index].seeking.title_grace = Duration::ZERO;
                }
                if self.attempt(index, Duration::ZERO, &check) {
                    report(&self.items[index].id, &self.items[index].results);
                }
                let item = &self.items[index];
                waiting |= (0..item.slots.len()).any(|slot| item.unsettled(slot, self.settle))
                    && started.elapsed() < item.patience;
            }
            if !waiting {
                break;
            }
            thread::sleep(self.poll);
        }
    }

    pub(super) fn results(&self) -> Vec<PlacementResult> {
        self.items
            .iter()
            .flat_map(|item| item.results.iter().cloned())
            .collect()
    }
}
