use std::cell::Cell;

use crate::leader::model::WorkspaceMode;
use crate::runtime::action::{Action, AppId};

use super::{
    CANCELLED,
    activation::{self, Activation, Activations, ItemResult, LayoutPlan, finalize_layout},
    apply_desk_layout, apply_desk_order, focus_switch_target, keep_focus_visible,
    layout::{PlacementResult, WindowAccess},
    notes,
    profiles::Profile,
};

pub(super) struct Run<'a> {
    pub(super) activations: &'a Activations,
    pub(super) profile: &'a Profile,
    pub(super) mode: WorkspaceMode,
    pub(super) id: u32,
    pub(super) generation: u64,
}

pub(super) struct Settled<H> {
    pub(super) placements: Vec<PlacementResult>,
    pub(super) focus: Option<(AppId, H)>,
}

impl<H> Settled<H> {
    pub(super) fn placed(placements: Vec<PlacementResult>) -> Self {
        Self {
            placements,
            focus: None,
        }
    }
}

pub(super) fn routes(mode: WorkspaceMode, reapply: bool, managed: impl FnOnce() -> bool) -> bool {
    match mode {
        WorkspaceMode::Switch => true,
        WorkspaceMode::Restore if reapply => true,
        WorkspaceMode::Activate | WorkspaceMode::Restore => managed(),
    }
}

pub(super) const fn lands(mode: WorkspaceMode) -> bool {
    !matches!(mode, WorkspaceMode::Restore)
}

