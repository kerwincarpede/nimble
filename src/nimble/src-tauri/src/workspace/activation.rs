use std::collections::HashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;

use crate::bar::bench::{BenchItemKind, BenchProgress, BenchState, target_app};
use crate::leader::model::WorkspaceMode;
use crate::runtime::{
    action::{Action, AppId, CommandSpec, Platform, PlatformTargets, Target},
    executor::{Launcher, RunOutcome, SystemLauncher, run, run_background},
};

use super::{
    activity::{ActivityEntry, ActivityState},
    apps,
    layout::{
        Display, EXCLUDED_PLACEMENT, LayoutOutcome, Placement, PlacementResult, WAYLAND_GUIDANCE,
        WindowAccess, ambiguous_placements, in_view, inspect_existing_on, is_app_excluded,
        lone_placements, restore_on_with_focus, select, summarize_placements,
    },
    profiles::Profile,
    run::lands,
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Activation {
    pub(super) id: u32,
    profile_id: String,
    profile_name: String,
    mode: WorkspaceMode,
    state: ActivationState,
    items: Vec<ItemProgress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layout: Option<LayoutOutcome>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    earlier_failures: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum ActivationState {
    Running,
    Cancelling,
    Finished,
    Cancelled,
}

#[derive(Clone, Debug, Serialize)]
struct ItemProgress {
    id: String,
    label: String,
    result: ItemResult,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    placements: Vec<PlacementResult>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum ItemResult {
    Pending,
    Running,
    Cancelled,
    HandedOff,
    Reused,
    Skipped,
    AlreadyRequested,
    Completed,
    Unavailable,
    Failed { reason: String },
}

impl Activation {
    pub(super) fn shortfall(&self) -> Option<String> {
        let mut parts = Vec::new();
        let total = self.items.len();
        let failed: Vec<&ItemProgress> = self
            .items
            .iter()
            .filter(|item| matches!(item.result, ItemResult::Failed { .. }))
            .collect();
        if let Some(first) = failed.first()
            && let ItemResult::Failed { reason } = &first.result
        {
            parts.push(format!("{} failed.", of_items(failed.len(), total)));
            parts.push(format!("{}: {reason}", first.label));
        }
        let unavailable: Vec<&ItemProgress> = self
            .items
            .iter()
            .filter(|item| item.result == ItemResult::Unavailable)
            .collect();
        match self.mode {
            WorkspaceMode::Activate | WorkspaceMode::Switch if !unavailable.is_empty() => parts
                .push(format!(
                    "{} {} unavailable on this platform.",
                    of_items(unavailable.len(), total),
                    is_are(unavailable.len())
                )),
            WorkspaceMode::Restore => {
                for item in unavailable {
                    let reason = item
                        .placements
                        .iter()
                        .find_map(|placement| match placement {
                            PlacementResult::Skipped { message } => Some(message.as_str()),
                            _ => None,
                        });
                    parts.push(match reason {
                        Some(reason) => format!("{} was not placed: {reason}", item.label),
                        None => format!("{} was not placed.", item.label),
                    });
                }
            }
            WorkspaceMode::Activate | WorkspaceMode::Switch => {}
        }
        for item in &self.items {
            let mut seen = Vec::new();
            for placement in &item.placements {
                let message = match placement {
                    PlacementResult::Unjoined { message, .. }
                        if self.mode != WorkspaceMode::Activate =>
                    {
                        Some(message)
                    }
                    PlacementResult::Skipped { message }
                        if self.mode != WorkspaceMode::Restore
                            || (message == EXCLUDED_PLACEMENT
                                && !(self.mode == WorkspaceMode::Restore
                                    && item.result == ItemResult::Unavailable)) =>
                    {
                        Some(message)
                    }
                    _ => None,
                };
                if let Some(message) = message
                    && !seen.contains(&message.as_str())
                {
                    seen.push(message.as_str());
                    parts.push(format!("{}: {message}", item.label));
                }
            }
        }
        if self.state == ActivationState::Cancelled {
            let skipped = self
                .items
                .iter()
                .filter(|item| item.result == ItemResult::Cancelled)
                .count();
            parts.push(if skipped == 0 {
                "It was cancelled.".into()
            } else {
                format!(
                    "It was cancelled, so {} {} skipped.",
                    of_items(skipped, total),
                    if skipped == 1 { "was" } else { "were" }
                )
            });
        }
        match &self.layout {
            Some(
                LayoutOutcome::Partial { message }
                | LayoutOutcome::Unavailable { message }
                | LayoutOutcome::Failed { message },
            ) => parts.push(message.clone()),
            Some(LayoutOutcome::Restored { .. }) | None => {}
        }
        let verb = match self.mode {
            WorkspaceMode::Activate => "launch",
            WorkspaceMode::Switch => "switch",
            WorkspaceMode::Restore => "rearrange",
        };
        (!parts.is_empty()).then(|| {
            let sentences: Vec<String> = parts.iter().map(|part| sentence(part)).collect();
            format!(
                "{} didn't fully {verb}. {}",
                self.profile_name,
                sentences.join(" ")
            )
        })
    }
}

impl Activation {
    fn failures_by_bench(&self) -> BTreeMap<String, BTreeMap<String, String>> {
        let failed: BTreeMap<String, String> = self
            .items
            .iter()
            .filter_map(|item| match &item.result {
                ItemResult::Failed { reason } => Some((item.id.clone(), reason.clone())),
                _ => None,
            })
            .collect();
        let mut failures = self.earlier_failures.clone();
        if !failed.is_empty() {
            failures.insert(self.profile_id.clone(), failed);
        }
        failures
    }

    fn display_fallback(&self) -> Option<&str> {
        let Some(LayoutOutcome::Restored { message }) = &self.layout else {
            return None;
        };
        self.items
            .iter()
            .flat_map(|item| &item.placements)
            .any(|placement| matches!(placement, PlacementResult::Fallback { .. }))
            .then_some(message)
    }

    pub(super) fn activity(&self, at: u64) -> Option<ActivityEntry> {
        let state = match self.state {
            ActivationState::Finished => ActivityState::Finished,
            ActivationState::Cancelled => ActivityState::Cancelled,
            ActivationState::Running | ActivationState::Cancelling => return None,
        };
        let done = self
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item.result,
                    ItemResult::HandedOff
                        | ItemResult::Reused
                        | ItemResult::Skipped
                        | ItemResult::AlreadyRequested
                        | ItemResult::Completed
                )
            })
            .count();
        Some(ActivityEntry {
            at,
            mode: self.mode,
            state,
            total: self.items.len(),
            done,
            note: self.shortfall().or_else(|| self.reused()),
            display_fallback: self.display_fallback().map(str::to_owned),
        })
    }

    fn reused(&self) -> Option<String> {
        if self.mode != WorkspaceMode::Activate {
            return None;
        }
        let labels: Vec<&str> = self
            .items
            .iter()
            .filter(|item| item.result == ItemResult::Reused)
            .map(|item| item.label.trim())
            .collect();
        let names = match labels.as_slice() {
            [] => return None,
            [one] => return Some(format!("{one} was already running.")),
            [first, second] => format!("{first} and {second}"),
            [first, second, third] => format!("{first}, {second} and {third}"),
            [first, second, rest @ ..] => format!("{first}, {second} and {} more", rest.len()),
        };
        Some(format!("{names} were already running."))
    }
}

fn of_items(count: usize, total: usize) -> String {
    let noun = if total == 1 { "item" } else { "items" };
    format!("{count} of {total} {noun}")
}

fn is_are(count: usize) -> &'static str {
    if count == 1 { "is" } else { "are" }
}

fn sentence(text: &str) -> String {
    let text = text.trim();
    if text.ends_with(['.', '!', '?']) {
        text.to_string()
    } else {
        format!("{text}.")
    }
}

#[derive(Clone, Debug)]
struct BenchItemMeta {
    kind: BenchItemKind,
    app: Option<AppId>,
}

#[derive(Clone, Debug)]
struct BenchMeta {
    color: Option<i64>,
    glyph: Option<String>,
    landing_desk: Option<String>,
    items: Vec<BenchItemMeta>,
}

impl BenchMeta {
    fn from_profile(profile: &Profile, items: &[Action], platform: Platform) -> Self {
        Self {
            color: profile.color,
            glyph: profile.glyph.clone(),
            landing_desk: profile
                .landing_desk
                .as_deref()
                .map(crate::manager::desk_config::live_name),
            items: items
                .iter()
                .map(|item| {
                    let target = item.targets.for_platform(platform);
                    BenchItemMeta {
                        kind: BenchItemKind::from_target(target),
                        app: target_app(target),
                    }
                })
                .collect(),
        }
    }
}

fn build_bench_progress(
    activation: &Activation,
    meta: &BenchMeta,
    sequence: u64,
    duration_ms: u64,
) -> (BenchProgress, Option<AppId>) {
    let mode = activation.mode;
    let state = match activation.state {
        ActivationState::Running => BenchState::Running,
        ActivationState::Cancelling => BenchState::Cancelling,
        ActivationState::Finished => BenchState::Finished,
        ActivationState::Cancelled => BenchState::Cancelled,
    };
    let settled = activation
        .items
        .iter()
        .filter(|item| !matches!(item.result, ItemResult::Pending | ItemResult::Running))
        .count();
    let failed = activation
        .items
        .iter()
        .filter(|item| matches!(item.result, ItemResult::Failed { .. }))
        .count();
    let unavailable = activation
        .items
        .iter()
        .filter(|item| item.result == ItemResult::Unavailable && item.placements.is_empty())
        .count();
    let unplaced = activation
        .items
        .iter()
        .filter(|item| {
            !matches!(
                item.result,
                ItemResult::Failed { .. } | ItemResult::Cancelled
            )
        })
        .map(|item| {
            item.placements
                .iter()
                .filter(|placement| matches!(placement, PlacementResult::Skipped { .. }))
                .count()
        })
        .sum();
    let layout_message = match &activation.layout {
        Some(
            LayoutOutcome::Partial { message }
            | LayoutOutcome::Unavailable { message }
            | LayoutOutcome::Failed { message },
        ) => Some(message.clone()),
        Some(LayoutOutcome::Restored { .. }) | None => None,
    };
    let layout_issue = layout_message.is_some();
    let active_index = matches!(
        activation.state,
        ActivationState::Running | ActivationState::Cancelling
    )
    .then(|| {
        activation
            .items
            .iter()
            .position(|item| item.result == ItemResult::Running)
            .or_else(|| {
                activation
                    .items
                    .iter()
                    .position(|item| item.result == ItemResult::Pending)
            })
    })
    .flatten();
    let current_label = active_index.map(|index| activation.items[index].label.clone());
    let current_kind = active_index.and_then(|index| meta.items.get(index).map(|item| item.kind));
    let current_app =
        active_index.and_then(|index| meta.items.get(index).and_then(|item| item.app.clone()));
    let about_item = activation
        .items
        .iter()
        .find_map(|item| match &item.result {
            ItemResult::Failed { reason } => Some((&item.label, reason.as_str())),
            _ => None,
        })
        .or_else(|| {
            activation.items.iter().find_map(|item| {
                if item.result != ItemResult::Unavailable || !item.placements.is_empty() {
                    return None;
                }
                Some((&item.label, "unavailable on this platform"))
            })
        })
        .or_else(|| {
            activation.items.iter().find_map(|item| {
                if matches!(
                    item.result,
                    ItemResult::Failed { .. } | ItemResult::Cancelled
                ) {
                    return None;
                }
                item.placements
                    .iter()
                    .find_map(|placement| match placement {
                        PlacementResult::Skipped { message } => {
                            Some((&item.label, message.as_str()))
                        }
                        _ => None,
                    })
            })
        });
    let detail_item = about_item.map(|(label, _)| label.clone());
    let detail = about_item
        .map(|(label, reason)| format!("{label}: {reason}"))
        .or(layout_message)
        .or_else(|| activation.display_fallback().map(str::to_owned));
    (
        BenchProgress {
            id: activation.id,
            sequence,
            profile_id: activation.profile_id.clone(),
            profile_name: activation.profile_name.clone(),
            color: meta.color,
            glyph: meta.glyph.clone(),
            mode,
            state,
            settled,
            total: activation.items.len(),
            failed,
            unplaced,
            unavailable,
            layout_issue,
            current_label,
            current_kind,
            current_icon: None,
            landing_desk: meta.landing_desk.clone().filter(|_| lands(mode)),
            detail,
            detail_item,
            duration_ms,
        },
        current_app,
    )
}

#[derive(Default)]
struct SessionState {
    active: Option<Activation>,
    meta: Option<BenchMeta>,
    started: Option<Instant>,
    finished_ms: Option<u64>,
    sequence: u64,
    generation: u64,
    current_bench: Option<String>,
    previous_bench: Option<String>,
}

#[derive(Default)]
pub(super) struct Activations(Mutex<SessionState>);

impl Activations {
    fn update<T>(&self, f: impl FnOnce(&mut SessionState) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|error| error.into_inner()))
    }

    pub(super) fn current(&self) -> Option<Activation> {
        self.update(|state| state.active.clone())
    }

    #[cfg_attr(
        not(any(test, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    pub(super) fn bench_snapshot(&self) -> Option<(BenchProgress, Option<AppId>)> {
        self.update(|state| {
            let active = state.active.as_ref()?;
            let meta = state.meta.as_ref()?;
            let duration_ms = state.finished_ms.unwrap_or_else(|| {
                state.started.map_or(0, |started| {
                    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
                })
            });
            Some(build_bench_progress(
                active,
                meta,
                state.sequence,
                duration_ms,
            ))
        })
    }

    #[cfg_attr(
        not(any(test, target_os = "macos", target_os = "linux")),
        allow(dead_code)
    )]
    pub(super) fn is_current_sequence(&self, sequence: u64) -> bool {
        self.update(|state| state.sequence == sequence)
    }

    /// Whether a new run would have to wait for the one in progress. Only a
    /// Switch takes over from another Switch.
    pub(super) fn is_busy_for(&self, mode: WorkspaceMode) -> bool {
        self.update(|state| Self::refuses(state, mode == WorkspaceMode::Switch))
    }

    fn refuses(state: &SessionState, supersede_switch: bool) -> bool {
        state.active.as_ref().is_some_and(|plan| {
            matches!(
                plan.state,
                ActivationState::Running | ActivationState::Cancelling
            ) && !(supersede_switch && plan.mode == WorkspaceMode::Switch)
        })
    }

    pub(super) fn current_bench(&self) -> Option<String> {
        self.update(|state| state.current_bench.clone())
    }

    pub(super) fn previous_bench(&self) -> Option<String> {
        self.update(|state| state.previous_bench.clone())
    }

    pub(super) fn with_current_run<T>(
        &self,
        run_id: u32,
        generation: u64,
        action: impl FnOnce() -> T,
    ) -> Option<T> {
        self.update(|state| {
            (state.generation == generation
                && state
                    .active
                    .as_ref()
                    .is_some_and(|p| p.id == run_id && p.state == ActivationState::Running))
            .then(action)
        })
    }

    pub(super) fn is_current_run(&self, run_id: u32, generation: u64) -> bool {
        self.update(|state| {
            state.generation == generation && state.active.as_ref().is_some_and(|p| p.id == run_id)
        })
    }

    #[cfg(test)]
    pub(super) fn start(&self, profile: &Profile) -> Result<Activation, String> {
        self.start_activate_run(profile).map(|(run, _)| run)
    }

    pub(super) fn start_activate_run(
        &self,
        profile: &Profile,
    ) -> Result<(Activation, u64), String> {
        if profile.items.is_empty() {
            return Err("Add an item before running this Bench.".into());
        }
        self.reserve_run(profile, WorkspaceMode::Activate, &profile.items, false)
    }

    pub(super) fn start_switch_run(&self, profile: &Profile) -> Result<(Activation, u64), String> {
        if profile.items.is_empty() {
            return Err("Add an item before switching to this Bench.".into());
        }
        self.reserve_run(profile, WorkspaceMode::Switch, &profile.items, true)
    }

    #[cfg(test)]
    pub(super) fn start_restore(
        &self,
        profile: &Profile,
        items: &[Action],
    ) -> Result<Activation, String> {
        self.start_restore_run(profile, items).map(|(run, _)| run)
    }

    pub(super) fn start_restore_run(
        &self,
        profile: &Profile,
        items: &[Action],
    ) -> Result<(Activation, u64), String> {
        self.reserve_run(profile, WorkspaceMode::Restore, items, false)
    }

    fn record_bench(state: &mut SessionState, profile_id: &str) {
        if state.current_bench.as_deref() != Some(profile_id)
            && let Some(prev) = state.current_bench.replace(profile_id.to_owned())
        {
            state.previous_bench = Some(prev);
        }
    }

    fn reserve_run(
        &self,
        profile: &Profile,
        mode: WorkspaceMode,
        items: &[Action],
        supersede_switch: bool,
    ) -> Result<(Activation, u64), String> {
        let meta = BenchMeta::from_profile(profile, items, Platform::current());
        self.update(|state| {
            if Self::refuses(state, supersede_switch) {
                return Err("A Bench is already running.".into());
            }
            state.generation = state.generation.wrapping_add(1);
            let generation = state.generation;
            Self::record_bench(state, &profile.id);
            let mut earlier_failures = state
                .active
                .as_ref()
                .map(Activation::failures_by_bench)
                .unwrap_or_default();
            earlier_failures.remove(&profile.id);
            let next = Activation {
                id: state
                    .active
                    .as_ref()
                    .map_or(1, |plan| plan.id.wrapping_add(1)),
                profile_id: profile.id.clone(),
                profile_name: profile.name.clone(),
                mode,
                state: ActivationState::Running,
                items: items
                    .iter()
                    .map(|item| ItemProgress {
                        id: item.id.clone(),
                        label: item.label.clone(),
                        result: ItemResult::Pending,
                        placements: Vec::new(),
                    })
                    .collect(),
                layout: None,
                earlier_failures,
            };
            state.active = Some(next.clone());
            state.meta = Some(meta);
            state.started = Some(Instant::now());
            state.finished_ms = None;
            state.sequence = state.sequence.wrapping_add(1);
            Ok((next, generation))
        })
    }

    pub(super) fn cancel(&self, id: u32) -> Option<Activation> {
        self.update(|state| {
            if let Some(plan) = state.active.as_mut()
                && plan.id == id
                && plan.state == ActivationState::Running
            {
                plan.state = ActivationState::Cancelling;
                state.sequence = state.sequence.wrapping_add(1);
            }
            state.active.clone()
        })
    }

    pub(super) fn cancelling_run(&self, run_id: u32, generation: u64) -> bool {
        self.update(|state| {
            state.generation == generation
                && state.active.as_ref().is_some_and(|plan| {
                    plan.id == run_id && plan.state == ActivationState::Cancelling
                })
        })
    }

    #[cfg(test)]
    fn execute(&self, profile: Profile, mut run_item: impl FnMut(&Action) -> ItemResult) {
        let (run_id, generation) = self.update(|state| {
            let id = state.active.as_ref().map_or(1, |plan| plan.id);
            (id, state.generation)
        });
        let _ = self.execute_run_with_progress(
            run_id,
            generation,
            &profile.items,
            |action| (run_item(action), Vec::new()),
            |_, _| None,
            || {},
        );
    }

    #[cfg(test)]
    pub(super) fn execute_with_layout(
        &self,
        items: &[Action],
        run_item: impl FnMut(&Action) -> (ItemResult, Vec<PlacementResult>),
        finish_layout: impl FnOnce(bool, &[PlacementResult]) -> Option<LayoutOutcome>,
    ) {
        let (run_id, generation) = self.update(|state| {
            let id = state.active.as_ref().map_or(1, |plan| plan.id);
            (id, state.generation)
        });
        let _ = self.execute_run_with_progress(
            run_id,
            generation,
            items,
            run_item,
            finish_layout,
            || {},
        );
    }

    #[cfg(test)]
    pub(super) fn execute_run_with_layout(
        &self,
        run_id: u32,
        generation: u64,
        items: &[Action],
        run_item: impl FnMut(&Action) -> (ItemResult, Vec<PlacementResult>),
        finish_layout: impl FnOnce(bool, &[PlacementResult]) -> Option<LayoutOutcome>,
    ) -> Option<Activation> {
        self.execute_run_with_progress(run_id, generation, items, run_item, finish_layout, || {})
    }

    pub(super) fn execute_run_with_progress(
        &self,
        run_id: u32,
        generation: u64,
        items: &[Action],
        mut run_item: impl FnMut(&Action) -> (ItemResult, Vec<PlacementResult>),
        finish_layout: impl FnOnce(bool, &[PlacementResult]) -> Option<LayoutOutcome>,
        mut on_change: impl FnMut(),
    ) -> Option<Activation> {
        let mut collected = Vec::new();
        for (index, action) in items.iter().enumerate() {
            let step = self.update(|state| {
                if state.generation != generation {
                    return Step::Superseded;
                }
                let Some(plan) = state.active.as_mut() else {
                    return Step::Superseded;
                };
                if plan.id != run_id {
                    return Step::Superseded;
                }
                if plan.state == ActivationState::Cancelling {
                    return Step::Cancelled;
                }
                plan.items[index].result = ItemResult::Running;
                state.sequence = state.sequence.wrapping_add(1);
                Step::Go
            });
            match step {
                Step::Superseded => return None,
                Step::Cancelled => break,
                Step::Go => on_change(),
            }
            let (result, placements) = run_item(action);
            collected.extend(placements.iter().cloned());
            let still_current = self.update(|state| {
                if state.generation != generation {
                    return false;
                }
                let Some(plan) = state.active.as_mut() else {
                    return false;
                };
                if plan.id != run_id {
                    return false;
                }
                plan.items[index].result = result;
                plan.items[index].placements = placements;
                state.sequence = state.sequence.wrapping_add(1);
                true
            });
            if !still_current {
                return None;
            }
            on_change();
        }
        let cancelled = self.update(|state| {
            if state.generation != generation {
                return None;
            }
            state
                .active
                .as_ref()
                .filter(|plan| plan.id == run_id)
                .map(|plan| plan.state == ActivationState::Cancelling)
        })?;
        let layout = finish_layout(cancelled, &collected);
        self.update(|state| {
            if state.generation != generation {
                return None;
            }
            let plan = state.active.as_mut().filter(|plan| plan.id == run_id)?;
            plan.layout = layout;
            plan.state = if plan.state == ActivationState::Cancelling {
                ActivationState::Cancelled
            } else {
                ActivationState::Finished
            };
            for item in &mut plan.items {
                if item.result == ItemResult::Pending {
                    item.result = ItemResult::Cancelled;
                    plan.state = ActivationState::Cancelled;
                }
            }
            state.finished_ms = Some(state.started.map_or(0, |started| {
                u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
            }));
            state.sequence = state.sequence.wrapping_add(1);
            Some(plan.clone())
        })
    }
}