impl Run<'_> {
    pub(super) fn check(&self, folder: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        if !self.activations.is_current_run(self.id, self.generation)
            || self.activations.cancelling_run(self.id, self.generation)
        {
            return Err(CANCELLED.into());
        }
        folder()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn execute<D: WindowAccess, R>(
        &self,
        plan: &LayoutPlan<'_, D>,
        items: &[Action],
        reserved: Option<R>,
        folder: impl Fn() -> Result<(), String> + Copy,
        mut run_item: impl FnMut(&Action) -> (ItemResult, Vec<PlacementResult>),
        settle: impl FnOnce(bool, &[PlacementResult]) -> Settled<D::Handle>,
        on_change: impl FnMut(),
    ) -> Option<Activation> {
        let reserved = Cell::new(reserved);
        let done = self.activations.execute_run_with_progress(
            self.id,
            self.generation,
            items,
            |item| {
                if let Err(reason) = folder() {
                    return (ItemResult::Failed { reason }, Vec::new());
                }
                run_item(item)
            },
            |cancelled, collected| {
                let settled = settle(cancelled, collected);
                let cancelled = cancelled || self.check(folder).is_err();
                drop(reserved.take());
                let layout_note = apply_desk_layout(
                    self.activations,
                    self.profile,
                    plan,
                    self.id,
                    self.generation,
                    cancelled,
                );
                let order_note =
                    apply_desk_order(self.activations, plan, self.id, self.generation, cancelled);
                let layout_note = notes(layout_note, order_note);
                let landing_note = if lands(self.mode) {
                    focus_switch_target(
                        self.activations,
                        plan,
                        self.id,
                        self.generation,
                        cancelled,
                        settled.focus.as_ref(),
                        self.profile.landing_desk.as_deref(),
                    )
                } else {
                    None
                };
                keep_focus_visible(self.activations, plan, self.id, self.generation);
                let outcome = finalize_layout(
                    plan,
                    &settled.placements,
                    cancelled,
                    self.mode,
                    None,
                    folder,
                );
                activation::with_layout_note(outcome, notes(layout_note, landing_note))
            },
            on_change,
        );
        drop(reserved);
        done
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use serde_json::{Value, json};

    use super::*;
    use crate::runtime::action::{PlatformTargets, Target};
    use crate::workspace::{MOVED, layout};

    struct Calls(RefCell<Vec<String>>);

    impl Calls {
        fn push(&self, call: impl Into<String>) {
            self.0.borrow_mut().push(call.into());
        }
    }

    impl WindowAccess for Calls {
        type Handle = u32;

        fn windows(&self, _: &AppId) -> Result<Vec<layout::Window<u32>>, String> {
            Ok(Vec::new())
        }

        fn place(&self, _: &u32, _: &AppId, _: layout::Rect) -> Result<(), String> {
            Ok(())
        }

        fn focus(&self, window: &u32, _: &AppId) -> Result<(), String> {
            self.push(format!("focus {window}"));
            Ok(())
        }

        fn select_desk(&self, desk: &str) -> Result<(), String> {
            if desk != "dev" {
                return Err("Unknown desk.".into());
            }
            self.push(format!("land {desk}"));
            Ok(())
        }

        fn focus_visible(&self) {
            self.push("visible");
        }
    }

    struct Reservation<'a>(&'a Calls);

    impl Drop for Reservation<'_> {
        fn drop(&mut self) {
            self.0.push("released");
        }
    }

    fn bench(landing: Option<&str>) -> Profile {
        let mut profile: Profile = serde_json::from_value(json!({
            "id": "dev",
            "name": "Dev",
            "items": [],
        }))
        .unwrap();
        profile.landing_desk = landing.map(Into::into);
        for id in ["docs", "notes"] {
            profile.items.push(Action {
                id: id.into(),
                label: id.into(),
                targets: PlatformTargets {
                    linux: Target::Url {
                        url: "https://example.com".into(),
                    },
                    ..PlatformTargets::default()
                },
            });
        }
        profile
    }

    fn selected() -> LayoutPlan<'static, Calls> {
        LayoutPlan::Selected {
            desktop: Calls(RefCell::new(Vec::new())),
            displays: Vec::new(),
            placements: &[],
            ambiguous: Default::default(),
            lone: Default::default(),
            exact_topology: true,
            tiling: Default::default(),
        }
    }

    fn calls<'a>(plan: &'a LayoutPlan<'_, Calls>) -> &'a Calls {
        let LayoutPlan::Selected { desktop, .. } = plan else {
            unreachable!()
        };
        desktop
    }

    fn start(activations: &Activations, profile: &Profile, mode: WorkspaceMode) -> (u32, u64) {
        let (run, generation) = match mode {
            WorkspaceMode::Activate => activations.start_activate_run(profile),
            WorkspaceMode::Switch => activations.start_switch_run(profile),
            WorkspaceMode::Restore => activations.start_restore_run(profile, &profile.items),
        }
        .unwrap();
        (run.id, generation)
    }

    fn run<'a>(activations: &'a Activations, profile: &'a Profile, mode: WorkspaceMode) -> Run<'a> {
        let (id, generation) = start(activations, profile, mode);
        Run {
            activations,
            profile,
            mode,
            id,
            generation,
        }
    }

    fn results(done: &Activation) -> Vec<Value> {
        json!(done)["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["result"]["state"].clone())
            .collect()
    }

    #[test]
    fn only_switch_and_activate_land_and_only_restore_reports_a_setup_without_placements() {
        let landing = [
            (
                WorkspaceMode::Activate,
                vec!["released", "land dev", "visible"],
            ),
            (
                WorkspaceMode::Switch,
                vec!["released", "land dev", "visible"],
            ),
            (WorkspaceMode::Restore, vec!["released", "visible"]),
        ];
        for (mode, expected) in landing {
            let plan = selected();
            let profile = bench(Some("dev"));
            let activations = Activations::default();
            let run = run(&activations, &profile, mode);
            let done = run
                .execute(
                    &plan,
                    &profile.items,
                    Some(Reservation(calls(&plan))),
                    || Ok(()),
                    |_| (ItemResult::Completed, Vec::new()),
                    |cancelled, _| {
                        assert!(!cancelled);
                        Settled {
                            placements: Vec::new(),
                            focus: Some((AppId::DesktopId { id: "ed".into() }, 7)),
                        }
                    },
                    || {},
                )
                .unwrap();
            assert_eq!(*calls(&plan).0.borrow(), expected, "{mode:?}");
            let layout = json!(done)["layout"].clone();
            if mode == WorkspaceMode::Restore {
                assert_eq!(
                    layout["message"],
                    "This display setup has no window placements configured."
                );
            } else {
                assert_eq!(layout, Value::Null, "{mode:?}");
            }
        }

        let profile = bench(None);
        let plan = selected();
        let activations = Activations::default();
        run(&activations, &profile, WorkspaceMode::Switch).execute(
            &plan,
            &profile.items,
            None::<Reservation>,
            || Ok(()),
            |_| (ItemResult::Completed, Vec::new()),
            |_, _| Settled {
                placements: Vec::new(),
                focus: Some((AppId::DesktopId { id: "ed".into() }, 7)),
            },
            || {},
        );
        assert_eq!(*calls(&plan).0.borrow(), ["focus 7", "visible"]);

        for mode in [WorkspaceMode::Activate, WorkspaceMode::Restore] {
            let profile = bench(Some("gone"));
            let plan = selected();
            let activations = Activations::default();
            let done = run(&activations, &profile, mode)
                .execute(
                    &plan,
                    &profile.items,
                    None::<Reservation>,
                    || Ok(()),
                    |_| (ItemResult::Completed, Vec::new()),
                    |_, _| Settled::placed(Vec::new()),
                    || {},
                )
                .unwrap();
            let message = json!(done)["layout"]["message"].clone();
            if mode == WorkspaceMode::Activate {
                assert_eq!(message, "Unknown desk.");
            } else {
                assert_eq!(
                    message,
                    "This display setup has no window placements configured."
                );
            }
        }
    }

    #[test]
    fn launch_and_rearrange_take_placement_only_while_nimble_does_not_manage_windows() {
        let never = || -> bool { panic!("this run does not ask whether Nimble manages windows") };
        assert!(routes(WorkspaceMode::Switch, false, never));
        assert!(routes(WorkspaceMode::Restore, true, never));
        for managed in [false, true] {
            assert_eq!(routes(WorkspaceMode::Activate, false, || managed), managed);
            assert_eq!(routes(WorkspaceMode::Restore, false, || managed), managed);
        }
    }

    #[test]
    fn a_cancelled_run_skips_the_rest_and_landing_but_still_keeps_focus_visible() {
        let profile = bench(Some("dev"));
        let plan = selected();
        let activations = Activations::default();
        let run = run(&activations, &profile, WorkspaceMode::Activate);
        let ran = Cell::new(0);
        let done = run
            .execute(
                &plan,
                &profile.items,
                Some(Reservation(calls(&plan))),
                || Ok(()),
                |_| {
                    ran.set(ran.get() + 1);
                    activations.cancel(run.id);
                    (ItemResult::Completed, Vec::new())
                },
                |cancelled, _| {
                    assert!(cancelled);
                    Settled::placed(Vec::new())
                },
                || {},
            )
            .unwrap();
        assert_eq!(ran.get(), 1);
        assert_eq!(results(&done), [json!("completed"), json!("cancelled")]);
        assert_eq!(json!(done)["state"], "cancelled");
        assert_eq!(*calls(&plan).0.borrow(), ["released", "visible"]);
    }

    #[test]
    fn a_folder_change_fails_the_remaining_items_and_skips_landing() {
        let profile = bench(Some("dev"));
        let plan = selected();
        let activations = Activations::default();
        let run = run(&activations, &profile, WorkspaceMode::Switch);
        let moved = Cell::new(false);
        let folder = || {
            if moved.get() {
                Err(MOVED.to_owned())
            } else {
                Ok(())
            }
        };
        let done = run
            .execute(
                &plan,
                &profile.items,
                None::<Reservation>,
                folder,
                |_| {
                    moved.set(true);
                    (ItemResult::Completed, Vec::new())
                },
                |cancelled, _| {
                    assert!(!cancelled);
                    Settled::placed(Vec::new())
                },
                || {},
            )
            .unwrap();
        assert_eq!(results(&done), [json!("completed"), json!("failed")]);
        assert_eq!(json!(done)["items"][1]["result"]["reason"], MOVED);
        assert_eq!(*calls(&plan).0.borrow(), ["visible"]);
    }

    #[test]
    fn a_superseded_run_leaves_focus_and_its_report_to_the_newer_run() {
        let profile = bench(Some("dev"));
        let plan = selected();
        let activations = Activations::default();
        let older = run(&activations, &profile, WorkspaceMode::Switch);
        let done = older.execute(
            &plan,
            &profile.items,
            Some(Reservation(calls(&plan))),
            || Ok(()),
            |_| {
                start(&activations, &profile, WorkspaceMode::Switch);
                (ItemResult::Completed, Vec::new())
            },
            |_, _| panic!("a replaced run never settles"),
            || {},
        );
        assert!(done.is_none());
        assert_eq!(*calls(&plan).0.borrow(), ["released"]);

        let plan = selected();
        let activations = Activations::default();
        let older = run(&activations, &profile, WorkspaceMode::Switch);
        let done = older.execute(
            &plan,
            &profile.items,
            Some(Reservation(calls(&plan))),
            || Ok(()),
            |_| (ItemResult::Completed, Vec::new()),
            |_, _| {
                start(&activations, &profile, WorkspaceMode::Switch);
                Settled {
                    placements: Vec::new(),
                    focus: Some((AppId::DesktopId { id: "ed".into() }, 7)),
                }
            },
            || {},
        );
        assert!(done.is_none());
        assert_eq!(*calls(&plan).0.borrow(), ["released"]);
    }
}