impl Activations {
    pub(super) fn report_placements(
        &self,
        run_id: u32,
        generation: u64,
        item_id: &str,
        placements: &[PlacementResult],
    ) {
        self.update(|state| {
            if state.generation != generation {
                return;
            }
            let Some(run) = state.active.as_mut().filter(|run| run.id == run_id) else {
                return;
            };
            let restoring = run.mode == WorkspaceMode::Restore;
            for item in run.items.iter_mut().filter(|item| item.id == item_id) {
                item.placements = placements.to_vec();
                if restoring
                    && item.result == ItemResult::Unavailable
                    && placements
                        .iter()
                        .any(|result| !matches!(result, PlacementResult::Skipped { .. }))
                {
                    item.result = ItemResult::Reused;
                }
            }
            state.sequence = state.sequence.wrapping_add(1);
        });
    }
}

enum Step {
    Go,
    Cancelled,
    Superseded,
}

pub(super) type RequestedApps = Vec<(AppId, Vec<String>)>;

pub(super) fn execute_action(
    action: &Action,
    platform: Platform,
    launcher: &dyn Launcher,
    is_running: impl FnOnce(&AppId) -> bool,
    before_launch: impl FnOnce() -> Result<(), String>,
    requested_apps: &mut RequestedApps,
) -> ItemResult {
    execute_item(
        action,
        platform,
        launcher,
        is_running,
        before_launch,
        requested_apps,
        false,
        None,
    )
}

pub(super) fn execute_switch_action(
    action: &Action,
    platform: Platform,
    launcher: &dyn Launcher,
    is_running: impl FnOnce(&AppId) -> bool,
    before_launch: impl FnOnce() -> Result<(), String>,
    requested_apps: &mut RequestedApps,
    rerun_ids: &[String],
) -> ItemResult {
    execute_item(
        action,
        platform,
        launcher,
        is_running,
        before_launch,
        requested_apps,
        true,
        Some(rerun_ids),
    )
}

#[allow(clippy::too_many_arguments)]
fn execute_item(
    action: &Action,
    platform: Platform,
    launcher: &dyn Launcher,
    is_running: impl FnOnce(&AppId) -> bool,
    before_launch: impl FnOnce() -> Result<(), String>,
    requested_apps: &mut RequestedApps,
    background_launch: bool,
    rerun_ids: Option<&[String]>,
) -> ItemResult {
    let target = action.targets.for_platform(platform);
    match target {
        Target::Unavailable => return ItemResult::Unavailable,
        Target::App { app, folder, args } => {
            let requested: Vec<_> = requested_apps
                .iter()
                .filter(|(id, _)| apps::same_identity(id, app))
                .collect();
            let shares_a_program = platform == Platform::Windows
                && !requested.is_empty()
                && requested.iter().all(|(_, other)| other != args);
            if folder.is_none() && !requested.is_empty() && !shares_a_program {
                return ItemResult::AlreadyRequested;
            }
            if !shares_a_program && is_running(app) {
                return ItemResult::Reused;
            }
            if let Some(folder) = folder
                && !crate::runtime::executor::usable_folder(folder)
            {
                return ItemResult::Failed {
                    reason: crate::runtime::executor::MISSING_FOLDER.into(),
                };
            }
        }
        Target::Folder { path } => {
            if rerun_ids.is_some_and(|ids| !ids.iter().any(|id| id == &action.id)) {
                return ItemResult::Skipped;
            }
            if !crate::runtime::executor::in_home(path).is_dir() {
                return ItemResult::Failed {
                    reason: "The folder could not be found or opened.".into(),
                };
            }
        }
        Target::Url { .. } | Target::Urls { .. } | Target::Command { .. } => {
            if rerun_ids.is_some_and(|ids| !ids.iter().any(|id| id == &action.id)) {
                return ItemResult::Skipped;
            }
        }
    }
    if let Err(reason) = before_launch() {
        return ItemResult::Failed { reason };
    }
    let outcome = if background_launch {
        run_background(action, platform, launcher)
    } else {
        run(action, platform, launcher)
    };
    match outcome {
        Ok(RunOutcome::HandedOff) => {
            if let Target::App {
                app,
                folder: None,
                args,
            } = target
            {
                requested_apps.push((app.clone(), args.clone()));
            }
            ItemResult::HandedOff
        }
        Ok(RunOutcome::Exited { code: Some(0), .. }) => ItemResult::Completed,
        Ok(RunOutcome::Exited { code, stderr, .. }) => {
            let message = match code {
                Some(code) => format!("Command exited with code {code}."),
                None => "The command stopped before it could finish.".into(),
            };
            ItemResult::Failed {
                reason: with_detail(message, &stderr),
            }
        }
        Ok(RunOutcome::TimedOut { output }) => ItemResult::Failed {
            reason: with_detail("The command timed out.".into(), &output),
        },
        Err(error) => ItemResult::Failed {
            reason: error.to_string(),
        },
    }
}

fn with_detail(message: String, output: &str) -> String {
    let detail: String = output.trim().chars().take(300).collect();
    if detail.is_empty() {
        message
    } else {
        format!("{message} {detail}")
    }
}

pub(super) fn run_wayland_command(
    command: &CommandSpec,
    before_launch: impl FnOnce() -> Result<(), String>,
) -> LayoutOutcome {
    if let Err(message) = before_launch() {
        return LayoutOutcome::Failed { message };
    }
    let action = Action {
        id: "wayland-layout".into(),
        label: "Wayland compositor command".into(),
        targets: PlatformTargets {
            linux: Target::Command {
                command: command.clone(),
            },
            ..PlatformTargets::default()
        },
    };
    match run(&action, Platform::Linux, &SystemLauncher) {
        Ok(RunOutcome::Exited { code: Some(0), .. }) => LayoutOutcome::Partial {
            message: "Ran the configured Wayland compositor command. Wayland does not report native window positions back to Nimble.".into(),
        },
        Ok(RunOutcome::Exited { code, stderr, .. }) => {
            let base = match code {
                Some(code) => format!("Wayland compositor command exited with code {code}."),
                None => "The Wayland compositor command stopped before it could finish.".into(),
            };
            LayoutOutcome::Failed {
                message: with_detail(base, &stderr),
            }
        }
        Ok(RunOutcome::TimedOut { output }) => LayoutOutcome::Failed {
            message: with_detail("The Wayland compositor command timed out.".into(), &output),
        },
        Ok(RunOutcome::HandedOff) => LayoutOutcome::Partial {
            message: "Handed off the configured Wayland compositor command.".into(),
        },
        Err(error) => LayoutOutcome::Failed {
            message: error.to_string(),
        },
    }
}

pub(super) enum LayoutPlan<'a, D> {
    None,
    Wayland {
        command: Option<&'a CommandSpec>,
        has_linux_layouts: bool,
    },
    Unavailable(String),
    Selected {
        desktop: D,
        displays: Vec<Display>,
        placements: &'a [Placement],
        ambiguous: HashSet<String>,
        lone: HashSet<String>,
        exact_topology: bool,
        tiling: Box<crate::tiling::TilingConfig>,
    },
}

pub(super) fn plan_layout<'a, D>(
    profile: &'a Profile,
    platform: Platform,
    wayland: bool,
    tiling: crate::tiling::TilingConfig,
    open_desktop: impl FnOnce() -> Result<(D, Vec<Display>), String>,
) -> LayoutPlan<'a, D> {
    let has_platform_layouts = profile
        .layouts
        .iter()
        .any(|layout| layout.platform == platform && !layout.placements.is_empty());
    if wayland && platform == Platform::Linux {
        if profile.wayland_command.is_none() && !has_platform_layouts {
            return LayoutPlan::None;
        }
        return LayoutPlan::Wayland {
            command: profile.wayland_command.as_ref(),
            has_linux_layouts: has_platform_layouts,
        };
    }
    let arranges = has_platform_layouts || profile.landing_desk.is_some();
    let has_apps = profile
        .items
        .iter()
        .any(|item| matches!(item.targets.for_platform(platform), Target::App { .. }));
    if !arranges && !has_apps {
        return LayoutPlan::None;
    }
    let unavailable = |reason| {
        if arranges {
            LayoutPlan::Unavailable(reason)
        } else {
            LayoutPlan::None
        }
    };
    let (desktop, displays) = match open_desktop() {
        Ok(ready) => ready,
        Err(reason) => return unavailable(reason),
    };
    match select(&profile.layouts, platform, &displays) {
        Ok(Some((saved, exact_topology))) => LayoutPlan::Selected {
            desktop,
            displays,
            placements: &saved.placements,
            ambiguous: ambiguous_placements(profile, saved),
            lone: lone_placements(profile, saved),
            exact_topology,
            tiling: Box::new(tiling),
        },
        Ok(None) => LayoutPlan::Selected {
            desktop,
            displays,
            placements: &[],
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Box::new(tiling),
        },
        Err(reason) => unavailable(reason),
    }
}

pub(super) fn check_restore(
    profile: &Profile,
    platform: Platform,
    wayland: bool,
) -> Result<(), String> {
    let has_platform_layout = profile
        .layouts
        .iter()
        .any(|layout| layout.platform == platform && !layout.placements.is_empty());
    let has_wayland_command = platform == Platform::Linux && profile.wayland_command.is_some();
    if has_platform_layout || has_wayland_command {
        Ok(())
    } else if wayland {
        Err("Arrange windows or add a compositor command for this Bench first.".into())
    } else {
        Err("Arrange windows for this Bench on this system first.".into())
    }
}

pub(super) fn restore_items<D>(
    profile: &Profile,
    platform: Platform,
    plan: &LayoutPlan<'_, D>,
) -> Vec<Action> {
    let placed = |item: &Action| match plan {
        LayoutPlan::Selected { placements, .. } => placements
            .iter()
            .any(|placement| placement.item_id == item.id),
        LayoutPlan::Unavailable(_) => profile.layouts.iter().any(|layout| {
            layout.platform == platform
                && layout
                    .placements
                    .iter()
                    .any(|placement| placement.item_id == item.id)
        }),
        LayoutPlan::None | LayoutPlan::Wayland { .. } => false,
    };
    profile
        .items
        .iter()
        .filter(|item| placed(item))
        .cloned()
        .collect()
}

pub(super) fn with_unambiguous<H>(
    placements: &[&Placement],
    ambiguous: &HashSet<String>,
    run: impl FnOnce(&[&Placement]) -> (Vec<PlacementResult>, Option<H>),
) -> (Vec<PlacementResult>, Option<H>) {
    let safe: Vec<_> = placements
        .iter()
        .copied()
        .filter(|placement| !ambiguous.contains(&placement.id))
        .collect();
    let (results, focus) = if safe.is_empty() {
        (Vec::new(), None)
    } else {
        run(&safe)
    };
    let mut results = results.into_iter();
    let all = placements.iter().map(|placement| {
        if ambiguous.contains(&placement.id) {
            PlacementResult::skipped("Several placements could match this window. Give each placement a unique, exact title.")
        } else {
            results.next().expect("each safe placement reports a result")
        }
    }).collect();
    (all, focus)
}

fn skip_each(matching: &[&Placement], message: &str) -> Vec<PlacementResult> {
    matching
        .iter()
        .map(|_| PlacementResult::skipped(message))
        .collect()
}

fn skip_excluded<D: WindowAccess>(
    desktop: &D,
    tiling: &crate::tiling::TilingConfig,
    platform: Platform,
    app: &AppId,
    matching: &[&Placement],
) -> Option<Vec<PlacementResult>> {
    is_app_excluded(tiling, platform, app, &desktop.app_identity(app))
        .then(|| skip_each(matching, EXCLUDED_PLACEMENT))
}

const NOT_STARTED: &str = "Skipped because the application did not start.";

#[allow(clippy::too_many_arguments)]
fn place_app<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    app: &AppId,
    folder: Option<&str>,
    matching: &[&Placement],
    waiting: bool,
    platform: Platform,
    check: impl Fn() -> Result<(), String>,
) -> (Vec<PlacementResult>, Option<D::Handle>) {
    let LayoutPlan::Selected {
        desktop,
        displays,
        ambiguous,
        lone,
        tiling,
        ..
    } = plan
    else {
        return (Vec::new(), None);
    };
    if let Some(skipped) = skip_excluded(desktop, tiling, platform, app, matching) {
        return (skipped, None);
    }
    with_unambiguous(matching, ambiguous, |safe| {
        restore_on_with_focus(
            desktop, displays, app, folder, safe, waiting, platform, tiling, lone, check,
        )
    })
}

pub(super) fn restore_item_placements<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    item: &Action,
    platform: Platform,
    item_result: &ItemResult,
    waiting: bool,
    check: impl Fn() -> Result<(), String>,
) -> Vec<PlacementResult> {
    let LayoutPlan::Selected { placements, .. } = plan else {
        return Vec::new();
    };
    let matching: Vec<&Placement> = placements
        .iter()
        .filter(|placement| placement.item_id == item.id)
        .collect();
    if matching.is_empty() {
        return Vec::new();
    }
    match (item.targets.for_platform(platform), item_result) {
        (
            Target::App { app, folder, .. },
            ItemResult::Reused | ItemResult::HandedOff | ItemResult::AlreadyRequested,
        ) => {
            let waiting = waiting && *item_result != ItemResult::Reused;
            place_app(
                plan,
                app,
                folder.as_deref(),
                &matching,
                waiting,
                platform,
                check,
            )
            .0
        }
        _ => skip_each(&matching, NOT_STARTED),
    }
}

pub(super) fn switch_item_placements<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    item: &Action,
    platform: Platform,
    item_result: &ItemResult,
    waiting: bool,
    check: impl Fn() -> Result<(), String>,
) -> (Vec<PlacementResult>, Option<(AppId, D::Handle)>) {
    let LayoutPlan::Selected {
        desktop,
        placements,
        ambiguous,
        lone,
        tiling,
        ..
    } = plan
    else {
        return (Vec::new(), None);
    };
    let Target::App { app, folder, .. } = item.targets.for_platform(platform) else {
        return (Vec::new(), None);
    };
    let matching: Vec<&Placement> = placements
        .iter()
        .filter(|placement| placement.item_id == item.id)
        .collect();
    if matching.is_empty() {
        if is_app_excluded(tiling, platform, app, &desktop.app_identity(app)) {
            return (Vec::new(), None);
        }
        let handle = (*item_result == ItemResult::Reused)
            .then(|| {
                desktop.windows(app).ok().and_then(|list| {
                    list.into_iter()
                        .map(|window| window.handle)
                        .filter(|handle| {
                            !is_app_excluded(
                                tiling,
                                platform,
                                app,
                                &desktop.window_identity(handle, app),
                            )
                        })
                        .min_by_key(|handle| (!in_view(desktop, handle), desktop.kind(handle)))
                })
            })
            .flatten();
        return (Vec::new(), handle.map(|h| (app.clone(), h)));
    }
    let (results, focus) = match item_result {
        ItemResult::Reused => {
            if let Some(skipped) = skip_excluded(desktop, tiling, platform, app, &matching) {
                return (skipped, None);
            }
            with_unambiguous(&matching, ambiguous, |safe| {
                inspect_existing_on(
                    desktop,
                    app,
                    folder.as_deref(),
                    safe,
                    platform,
                    tiling,
                    lone,
                    check,
                )
            })
        }
        ItemResult::HandedOff | ItemResult::AlreadyRequested => place_app(
            plan,
            app,
            folder.as_deref(),
            &matching,
            waiting,
            platform,
            check,
        ),
        _ => return (skip_each(&matching, NOT_STARTED), None),
    };
    (results, focus.map(|h| (app.clone(), h)))
}

pub(super) fn restore_existing_item<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    item: &Action,
    platform: Platform,
    check: impl Fn() -> Result<(), String>,
) -> (ItemResult, Vec<PlacementResult>) {
    match plan {
        LayoutPlan::Unavailable(reason) => (
            ItemResult::Failed {
                reason: reason.clone(),
            },
            Vec::new(),
        ),
        LayoutPlan::Selected { placements, .. } => {
            let has_placements = placements
                .iter()
                .any(|placement| placement.item_id == item.id);
            if !has_placements {
                return (ItemResult::Unavailable, Vec::new());
            }
            let results =
                restore_item_placements(plan, item, platform, &ItemResult::Reused, false, check);
            let moved_any = results
                .iter()
                .any(|result| !matches!(result, PlacementResult::Skipped { .. }));
            let status = if moved_any {
                ItemResult::Reused
            } else {
                ItemResult::Unavailable
            };
            (status, results)
        }
        LayoutPlan::None | LayoutPlan::Wayland { .. } => (ItemResult::Unavailable, Vec::new()),
    }
}

pub(super) fn finalize_layout<D: WindowAccess>(
    plan: &LayoutPlan<'_, D>,
    collected: &[PlacementResult],
    cancelled: bool,
    mode: WorkspaceMode,
    landing_desk: Option<&str>,
    before_launch: impl FnOnce() -> Result<(), String>,
) -> Option<LayoutOutcome> {
    let base = match plan {
        LayoutPlan::None => None,
        LayoutPlan::Unavailable(reason) => Some(LayoutOutcome::Unavailable {
            message: reason.clone(),
        }),
        LayoutPlan::Wayland {
            command: Some(command),
            ..
        } => {
            if cancelled {
                Some(LayoutOutcome::Unavailable {
                    message: "Skipped the Wayland compositor command after cancellation.".into(),
                })
            } else {
                Some(run_wayland_command(command, before_launch))
            }
        }
        LayoutPlan::Wayland {
            command: None,
            has_linux_layouts: true,
        } => Some(LayoutOutcome::Unavailable {
            message: match mode {
                WorkspaceMode::Activate | WorkspaceMode::Switch => {
                    format!("Applications were opened without placing windows. {WAYLAND_GUIDANCE}")
                }
                WorkspaceMode::Restore => WAYLAND_GUIDANCE.into(),
            },
        }),
        LayoutPlan::Wayland {
            command: None,
            has_linux_layouts: false,
        } => None,
        LayoutPlan::Selected { exact_topology, .. } => {
            match summarize_placements(collected, *exact_topology) {
                Some(outcome) => Some(outcome),
                None if mode == WorkspaceMode::Restore => Some(LayoutOutcome::Unavailable {
                    message: "This display setup has no window placements configured.".into(),
                }),
                None => None,
            }
        }
    };
    if cancelled {
        return base;
    }
    let mut notes = Vec::new();
    if let LayoutPlan::Selected {
        desktop,
        placements,
        ..
    } = plan
    {
        let mut seen = BTreeSet::new();
        for placement in *placements {
            if let Some(desk) = placement
                .desk
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                && seen.insert(desk.to_owned())
                && let Some(note) = desktop.desk_note(Some(desk))
                && !collected.iter().any(|result| {
                    matches!(result, PlacementResult::Unjoined { note: shown, .. } if *shown == note)
                })
            {
                notes.push(note);
            }
        }
    }
    if let Some(desk) = landing_desk.map(str::trim).filter(|name| !name.is_empty()) {
        notes.push(format!(
            "Landing Workspace '{desk}' is not supported on this platform."
        ));
    }
    if notes.is_empty() {
        return base;
    }
    with_layout_note(base, Some(notes.join(" ")))
}

pub(super) fn with_layout_note(
    base: Option<LayoutOutcome>,
    note: Option<String>,
) -> Option<LayoutOutcome> {
    let Some(suffix) = note else {
        return base;
    };
    Some(match base {
        None => LayoutOutcome::Partial { message: suffix },
        Some(LayoutOutcome::Restored { message }) => LayoutOutcome::Partial {
            message: format!("{message} {suffix}"),
        },
        Some(LayoutOutcome::Partial { message }) => LayoutOutcome::Partial {
            message: format!("{message} {suffix}"),
        },
        Some(LayoutOutcome::Unavailable { message }) => LayoutOutcome::Unavailable {
            message: format!("{message} {suffix}"),
        },
        Some(LayoutOutcome::Failed { message }) => LayoutOutcome::Failed {
            message: format!("{message} {suffix}"),
        },
    })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::runtime::action::{CommandMode, CommandSpec, PlatformTargets};
    use crate::workspace::layout::{Rect, RelativeRect, SavedLayout, Window};

    #[test]
    fn overlapping_saved_selectors_never_reach_window_operations() {
        let placement = |id: &str| Placement {
            id: id.into(),
            item_id: "editor".into(),
            title: "".into(),
            preferred_displays: Vec::new(),
            display_id: "A".into(),
            rect: RelativeRect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            desk: Some("Code".into()),
        };
        let a = placement("a");
        let b = placement("b");
        let c = placement("c");
        let ambiguous = HashSet::from(["a".into(), "c".into()]);
        let (results, focus) = with_unambiguous(&[&a, &b, &c], &ambiguous, |safe| {
            assert_eq!(
                safe.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
                ["b"]
            );
            (
                vec![PlacementResult::Restored {
                    message: "safe".into(),
                }],
                Some(2),
            )
        });
        assert!(matches!(&results[0], PlacementResult::Skipped { .. }));
        assert!(matches!(&results[1], PlacementResult::Restored { .. }));
        assert!(matches!(&results[2], PlacementResult::Skipped { .. }));
        assert_eq!(focus, Some(2));
        let (_, focus): (_, Option<u32>) = with_unambiguous(&[&a, &c], &ambiguous, |_| {
            panic!("ambiguous windows must not be read or moved")
        });
        assert_eq!(focus, None);
    }

    #[derive(Default)]
    struct FakeLauncher(Cell<usize>);

    impl Launcher for FakeLauncher {
        fn spawn_detached(&self, _: &str, _: &[String]) -> Result<(), String> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    struct FakeDesktop {
        windows: Vec<Window<u32>>,
        placed: RefCell<Vec<(u32, Rect)>>,
    }

    impl WindowAccess for FakeDesktop {
        type Handle = u32;

        fn windows(&self, _: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
            Ok(self
                .windows
                .iter()
                .map(|w| Window {
                    handle: w.handle,
                    title: w.title.clone(),
                    frame: w.frame,
                })
                .collect())
        }

        fn place(&self, window: &Self::Handle, _: &AppId, rect: Rect) -> Result<(), String> {
            self.placed.borrow_mut().push((*window, rect));
            Ok(())
        }
    }

    fn action(label: &str, linux: Target) -> Action {
        Action {
            id: label.into(),
            label: label.into(),
            targets: PlatformTargets {
                linux,
                ..PlatformTargets::default()
            },
        }
    }

    fn app(id: &str) -> Target {
        Target::App {
            app: AppId::DesktopId { id: id.into() },
            folder: None,
            args: Vec::new(),
        }
    }

    fn profile() -> Profile {
        Profile {
            id: "work".into(),
            name: "Work".into(),
            layouts: Vec::new(),
            wayland_command: None,
            color: None,
            glyph: None,
            workspace_layout: None,
            workspace_layouts: Default::default(),
            landing_desk: None,
            rerun_on_switch: Vec::new(),
            disabled_items: Vec::new(),
            items: vec![
                action("Browser", app("org.example.Browser")),
                action("Editor", app("org.example.Editor.desktop")),
                action("Duplicate editor", app("org.example.Editor")),
                action("Unavailable", Target::Unavailable),
            ],
        }
    }

    #[test]
    fn reuses_running_apps_and_hands_off_missing_apps_once() {
        let activations = Activations::default();
        let launcher = FakeLauncher::default();
        let profile = profile();
        let run = |item: &Action, requested: &mut RequestedApps, editor_running| {
            execute_action(
                item,
                Platform::Linux,
                &launcher,
                |id| matches!(id, AppId::DesktopId { id } if id == "org.example.Browser" || editor_running),
                || Ok(()),
                requested,
            )
        };
        activations.start(&profile).unwrap();
        let mut requested = Vec::new();
        activations.execute(profile.clone(), |item| run(item, &mut requested, false));
        let first = activations.current().unwrap();
        assert_eq!(first.state, ActivationState::Finished);
        let result = |plan: Activation| {
            plan.items
                .into_iter()
                .map(|item| item.result)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            result(first.clone()),
            vec![
                ItemResult::Reused,
                ItemResult::HandedOff,
                ItemResult::AlreadyRequested,
                ItemResult::Unavailable,
            ]
        );

        let second = activations.start(&profile).unwrap();
        assert_ne!(first.id, second.id);
        let mut requested = Vec::new();
        activations.execute(profile, |item| run(item, &mut requested, true));
        assert_eq!(
            result(activations.current().unwrap()),
            vec![
                ItemResult::Reused,
                ItemResult::Reused,
                ItemResult::Reused,
                ItemResult::Unavailable,
            ]
        );
        assert_eq!(launcher.0.get(), 1);
    }

    #[test]
    fn apps_that_share_a_windows_program_each_open_with_their_own_arguments() {
        let launcher = FakeLauncher::default();
        let mut requested = Vec::new();
        let mut open = |platform, args: &[&str]| {
            let target = || Target::App {
                app: AppId::Exe {
                    path: "C:\\Chrome\\chrome_proxy.exe".into(),
                },
                folder: None,
                args: args.iter().map(|&arg| arg.into()).collect(),
            };
            let started = launcher.0.get() > 0;
            execute_action(
                &Action {
                    id: "app".into(),
                    label: "App".into(),
                    targets: PlatformTargets {
                        windows: target(),
                        ..PlatformTargets::default()
                    },
                },
                platform,
                &launcher,
                |_| started,
                || Ok(()),
                &mut requested,
            )
        };
        let results = [["mail"], ["maps"], ["mail"]].map(|args| open(Platform::Windows, &args));
        assert_eq!(
            results,
            [
                ItemResult::HandedOff,
                ItemResult::HandedOff,
                ItemResult::AlreadyRequested,
            ]
        );
    }

    #[test]
    fn shortfalls_report_failures_unavailable_items_cancellation_and_layouts() {
        let activations = Activations::default();
        let profile = profile();
        activations.start(&profile).unwrap();
        activations.execute(profile.clone(), |_| ItemResult::HandedOff);
        assert_eq!(activations.current().unwrap().shortfall(), None);

        activations.start(&profile).unwrap();
        activations.execute(profile.clone(), |item| match item.label.as_str() {
            "Editor" => ItemResult::Failed {
                reason: "Not found (gtk-launch exited with code 2)".into(),
            },
            "Unavailable" => ItemResult::Unavailable,
            _ => ItemResult::Reused,
        });
        assert_eq!(
            activations.current().unwrap().shortfall().unwrap(),
            "Work didn't fully launch. 1 of 4 items failed. Editor: Not found \
             (gtk-launch exited with code 2). 1 of 4 items is unavailable on this platform."
        );

        let next = activations.start(&profile).unwrap();
        activations.execute(profile.clone(), |_| {
            activations.cancel(next.id);
            ItemResult::HandedOff
        });
        assert_eq!(
            activations.current().unwrap().shortfall().unwrap(),
            "Work didn't fully launch. It was cancelled, so 3 of 4 items were skipped."
        );

        let single = Profile {
            items: profile.items[..1].to_vec(),
            ..profile.clone()
        };
        let only = activations.start(&single).unwrap();
        activations.execute(single.clone(), |_| {
            activations.cancel(only.id);
            ItemResult::HandedOff
        });
        assert_eq!(
            activations.current().unwrap().shortfall().unwrap(),
            "Work didn't fully launch. It was cancelled."
        );

        activations.start(&single).unwrap();
        activations.execute(single.clone(), |_| ItemResult::Unavailable);
        assert_eq!(
            activations.current().unwrap().shortfall().unwrap(),
            "Work didn't fully launch. 1 of 1 item is unavailable on this platform."
        );

        activations.start_switch_run(&single).unwrap();
        activations.execute(single.clone(), |_| ItemResult::Failed {
            reason: "Not found".into(),
        });
        assert_eq!(
            activations.current().unwrap().shortfall().unwrap(),
            "Work didn't fully switch. 1 of 1 item failed. Browser: Not found."
        );

        activations.start_restore(&single, &single.items).unwrap();
        activations.execute_with_layout(
            &single.items,
            |_| {
                (
                    ItemResult::Unavailable,
                    vec![PlacementResult::Skipped {
                        message: "No matching window was found.".into(),
                    }],
                )
            },
            |_, _| {
                Some(LayoutOutcome::Unavailable {
                    message: "No windows were moved (1 placement skipped).".into(),
                })
            },
        );
        let message = activations.current().unwrap().shortfall().unwrap();
        assert_eq!(
            message,
            "Work didn't fully rearrange. Browser was not placed: No matching window was found. \
             No windows were moved (1 placement skipped)."
        );
        assert!(!message.contains("unavailable on this platform"));

        activations.start_restore(&single, &single.items).unwrap();
        activations.execute_with_layout(
            &single.items,
            |_| {
                (
                    ItemResult::Reused,
                    vec![
                        PlacementResult::Restored {
                            message: "Window restored on HISENSE.".into(),
                        },
                        PlacementResult::skipped(EXCLUDED_PLACEMENT),
                    ],
                )
            },
            |_, _| None,
        );
        let message = activations.current().unwrap().shortfall().unwrap();
        assert_eq!(message.matches(EXCLUDED_PLACEMENT).count(), 1, "{message}");
        assert!(message.contains("Browser: Excluded · not positioned"));
    }

    #[test]
    fn ended_runs_are_summarised_for_the_activity_log() {
        let activations = Activations::default();
        let mut profile = profile();
        profile.items = ["Slack", "Zoom", "Mail", "Docs", "Notes"]
            .iter()
            .map(|label| Action {
                id: label.to_lowercase(),
                label: (*label).into(),
                targets: PlatformTargets::default(),
            })
            .collect();
        let running = activations.start(&profile).unwrap();
        assert_eq!(running.activity(1), None);
        let mut results = vec![
            ItemResult::Reused,
            ItemResult::Reused,
            ItemResult::HandedOff,
            ItemResult::Completed,
            ItemResult::AlreadyRequested,
        ]
        .into_iter();
        activations.execute(profile.clone(), |_| results.next().unwrap());
        let entry = activations.current().unwrap().activity(42).unwrap();
        assert_eq!(entry.at, 42);
        assert_eq!(entry.mode, WorkspaceMode::Activate);
        assert_eq!(entry.state, ActivityState::Finished);
        assert_eq!((entry.done, entry.total), (5, 5));
        assert_eq!(
            entry.note.as_deref(),
            Some("Slack and Zoom were already running.")
        );

        activations.start(&profile).unwrap();
        let mut results = vec![
            ItemResult::Reused,
            ItemResult::Failed {
                reason: "No such app.".into(),
            },
        ]
        .into_iter();
        activations.execute(profile.clone(), |_| {
            results.next().unwrap_or(ItemResult::Reused)
        });
        let entry = activations.current().unwrap().activity(43).unwrap();
        assert_eq!(entry.done, 4);
        assert!(entry.note.unwrap().contains("1 of 5 items failed."));

        let mut reused = activations.current().unwrap();
        for item in &mut reused.items {
            item.result = ItemResult::Reused;
        }
        assert_eq!(
            reused.reused().as_deref(),
            Some("Slack, Zoom and 3 more were already running.")
        );
        reused.items.truncate(3);
        assert_eq!(
            reused.reused().as_deref(),
            Some("Slack, Zoom and Mail were already running.")
        );
        reused.items.truncate(1);
        assert_eq!(
            reused.reused().as_deref(),
            Some("Slack was already running.")
        );
        reused.mode = WorkspaceMode::Restore;
        assert_eq!(reused.reused(), None);

        activations.start(&profile).unwrap();
        let id = activations.current().unwrap().id;
        activations.execute(profile, |_| {
            activations.cancel(id);
            ItemResult::Completed
        });
        let entry = activations.current().unwrap().activity(44).unwrap();
        assert_eq!(entry.state, ActivityState::Cancelled);
        assert_eq!((entry.done, entry.total), (1, 5));
        assert!(entry.note.unwrap().contains("cancelled"));
    }

    #[test]
    fn switching_folders_during_lookup_prevents_launch() {
        use super::super::{MOVED, ensure_folder};
        use crate::runtime::config::ConfigStore;

        let active_folder = Cell::new("original");
        let check_folder = || ensure_folder(&ConfigStore::new(active_folder.get()), "original");
        assert!(check_folder().is_ok());
        let launcher = FakeLauncher::default();
        let mut requested_apps = Vec::new();
        let result = execute_action(
            &action("Editor", app("org.example.Editor")),
            Platform::Linux,
            &launcher,
            |_| {
                active_folder.set("other");
                false
            },
            check_folder,
            &mut requested_apps,
        );
        assert_eq!(
            result,
            ItemResult::Failed {
                reason: MOVED.into()
            }
        );
        assert_eq!(launcher.0.get(), 0);
        assert!(requested_apps.is_empty());
    }

    #[test]
    fn cancellation_stops_the_queue_and_guards_against_overlapping_runs() {
        let activations = Activations::default();
        let profile = profile();
        let first = activations.start(&profile).unwrap();
        assert!(activations.start(&profile).is_err());
        assert_eq!(
            activations.cancel(first.id.wrapping_add(1)).unwrap().state,
            ActivationState::Running
        );
        let attempts = Cell::new(0);
        activations.execute(profile.clone(), |_| {
            attempts.set(attempts.get() + 1);
            let progress = activations.cancel(first.id).unwrap();
            assert_eq!(progress.state, ActivationState::Cancelling);
            assert_eq!(progress.items[0].result, ItemResult::Running);
            assert!(activations.start(&profile).is_err());
            ItemResult::HandedOff
        });
        assert_eq!(attempts.get(), 1);
        let progress = activations.current().unwrap();
        assert_eq!(progress.state, ActivationState::Cancelled);
        assert_eq!(progress.items[0].result, ItemResult::HandedOff);
        assert!(
            progress.items[1..]
                .iter()
                .all(|item| item.result == ItemResult::Cancelled)
        );
        assert!(activations.start(&profile).is_ok());
    }

    #[test]
    fn commands_run_once_through_failure_and_cancellation() {
        let temp = tempfile::tempdir().unwrap();
        let platform = Platform::current();
        let command_item = |label: &str, log: &str, code: u32| {
            let exit = if platform == Platform::Windows {
                format!(" & exit /b {code}")
            } else {
                format!("; exit {code}")
            };
            let command = CommandSpec {
                mode: CommandMode::Shell {
                    script: format!("echo ran>>{log}{exit}"),
                },
                cwd: Some(temp.path().display().to_string()),
                env: vec![],
                timeout_ms: 5000,
                max_output_bytes: 1024,
            };
            let mut item = action(label, Target::Unavailable);
            let target = Target::Command { command };
            match platform {
                Platform::Windows => item.targets.windows = target,
                Platform::Macos => item.targets.macos = target,
                Platform::Linux => item.targets.linux = target,
            }
            item
        };
        let profile = Profile {
            items: vec![
                command_item("Fail", "failed.log", 7),
                command_item("Complete", "complete.log", 0),
                command_item("Skip", "skipped.log", 0),
            ],
            ..profile()
        };
        let activations = Activations::default();
        let first = activations.start(&profile).unwrap();
        activations.execute(profile, |item| {
            let outcome = execute_action(
                item,
                platform,
                &FakeLauncher::default(),
                |_| false,
                || Ok(()),
                &mut Vec::new(),
            );
            if item.label == "Complete" {
                activations.cancel(first.id);
            }
            outcome
        });

        let progress = activations.current().unwrap();
        assert_eq!(progress.state, ActivationState::Cancelled);
        assert!(
            matches!(&progress.items[0].result, ItemResult::Failed { reason } if reason.contains("code 7"))
        );
        assert_eq!(progress.items[1].result, ItemResult::Completed);
        assert_eq!(progress.items[2].result, ItemResult::Cancelled);
        for log in ["failed.log", "complete.log"] {
            let contents = std::fs::read_to_string(temp.path().join(log)).unwrap();
            assert_eq!(contents.lines().map(str::trim).collect::<Vec<_>>(), ["ran"]);
        }
        assert!(!temp.path().join("skipped.log").exists());
    }

    #[test]
    fn activation_reports_failures_and_continues_without_retrying() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("missing");
        let profile = Profile {
            items: vec![
                action(
                    "Folder",
                    Target::Folder {
                        path: missing.display().to_string(),
                    },
                ),
                action(
                    "Missing program",
                    Target::Command {
                        command: CommandSpec {
                            mode: CommandMode::Argv {
                                program: "nimble-test-no-such-program".into(),
                                args: vec![],
                            },
                            env: vec![],
                            cwd: None,
                            timeout_ms: 1000,
                            max_output_bytes: 1024,
                        },
                    },
                ),
                action(
                    "URL",
                    Target::Url {
                        url: "https://example.com".into(),
                    },
                ),
            ],
            ..profile()
        };
        let activations = Activations::default();
        let launcher = FakeLauncher::default();
        let attempts = Cell::new(0);
        activations.start(&profile).unwrap();
        activations.execute(profile, |item| {
            attempts.set(attempts.get() + 1);
            execute_action(
                item,
                Platform::Linux,
                &launcher,
                |_| false,
                || Ok(()),
                &mut Vec::new(),
            )
        });
        let progress = activations.current().unwrap();
        assert_eq!(progress.state, ActivationState::Finished);
        assert!(
            matches!(&progress.items[0].result, ItemResult::Failed { reason } if reason.contains("folder"))
        );
        assert!(
            matches!(&progress.items[1].result, ItemResult::Failed { reason } if reason.contains("could not start"))
        );
        assert_eq!(progress.items[2].result, ItemResult::HandedOff);
        assert_eq!(attempts.get(), 3);
        assert_eq!(launcher.0.get(), 1);
    }

    #[test]
    fn restores_layout_and_reports_unavailable_and_wayland_honestly() {
        let mut laid_out = profile();
        laid_out.layouts.push(SavedLayout {
            platform: Platform::Linux,
            displays: vec!["DP-1".into()],
            display_names: BTreeMap::new(),
            display_work_areas: Default::default(),
            placements: vec![Placement {
                id: "p1".into(),
                item_id: "Browser".into(),
                title: String::new(),
                preferred_displays: Vec::new(),
                display_id: "DP-1".into(),
                rect: RelativeRect {
                    x: 0,
                    y: 0,
                    width: 50,
                    height: 100,
                },
                desk: None,
            }],
        });

        let desktop = FakeDesktop {
            windows: vec![Window {
                handle: 11,
                title: "Browser".into(),
                frame: Rect {
                    x: 0,
                    y: 0,
                    width: 800,
                    height: 600,
                },
            }],
            placed: RefCell::new(Vec::new()),
        };
        let displays = vec![Display {
            id: "DP-1".into(),
            name: "Desk".into(),
            work_area: Rect {
                x: 0,
                y: 0,
                width: 2000,
                height: 1000,
            },
            primary: true,
            former_name: None,
            screen: Default::default(),
            #[cfg(target_os = "macos")]
            app_kit: None,
        }];
        let plan = plan_layout(
            &laid_out,
            Platform::Linux,
            false,
            crate::tiling::TilingConfig::default(),
            || Ok((desktop, displays)),
        );
        let activations = Activations::default();
        assert_eq!(check_restore(&laid_out, Platform::Linux, false), Ok(()));
        let items = restore_items(&laid_out, Platform::Linux, &plan);
        let started = activations.start_restore(&laid_out, &items).unwrap();
        assert_eq!(started.mode, WorkspaceMode::Restore);
        assert_eq!(started.items.len(), 1);
        activations.execute_with_layout(
            &items,
            |item| restore_existing_item(&plan, item, Platform::Linux, || Ok(())),
            |cancelled, collected| {
                finalize_layout(
                    &plan,
                    collected,
                    cancelled,
                    WorkspaceMode::Restore,
                    None,
                    || Ok(()),
                )
            },
        );
        let done = activations.current().unwrap();
        assert_eq!(
            done.layout,
            Some(LayoutOutcome::Restored {
                message: "Placed 1 window.".into()
            })
        );
        assert_eq!(done.items[0].result, ItemResult::Reused);
        assert_eq!(done.items[0].placements.len(), 1);

        let denied = plan_layout::<FakeDesktop>(
            &laid_out,
            Platform::Linux,
            false,
            crate::tiling::TilingConfig::default(),
            || Err("Permission denied.".into()),
        );
        let (denied_item, denied_placements) =
            restore_existing_item(&denied, &laid_out.items[0], Platform::Linux, || Ok(()));
        assert_eq!(
            denied_item,
            ItemResult::Failed {
                reason: "Permission denied.".into()
            }
        );
        assert!(denied_placements.is_empty());
        assert_eq!(restore_items(&laid_out, Platform::Linux, &denied).len(), 1);
        assert_eq!(
            finalize_layout(
                &denied,
                &[],
                false,
                WorkspaceMode::Activate,
                None,
                || Ok(()),
            ),
            Some(LayoutOutcome::Unavailable {
                message: "Permission denied.".into()
            })
        );

        let empty_selected: LayoutPlan<'_, FakeDesktop> = LayoutPlan::Selected {
            desktop: FakeDesktop {
                windows: Vec::new(),
                placed: RefCell::new(Vec::new()),
            },
            displays: Vec::new(),
            placements: &[],
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Default::default(),
        };
        assert_eq!(
            restore_existing_item(&empty_selected, &laid_out.items[0], Platform::Linux, || Ok(
                ()
            )),
            (ItemResult::Unavailable, Vec::new())
        );
        assert!(matches!(
            finalize_layout(
                &empty_selected,
                &[],
                false,
                WorkspaceMode::Restore,
                None,
                || Ok(()),
            ),
            Some(LayoutOutcome::Unavailable { message }) if message.contains("no window placements")
        ));

        let wayland_only = plan_layout::<FakeDesktop>(
            &laid_out,
            Platform::Linux,
            true,
            crate::tiling::TilingConfig::default(),
            || panic!("Wayland must not open native X11 desktop"),
        );
        assert!(matches!(
            finalize_layout(
                &wayland_only,
                &[],
                false,
                WorkspaceMode::Activate,
                None,
                || Ok(()),
            ),
            Some(LayoutOutcome::Unavailable { message }) if message.contains("without placing windows")
        ));
    }

    #[test]
    fn restore_lists_only_items_placed_in_the_selected_display_setup() {
        let placement = |item_id: &str, display_id: &str| Placement {
            id: format!("{item_id}-{display_id}"),
            item_id: item_id.into(),
            title: String::new(),
            preferred_displays: Vec::new(),
            display_id: display_id.into(),
            rect: RelativeRect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            desk: None,
        };
        let mut profile = profile();
        profile.layouts = vec![
            SavedLayout {
                platform: Platform::Linux,
                displays: vec!["eDP-1".into()],
                display_names: BTreeMap::new(),
                display_work_areas: Default::default(),
                placements: vec![placement("Editor", "eDP-1")],
            },
            SavedLayout {
                platform: Platform::Linux,
                displays: vec!["DP-1".into()],
                display_names: BTreeMap::new(),
                display_work_areas: Default::default(),
                placements: vec![placement("Browser", "DP-1")],
            },
        ];
        let desk = vec![Display {
            id: "DP-1".into(),
            name: "Desk".into(),
            work_area: Rect {
                x: 0,
                y: 0,
                width: 2560,
                height: 1440,
            },
            primary: true,
            former_name: None,
            screen: Default::default(),
            #[cfg(target_os = "macos")]
            app_kit: None,
        }];
        let window = |handle, title: &str| Window {
            handle,
            title: title.into(),
            frame: Rect {
                x: 0,
                y: 0,
                width: 800,
                height: 600,
            },
        };
        let desktop = FakeDesktop {
            windows: vec![window(21, "Browser")],
            placed: RefCell::new(Vec::new()),
        };
        let plan = plan_layout(
            &profile,
            Platform::Linux,
            false,
            crate::tiling::TilingConfig::default(),
            || Ok((desktop, desk)),
        );
        let items = restore_items(&profile, Platform::Linux, &plan);
        assert_eq!(
            items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["Browser"]
        );

        let activations = Activations::default();
        let started = activations.start_restore(&profile, &items).unwrap();
        assert_eq!(started.items.len(), 1);
        activations.execute_with_layout(
            &items,
            |item| restore_existing_item(&plan, item, Platform::Linux, || Ok(())),
            |cancelled, collected| {
                finalize_layout(
                    &plan,
                    collected,
                    cancelled,
                    WorkspaceMode::Restore,
                    None,
                    || Ok(()),
                )
            },
        );
        let done = activations.current().unwrap();
        assert_eq!(
            done.items
                .iter()
                .map(|item| (item.id.as_str(), &item.result))
                .collect::<Vec<_>>(),
            [("Browser", &ItemResult::Reused)]
        );
        assert!(
            done.items
                .iter()
                .all(|item| item.result != ItemResult::Unavailable)
        );

        assert_eq!(
            check_restore(&profile, Platform::Windows, false),
            Err("Arrange windows for this Bench on this system first.".into())
        );
        let mut no_layouts = profile.clone();
        no_layouts.layouts.clear();
        assert_eq!(
            check_restore(&no_layouts, Platform::Linux, true),
            Err("Arrange windows or add a compositor command for this Bench first.".into())
        );
        let wayland = plan_layout::<FakeDesktop>(
            &profile,
            Platform::Linux,
            true,
            crate::tiling::TilingConfig::default(),
            || panic!("Wayland must not open native X11 desktop"),
        );
        assert!(restore_items(&profile, Platform::Linux, &wayland).is_empty());
    }

    struct StartingDesktop {
        ready_on: usize,
        calls: Cell<usize>,
        placed: RefCell<Vec<(u32, Rect)>>,
    }

    impl WindowAccess for StartingDesktop {
        type Handle = u32;

        fn windows(&self, _: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
            self.calls.set(self.calls.get() + 1);
            if self.calls.get() < self.ready_on {
                return Ok(Vec::new());
            }
            Ok(vec![Window {
                handle: 7,
                title: "Main".into(),
                frame: Rect {
                    x: 0,
                    y: 0,
                    width: 400,
                    height: 300,
                },
            }])
        }

        fn place(&self, window: &Self::Handle, _: &AppId, rect: Rect) -> Result<(), String> {
            self.placed.borrow_mut().push((*window, rect));
            Ok(())
        }
    }

    #[test]
    fn activation_places_launched_windows_and_skips_failed_launches() {
        let placements = [Placement {
            id: "editor-desk".into(),
            item_id: "Editor".into(),
            title: String::new(),
            preferred_displays: Vec::new(),
            display_id: "DP-1".into(),
            rect: RelativeRect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            desk: None,
        }];
        let plan = |ready_on| LayoutPlan::Selected {
            desktop: StartingDesktop {
                ready_on,
                calls: Cell::new(0),
                placed: RefCell::new(Vec::new()),
            },
            displays: vec![Display {
                id: "DP-1".into(),
                name: "Desk".into(),
                work_area: Rect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
                primary: true,
                former_name: None,
                screen: Default::default(),
                #[cfg(target_os = "macos")]
                app_kit: None,
            }],
            placements: &placements,
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Default::default(),
        };
        let editor = action("Editor", app("org.example.Editor"));

        let launched = plan(2);
        let results = restore_item_placements(
            &launched,
            &editor,
            Platform::Linux,
            &ItemResult::HandedOff,
            true,
            || Ok(()),
        );
        assert!(matches!(
            results.as_slice(),
            [PlacementResult::Restored { .. }]
        ));
        let LayoutPlan::Selected { desktop, .. } = &launched else {
            unreachable!()
        };
        assert_eq!(desktop.calls.get(), 2);
        assert_eq!(desktop.placed.borrow().len(), 1);

        let failed = plan(1);
        let results = restore_item_placements(
            &failed,
            &editor,
            Platform::Linux,
            &ItemResult::Failed {
                reason: "No such app.".into(),
            },
            true,
            || Ok(()),
        );
        assert_eq!(
            results,
            vec![PlacementResult::skipped(
                "Skipped because the application did not start."
            )]
        );
        let LayoutPlan::Selected { desktop, .. } = &failed else {
            unreachable!()
        };
        assert_eq!(desktop.calls.get(), 0);
        assert!(desktop.placed.borrow().is_empty());
    }

    #[test]
    fn activation_skips_the_wayland_command_after_cancellation() {
        let command = CommandSpec {
            mode: CommandMode::Shell {
                script: "echo arranged".into(),
            },
            cwd: None,
            env: Vec::new(),
            timeout_ms: 2000,
            max_output_bytes: 1024,
        };
        let plan: LayoutPlan<'_, FakeDesktop> = LayoutPlan::Wayland {
            command: Some(&command),
            has_linux_layouts: true,
        };
        let launched = Cell::new(false);
        let outcome = finalize_layout(&plan, &[], true, WorkspaceMode::Activate, None, || {
            launched.set(true);
            Ok(())
        });
        assert_eq!(
            outcome,
            Some(LayoutOutcome::Unavailable {
                message: "Skipped the Wayland compositor command after cancellation.".into()
            })
        );
        assert!(!launched.get());
    }

    #[cfg(unix)]
    #[test]
    fn wayland_command_reports_partial_or_failure() {
        let ok_cmd = CommandSpec {
            mode: CommandMode::Shell {
                script: "echo arranged".into(),
            },
            cwd: None,
            env: Vec::new(),
            timeout_ms: 2000,
            max_output_bytes: 1024,
        };
        assert!(matches!(
            run_wayland_command(&ok_cmd, || Ok(())),
            LayoutOutcome::Partial { message } if message.contains("Wayland compositor command")
        ));

        let fail_cmd = CommandSpec {
            mode: CommandMode::Shell {
                script: "echo nope >&2; exit 2".into(),
            },
            ..ok_cmd.clone()
        };
        assert!(matches!(
            run_wayland_command(&fail_cmd, || Ok(())),
            LayoutOutcome::Failed { message } if message.contains("code 2") && message.contains("nope")
        ));

        assert!(matches!(
            run_wayland_command(&ok_cmd, || Err("Folder switched.".into())),
            LayoutOutcome::Failed { message } if message == "Folder switched."
        ));
    }

    #[test]
    fn switch_tracks_history_supersedes_switches_preserves_windows_and_reruns_opted_in() {
        let activations = Activations::default();
        let launcher = FakeLauncher::default();
        let mut bench_a = profile();
        bench_a.id = "a".into();
        bench_a.name = "Bench A".into();
        let mut bench_b = profile();
        bench_b.id = "b".into();
        bench_b.name = "Bench B".into();
        let mut bench_c = profile();
        bench_c.id = "c".into();
        bench_c.name = "Bench C".into();

        let (launch_run, launch_gen) = activations.start_activate_run(&bench_a).unwrap();
        assert!(activations.is_current_run(launch_run.id, launch_gen));
        assert!(activations.start_switch_run(&bench_b).is_err());
        assert!(activations.is_busy_for(WorkspaceMode::Switch));
        assert_eq!(activations.current_bench().as_deref(), Some("a"));
        assert_eq!(activations.previous_bench(), None);
        activations.execute_run_with_layout(
            launch_run.id,
            launch_gen,
            &bench_a.items,
            |_| (ItemResult::HandedOff, Vec::new()),
            |_, _| None,
        );

        let (switch_b, gen_b) = activations.start_switch_run(&bench_b).unwrap();
        assert_eq!(activations.current_bench().as_deref(), Some("b"));
        assert_eq!(activations.previous_bench().as_deref(), Some("a"));
        assert!(!activations.is_busy_for(WorkspaceMode::Switch));
        assert!(activations.is_busy_for(WorkspaceMode::Activate));
        let (switch_c, gen_c) = activations.start_switch_run(&bench_c).unwrap();
        assert!(!activations.is_current_run(switch_b.id, gen_b));
        assert!(activations.is_current_run(switch_c.id, gen_c));
        assert_eq!(activations.current_bench().as_deref(), Some("c"));
        assert_eq!(activations.previous_bench().as_deref(), Some("b"));
        assert!(
            activations
                .execute_run_with_layout(
                    switch_b.id,
                    gen_b,
                    &bench_b.items,
                    |_| (ItemResult::HandedOff, Vec::new()),
                    |_, _| None,
                )
                .is_none()
        );

        let docs = action(
            "Docs",
            Target::Url {
                url: "https://example.com".into(),
            },
        );
        let opted = Action {
            id: "notes".into(),
            label: "Notes".into(),
            targets: PlatformTargets {
                linux: Target::Url {
                    url: "https://notes.example".into(),
                },
                ..PlatformTargets::default()
            },
        };
        let mut requested = Vec::new();
        assert_eq!(
            execute_switch_action(
                &docs,
                Platform::Linux,
                &launcher,
                |_| false,
                || Ok(()),
                &mut requested,
                &["notes".into()],
            ),
            ItemResult::Skipped
        );
        assert_eq!(
            execute_switch_action(
                &opted,
                Platform::Linux,
                &launcher,
                |_| false,
                || Ok(()),
                &mut requested,
                &["notes".into()],
            ),
            ItemResult::HandedOff
        );
        assert_eq!(launcher.0.get(), 1);

        let desktop = FakeDesktop {
            windows: vec![Window {
                handle: 77,
                title: "Main".into(),
                frame: Rect {
                    x: 0,
                    y: 0,
                    width: 400,
                    height: 300,
                },
            }],
            placed: RefCell::new(Vec::new()),
        };
        let displays = vec![crate::workspace::layout::Display {
            id: "DP-1".into(),
            name: "Main".into(),
            work_area: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 800,
            },
            primary: true,
            former_name: None,
            screen: Default::default(),
            #[cfg(target_os = "macos")]
            app_kit: None,
        }];
        let placements = vec![crate::workspace::layout::Placement {
            id: "p1".into(),
            item_id: "Editor".into(),
            title: String::new(),
            preferred_displays: Vec::new(),
            display_id: "DP-1".into(),
            rect: RelativeRect {
                x: 0,
                y: 0,
                width: 50,
                height: 100,
            },
            desk: Some("dev".into()),
        }];
        let plan = LayoutPlan::Selected {
            desktop,
            displays,
            placements: &placements,
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Default::default(),
        };
        let editor = action("Editor", app("org.example.Editor"));
        let (results, focus) = switch_item_placements(
            &plan,
            &editor,
            Platform::Linux,
            &ItemResult::Reused,
            false,
            || Ok(()),
        );
        let LayoutPlan::Selected { desktop, .. } = &plan else {
            unreachable!()
        };
        assert!(desktop.placed.borrow().is_empty());
        assert!(matches!(results[0], PlacementResult::Preserved { .. }));
        assert_eq!(focus.map(|(_, handle)| handle), Some(77));
        let finalized = finalize_layout(
            &plan,
            &results,
            false,
            WorkspaceMode::Switch,
            Some("code"),
            || Ok(()),
        );
        assert!(matches!(
            finalized,
            Some(LayoutOutcome::Partial { message })
                if message.contains("Workspace 'dev' is not supported")
                    && message.contains("Landing Workspace 'code' is not supported")
        ));
    }

    #[test]
    fn superseding_in_flight_switch_skips_remaining_items_and_finish_layout() {
        let activations = Activations::default();
        let mut bench_a = profile();
        bench_a.id = "a".into();
        bench_a.name = "Bench A".into();
        bench_a.items = vec![
            action("First", app("org.example.First")),
            action("Second", app("org.example.Second")),
        ];
        let mut bench_b = profile();
        bench_b.id = "b".into();
        bench_b.name = "Bench B".into();
        bench_b.items = vec![action("Other", app("org.example.Other"))];

        let (switch_a, gen_a) = activations.start_switch_run(&bench_a).unwrap();
        let mut seen = Vec::new();
        let finish_called = Cell::new(false);
        let outcome = activations.execute_run_with_layout(
            switch_a.id,
            gen_a,
            &bench_a.items,
            |item| {
                seen.push(item.id.clone());
                if item.id == "First" {
                    activations.start_switch_run(&bench_b).unwrap();
                }
                (
                    ItemResult::HandedOff,
                    vec![PlacementResult::Restored {
                        message: "late".into(),
                    }],
                )
            },
            |_, _| {
                finish_called.set(true);
                None
            },
        );
        assert!(outcome.is_none());
        assert_eq!(seen, ["First"]);
        assert!(
            !finish_called.get(),
            "superseded switch must not run finish_layout or focus windows"
        );
        let active = activations.current().unwrap();
        assert_eq!(active.profile_name, "Bench B");
        assert_eq!(active.mode, WorkspaceMode::Switch);
        assert_eq!(active.state, ActivationState::Running);
        assert_eq!(active.items.len(), 1);
        assert_eq!(active.items[0].id, "Other");
        assert_eq!(active.items[0].result, ItemResult::Pending);
        assert!(active.items[0].placements.is_empty());
        assert_eq!(activations.current_bench().as_deref(), Some("b"));
        assert_eq!(activations.previous_bench().as_deref(), Some("a"));
    }

    #[test]
    fn bench_snapshot_reports_honest_counts_and_notifies_on_each_step() {
        let activations = Activations::default();
        let mut items = Vec::new();
        for index in 0..37 {
            let target = match index % 3 {
                0 => Target::App {
                    app: AppId::BundleId {
                        id: format!("com.example.app{index}"),
                    },
                    folder: None,
                    args: Vec::new(),
                },
                1 => Target::Command {
                    command: CommandSpec {
                        mode: crate::runtime::action::CommandMode::Shell {
                            script: "echo hi".into(),
                        },
                        cwd: None,
                        env: Vec::new(),
                        timeout_ms: 5000,
                        max_output_bytes: 1024,
                    },
                },
                _ => Target::Url {
                    url: "https://example.com".into(),
                },
            };
            items.push(Action {
                id: format!("item-{index}"),
                label: format!("Item {index}"),
                targets: PlatformTargets {
                    windows: target.clone(),
                    macos: target.clone(),
                    linux: target,
                },
            });
        }
        let mut bench = profile();
        bench.items = items;
        bench.color = Some(6);
        bench.glyph = Some("diamond".into());
        bench.landing_desk = Some("2".into());

        let (run, generation) = activations.start_activate_run(&bench).unwrap();
        let mut snapshots = Vec::new();
        activations.execute_run_with_progress(
            run.id,
            generation,
            &bench.items,
            |item| {
                if item.id == "item-1" {
                    (
                        ItemResult::Failed {
                            reason: "app not found".into(),
                        },
                        Vec::new(),
                    )
                } else {
                    (ItemResult::Completed, Vec::new())
                }
            },
            |_, _| None,
            || {
                if let Some((snap, _)) = activations.bench_snapshot() {
                    snapshots.push((snap.settled, snap.current_label, snap.current_kind));
                }
            },
        );
        assert_eq!(snapshots.len(), 74);
        assert_eq!(
            snapshots[0],
            (0, Some("Item 0".into()), Some(BenchItemKind::App))
        );
        assert_eq!(
            snapshots[2],
            (1, Some("Item 1".into()), Some(BenchItemKind::Command))
        );
        let (final_snap, final_app) = activations.bench_snapshot().unwrap();
        assert_eq!(final_snap.total, 37);
        assert_eq!(final_snap.settled, 37);
        assert_eq!(final_snap.failed, 1);
        assert_eq!(final_snap.color, Some(6));
        assert_eq!(final_snap.glyph.as_deref(), Some("diamond"));
        assert_eq!(final_snap.landing_desk.as_deref(), Some("2"));
        assert_eq!(final_snap.detail.as_deref(), Some("Item 1: app not found"));
        assert_eq!(final_snap.detail_item.as_deref(), Some("Item 1"));
        assert_eq!(final_snap.current_label, None);
        assert_eq!(final_app, None);
    }

    #[test]
    fn bench_snapshot_tracks_unavailable_unplaced_and_superseded_sequence() {
        let activations = Activations::default();
        let make_item = |name: &str| Action {
            id: name.into(),
            label: name.into(),
            targets: PlatformTargets::default(),
        };
        let mut bench = profile();
        bench.items = vec![
            make_item("WinOnly"),
            make_item("Obsidian"),
            make_item("Figma"),
        ];
        let (run, generation) = activations.start_switch_run(&bench).unwrap();
        let (early, _) = activations.bench_snapshot().unwrap();
        activations.execute_run_with_progress(
            run.id,
            generation,
            &bench.items,
            |item| match item.id.as_str() {
                "WinOnly" => (ItemResult::Unavailable, Vec::new()),
                "Obsidian" => (ItemResult::Completed, Vec::new()),
                _ => (
                    ItemResult::HandedOff,
                    vec![
                        PlacementResult::Skipped {
                            message: "No window appeared.".into(),
                        },
                        PlacementResult::Skipped {
                            message: "Second window missing.".into(),
                        },
                    ],
                ),
            },
            |_, _| {
                Some(LayoutOutcome::Partial {
                    message: "2 windows not placed.".into(),
                })
            },
            || {},
        );
        let (snap, _) = activations.bench_snapshot().unwrap();
        assert!(!activations.is_current_sequence(early.sequence));
        assert!(activations.is_current_sequence(snap.sequence));
        assert!(snap.sequence > early.sequence);
        assert_eq!(snap.mode, WorkspaceMode::Switch);
        assert_eq!(snap.state, BenchState::Finished);
        assert_eq!(snap.settled, 3);
        assert_eq!(snap.total, 3);
        assert_eq!(snap.failed, 0);
        assert_eq!(snap.unavailable, 1);
        assert_eq!(snap.unplaced, 2);
        assert!(snap.layout_issue);
        assert_eq!(
            snap.detail.as_deref(),
            Some("WinOnly: unavailable on this platform")
        );
        assert_eq!(snap.detail_item.as_deref(), Some("WinOnly"));
    }

    #[test]
    fn a_bench_keeps_its_failed_items_until_it_runs_again() {
        let bench = |id: &str| Profile {
            id: id.into(),
            ..profile()
        };
        let activations = Activations::default();
        let run = |id: &str, result: ItemResult| {
            activations.start(&bench(id)).unwrap();
            let earlier = serde_json::json!(activations.current())["earlierFailures"].clone();
            activations.execute(bench(id), |_| result.clone());
            earlier
        };
        let failed = || ItemResult::Failed {
            reason: "No server.".into(),
        };
        let first = profile().items[0].id.clone();
        assert!(run("dev", failed()).is_null());
        for _ in 0..2 {
            let earlier = run("mail", ItemResult::Completed);
            assert_eq!(earlier["dev"][&first], "No server.");
            assert!(earlier["mail"].is_null());
        }
        assert!(run("dev", ItemResult::Completed).is_null());
        assert!(run("mail", ItemResult::Completed).is_null());
    }

    #[test]
    fn only_a_run_that_lands_names_its_landing_workspace() {
        let mut bench = profile();
        bench.landing_desk = Some("2".into());
        for (mode, named) in [
            (WorkspaceMode::Activate, true),
            (WorkspaceMode::Switch, true),
            (WorkspaceMode::Restore, false),
        ] {
            let activations = Activations::default();
            match mode {
                WorkspaceMode::Activate => activations.start_activate_run(&bench),
                WorkspaceMode::Switch => activations.start_switch_run(&bench),
                WorkspaceMode::Restore => activations.start_restore_run(&bench, &bench.items),
            }
            .unwrap();
            let (progress, _) = activations.bench_snapshot().unwrap();
            assert_eq!(progress.landing_desk.is_some(), named, "{mode:?}");
        }
    }

    #[test]
    fn bench_snapshot_and_history_include_a_successful_display_fallback() {
        let activations = Activations::default();
        let mut bench = profile();
        bench.items.truncate(1);
        let (run, generation) = activations.start_restore_run(&bench, &bench.items).unwrap();
        let outcome = "Placed 1 window. 1 went to another display because the first preference was unavailable.";
        let finished = activations
            .execute_run_with_progress(
                run.id,
                generation,
                &bench.items,
                |_| {
                    (
                        ItemResult::Completed,
                        vec![PlacementResult::Fallback {
                            message: "Preferred display unavailable. Window restored on Laptop."
                                .into(),
                        }],
                    )
                },
                |_, _| {
                    Some(LayoutOutcome::Restored {
                        message: outcome.into(),
                    })
                },
                || {},
            )
            .unwrap();
        let (snapshot, _) = activations.bench_snapshot().unwrap();
        assert_eq!(snapshot.state, BenchState::Finished);
        assert_eq!(snapshot.unplaced, 0);
        assert!(!snapshot.layout_issue);
        assert_eq!(snapshot.detail.as_deref(), Some(outcome));
        assert_eq!(snapshot.detail_item, None);
        assert_eq!(finished.shortfall(), None);
        let history = finished.activity(42).unwrap();
        assert_eq!(history.note, None);
        assert_eq!(history.display_fallback.as_deref(), Some(outcome));
        assert_eq!(
            serde_json::to_value(history).unwrap()["displayFallback"],
            outcome
        );
    }

    #[test]
    fn bench_snapshot_counts_all_skipped_restore_placements_as_unplaced() {
        let activations = Activations::default();
        let mut bench = profile();
        bench.items = vec![Action {
            id: "zed".into(),
            label: "Zed".into(),
            targets: PlatformTargets::default(),
        }];
        let (run, generation) = activations.start_restore_run(&bench, &bench.items).unwrap();
        activations.execute_run_with_progress(
            run.id,
            generation,
            &bench.items,
            |_| {
                (
                    ItemResult::Unavailable,
                    vec![
                        PlacementResult::Skipped {
                            message: "No matching Zed window is open.".into(),
                        },
                        PlacementResult::Skipped {
                            message: "Second Zed window is not open.".into(),
                        },
                    ],
                )
            },
            |_, _| {
                Some(LayoutOutcome::Partial {
                    message: "2 windows not placed.".into(),
                })
            },
            || {},
        );
        let (snap, _) = activations.bench_snapshot().unwrap();
        assert_eq!(snap.mode, WorkspaceMode::Restore);
        assert_eq!(snap.state, BenchState::Finished);
        assert_eq!(snap.unavailable, 0);
        assert_eq!(snap.unplaced, 2);
        assert!(snap.layout_issue);
        assert_eq!(
            snap.detail.as_deref(),
            Some("Zed: No matching Zed window is open.")
        );
        assert_eq!(snap.detail_item.as_deref(), Some("Zed"));
    }
}
