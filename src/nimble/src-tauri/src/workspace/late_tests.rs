use std::cell::{Cell, RefCell};

use super::*;
use crate::{
    runtime::action::PlatformTargets,
    tiling::tree::Mode,
    workspace::layout::{
        Display, Placement, PlacementResult, Rect, RelativeRect, Window, WindowKind,
    },
};

#[derive(Default)]
struct Scripted {
    windows: RefCell<Vec<(u32, String)>>,
    arrives: RefCell<Option<(usize, u32, String)>>,
    reads: Cell<usize>,
    log: RefCell<Vec<String>>,
    managed: bool,
    moving: Cell<usize>,
    minimised: Cell<bool>,
    kinds: Vec<(u32, WindowKind)>,
    parked: Vec<u32>,
    refused: Vec<u32>,
    connected: RefCell<Option<Vec<Display>>>,
}

impl WindowAccess for Scripted {
    type Handle = u32;
    fn windows(&self, _: &AppId) -> Result<Vec<Window<u32>>, String> {
        self.reads.set(self.reads.get() + 1);
        let due = self
            .arrives
            .borrow()
            .as_ref()
            .is_some_and(|(reads, ..)| self.reads.get() > *reads);
        if due && let Some((_, handle, title)) = self.arrives.take() {
            self.windows.borrow_mut().push((handle, title));
        }
        Ok(self
            .windows
            .borrow()
            .iter()
            .map(|(handle, title)| Window {
                handle: *handle,
                title: title.clone(),
                frame: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            })
            .collect())
    }
    fn kind(&self, window: &u32) -> WindowKind {
        self.kinds
            .iter()
            .find(|(other, _)| other == window)
            .map_or(WindowKind::Main, |(_, kind)| *kind)
    }
    fn hidden_by_nimble(&self, window: &u32) -> bool {
        self.parked.contains(window)
    }
    fn connected_displays(&self) -> Option<Vec<Display>> {
        self.connected.borrow().clone()
    }
    fn unhide_app(&self, _: &AppId) {
        self.log.borrow_mut().push("unhide".into());
    }
    fn place(&self, window: &u32, _: &AppId, _: Rect) -> Result<(), String> {
        if self.refused.contains(window) {
            return Err("This window can't be resized.".into());
        }
        self.log.borrow_mut().push(format!("place {window}"));
        Ok(())
    }
    fn send_to_desk(&self, window: &u32, desk: &str) -> Result<(), String> {
        if desk == "Gone" {
            return Err("Unknown Workspace.".into());
        }
        if self.minimised.get() {
            return Err("The window is minimised.".into());
        }
        if self.moving.get() > 0 {
            self.moving.set(self.moving.get() - 1);
            return Err(crate::manager::WINDOW_MOVING.into());
        }
        self.log.borrow_mut().push(format!("send {window} {desk}"));
        Ok(())
    }
    fn select_desk(&self, desk: &str) -> Result<(), String> {
        self.log.borrow_mut().push(format!("show {desk}"));
        Ok(())
    }
    fn set_desk_layout(&self, desk: &str, mode: Mode) -> Result<(), String> {
        if desk == "Gone" {
            return Err("There is no Workspace with this name.".into());
        }
        self.log.borrow_mut().push(format!("{mode:?} {desk}"));
        Ok(())
    }
    fn desk_id(&self, desk: &str) -> String {
        match desk {
            "Deep work" => "deep-work".into(),
            "Post" => "mail".into(),
            _ => desk.into(),
        }
    }
    fn restore(&self, window: &u32, _: &AppId) -> Result<(), String> {
        if self.minimised.take() {
            self.log.borrow_mut().push(format!("restore {window}"));
        }
        Ok(())
    }
    fn order_desk(&self, desk: &str, windows: &[u32]) -> Result<(), String> {
        self.log
            .borrow_mut()
            .push(format!("order {windows:?} {desk}"));
        Ok(())
    }
    fn manages_desks(&self) -> bool {
        self.managed
    }
    fn routes_desks(&self) -> bool {
        true
    }
}

fn item(id: &str, folder: Option<&str>) -> Action {
    Action {
        id: id.into(),
        label: id.into(),
        targets: PlatformTargets {
            macos: Target::App {
                app: AppId::BundleId {
                    id: "com.microsoft.VSCode".into(),
                },
                folder: folder.map(str::to_owned),
                args: Vec::new(),
            },
            ..Default::default()
        },
    }
}

fn slot(item: &str, desk: Option<&str>) -> Placement {
    Placement {
        id: format!("{item}-slot"),
        item_id: item.into(),
        title: String::new(),
        preferred_displays: Vec::new(),
        display_id: "screen".into(),
        rect: RelativeRect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        desk: desk.map(str::to_owned),
    }
}

fn plan(desktop: Scripted, slots: &[Placement]) -> LayoutPlan<'_, BenchDesktop<Scripted>> {
    let routing = desktop.managed.into();
    LayoutPlan::Selected {
        desktop: BenchDesktop {
            desktop,
            routing,
            joined: Default::default(),
        },
        displays: vec![Display {
            id: "screen".into(),
            name: "Main".into(),
            primary: true,
            work_area: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 800,
            },
            former_name: None,
            screen: Default::default(),
            #[cfg(target_os = "macos")]
            app_kit: None,
        }],
        placements: slots,
        ambiguous: Default::default(),
        lone: Default::default(),
        exact_topology: true,
        tiling: Default::default(),
    }
}

fn log(plan: &LayoutPlan<'_, BenchDesktop<Scripted>>) -> Vec<String> {
    let LayoutPlan::Selected { desktop, .. } = plan else {
        unreachable!()
    };
    desktop.desktop.log.borrow().clone()
}

fn bench(layout: Option<&str>, landing: Option<&str>) -> Profile {
    serde_json::from_value(json!({
        "id": "dev",
        "name": "Dev",
        "items": [item("code", None)],
        "workspaceLayout": layout,
        "landingDesk": landing
    }))
    .unwrap()
}

const IN_DOCK: apps::Presence = apps::Presence {
    in_dock: true,
    on_screen: false,
};
const POLL: Duration = Duration::from_millis(1);
const PATIENT: Duration = Duration::from_secs(5);

#[test]
fn a_slow_app_does_not_hold_up_the_run_and_joins_its_workspace_once_its_window_opens() {
    let slots = [slot("code", Some("Dev"))];
    let plan = plan(
        Scripted {
            arrives: RefCell::new(Some((4, 7, "nimble".into()))),
            managed: true,
            ..Default::default()
        },
        &slots,
    );
    let reported = RefCell::new(Vec::new());
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let first = late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    assert_eq!(first, [PlacementResult::skipped(layout::NO_WINDOW)]);
    late.after_item(
        true,
        || Ok(()),
        |id, _| reported.borrow_mut().push(id.to_owned()),
    );
    assert!(reported.borrow().is_empty());
    late.finish(|| Ok(()), |id, _| reported.borrow_mut().push(id.to_owned()));
    assert_eq!(log(&plan), ["send 7 Dev"]);
    assert_eq!(*reported.borrow(), ["code"]);
    assert_eq!(late.focus.as_ref().map(|(_, handle)| *handle), Some(7));
}

#[test]
fn a_window_opened_by_a_later_item_is_placed_after_that_item() {
    let slots = [slot("code", None)];
    let plan = plan(Scripted::default(), &slots);
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.place(
        &item("code", None),
        &ItemResult::Reused,
        Duration::ZERO,
        Duration::ZERO,
        || Ok(()),
    );
    let LayoutPlan::Selected { desktop, .. } = &plan else {
        unreachable!()
    };
    desktop.desktop.windows.borrow_mut().push((3, "x".into()));
    late.after_item(true, || Ok(()), |_, _| {});
    assert_eq!(log(&plan), ["place 3"]);
    late.finish(|| Ok(()), |_, _| {});
    assert_eq!(log(&plan), ["place 3"], "a placed window is left alone");
}

#[test]
fn a_window_that_is_still_moving_joins_its_workspace_once_it_holds_still() {
    let slots = [slot("code", Some("Dev"))];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(7, "nimble".into())]),
            managed: true,
            moving: Cell::new(2),
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let first = late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    assert_eq!(
        first,
        [PlacementResult::skipped(crate::manager::WINDOW_MOVING)]
    );
    late.finish(|| Ok(()), |_, _| {});
    assert_eq!(log(&plan), ["send 7 Dev"]);
    assert!(matches!(
        late.results()[..],
        [PlacementResult::Restored { .. }]
    ));
}

#[test]
fn a_minimised_window_comes_back_before_it_joins_its_workspace() {
    let slots = [slot("code", Some("Dev"))];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(7, "nimble".into())]),
            managed: true,
            minimised: Cell::new(true),
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let placed = late.place(
        &item("code", None),
        &ItemResult::Reused,
        Duration::ZERO,
        Duration::ZERO,
        || Ok(()),
    );
    assert_eq!(log(&plan), ["restore 7", "send 7 Dev"]);
    assert!(
        matches!(&placed[..], [PlacementResult::Restored { message, .. }]
            if message == "Window joined Workspace 'Dev'."),
        "{placed:?}"
    );
}

#[test]
fn a_placed_window_names_its_workspace_as_the_user_does() {
    let named: Vec<crate::manager::desk_config::Named> =
        serde_json::from_value(serde_json::json!([{"id": "dev-tools", "name": "Code"}])).unwrap();
    crate::manager::desk_config::remember_live_ids(&named);
    let slots = [slot("code", Some("dev-tools"))];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(7, "nimble".into())]),
            managed: true,
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let placed = late.place(
        &item("code", None),
        &ItemResult::Reused,
        Duration::ZERO,
        Duration::ZERO,
        || Ok(()),
    );
    assert!(
        matches!(&placed[..], [PlacementResult::Restored { message, .. }]
            if message == "Window joined Workspace 'Code'."),
        "{placed:?}"
    );
}

#[test]
fn cancelling_ends_the_final_wait_and_places_nothing_more() {
    let slots = [slot("code", Some("Dev"))];
    let plan = plan(
        Scripted {
            managed: true,
            ..Default::default()
        },
        &slots,
    );
    let checks = Cell::new(0);
    let started = std::time::Instant::now();
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    late.finish(
        || {
            checks.set(checks.get() + 1);
            if checks.get() > 20 {
                Err(CANCELLED.into())
            } else {
                Ok(())
            }
        },
        |_, _| {},
    );
    assert!(started.elapsed() < PATIENT);
    assert!(log(&plan).is_empty());
}

#[test]
fn several_matching_windows_are_skipped_without_waiting() {
    let slots = [slot("code", None)];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "a".into()), (2, "b".into())]),
            ..Default::default()
        },
        &slots,
    );
    let started = std::time::Instant::now();
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    late.finish(|| Ok(()), |_, _| {});
    assert!(started.elapsed() < PATIENT);
    assert!(
        matches!(&late.results()[0], PlacementResult::Skipped { message } if message.starts_with("Several windows match."))
    );
}

#[test]
fn a_folder_item_waits_for_its_own_window_and_never_takes_the_only_open_one() {
    let slots = [slot("code", Some("Dev"))];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "lib.rs — other".into())]),
            arrives: RefCell::new(Some((3, 2, "● mod.rs — nimble".into()))),
            managed: true,
            ..Default::default()
        },
        &slots,
    );
    let code = item("code", Some("/Volumes/data/dev/nimble"));
    let LayoutPlan::Selected { desktop, .. } = &plan else {
        unreachable!()
    };
    let app = AppId::BundleId {
        id: "com.microsoft.VSCode".into(),
    };
    assert!(!folder_is_open(&plan, &app, "/Volumes/data/dev/nimble"));
    assert!(folder_is_open(&plan, &app, "/Volumes/data/dev/other"));
    desktop.desktop.reads.set(0);
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let first = late.place(
        &code,
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    assert_eq!(
        first,
        [PlacementResult::skipped(
            "No open window shows the folder 'nimble' in its title."
        )]
    );
    late.finish(|| Ok(()), |_, _| {});
    assert_eq!(log(&plan), ["send 2 Dev"]);
}

#[test]
fn windows_a_run_sends_end_up_in_their_saved_order_however_late_they_open() {
    let titled = |title: &str, desk| Placement {
        title: title.into(),
        ..slot(title, desk)
    };
    let slots = [
        titled("code", Some("Dev")),
        titled("web", Some("Mail")),
        titled("notes", Some(" Dev ")),
        titled("closed", Some("Dev")),
        titled("loose", None),
    ];
    let plan = plan(
        Scripted {
            managed: true,
            windows: RefCell::new(vec![
                (20, "web".into()),
                (30, "notes".into()),
                (40, "loose".into()),
            ]),
            ..Default::default()
        },
        &slots,
    );
    let LayoutPlan::Selected { desktop, .. } = &plan else {
        unreachable!()
    };
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    for id in ["code", "web", "notes", "closed", "loose"] {
        let launched = &ItemResult::HandedOff;
        late.place(
            &item(id, None),
            launched,
            Duration::ZERO,
            Duration::ZERO,
            || Ok(()),
        );
    }
    desktop
        .desktop
        .windows
        .borrow_mut()
        .push((10, "code".into()));
    late.finish(|| Ok(()), |_, _| {});
    desktop.desktop.log.borrow_mut().clear();
    let activations = Activations::default();
    let (run, generation) = activations.start_switch_run(&bench(None, None)).unwrap();
    let order = |id, cancelled| apply_desk_order(&activations, &plan, id, generation, cancelled);
    assert_eq!(order(run.id, true), None);
    assert_eq!(order(run.id + 1, false), None);
    assert!(log(&plan).is_empty());
    assert_eq!(order(run.id, false), None);
    assert_eq!(log(&plan), ["order [10, 30] Dev"]);
}

#[test]
fn launch_leaves_placement_with_the_manager_whether_or_not_the_bench_names_a_workspace() {
    let managed = || Scripted {
        managed: true,
        ..Default::default()
    };
    let unasked = || -> bool { panic!("the desktop says whether Nimble manages windows") };
    for slots in [[slot("code", Some(" Dev "))], [slot("code", None)]] {
        assert!(manager_places(&plan(managed(), &slots), unasked));
        assert!(!manager_places(&plan(Scripted::default(), &slots), unasked));
    }
    for on in [false, true] {
        let commands_only: LayoutPlan<'_, Scripted> = LayoutPlan::None;
        assert_eq!(manager_places(&commands_only, || on), on);
    }
}

#[test]
fn a_missing_workspace_uses_the_saved_frame_and_says_so_without_blaming_the_display() {
    let slots = [slot("code", Some("Gone"))];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "a".into())]),
            managed: true,
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.place(
        &item("code", None),
        &ItemResult::Reused,
        Duration::ZERO,
        Duration::ZERO,
        || Ok(()),
    );
    assert_eq!(log(&plan), ["place 1"]);
    let Some(layout::LayoutOutcome::Partial { message }) = activation::finalize_layout(
        &plan,
        &late.results(),
        false,
        WorkspaceMode::Activate,
        None,
        || Ok(()),
    ) else {
        panic!("a missing Workspace is reported");
    };
    assert_eq!(
        message,
        "Placed 1 window. Workspace 'Gone' unchanged: Unknown Workspace."
    );
}

#[test]
fn the_workspace_layout_is_set_once_per_named_workspace_before_landing() {
    let mut slots = [
        slot("code", Some("Dev")),
        slot("code", Some(" Dev ")),
        slot("code", Some("Gone")),
    ];
    slots[1].id = "second".into();
    let managed = || Scripted {
        managed: true,
        ..Default::default()
    };
    let selected = plan(managed(), &slots);
    let profile = bench(Some("zones"), Some("Main"));
    let activations = Activations::default();
    let (run, generation) = activations.start_switch_run(&profile).unwrap();
    let apply = |profile: &Profile, plan: &LayoutPlan<'_, BenchDesktop<Scripted>>, cancelled| {
        apply_desk_layout(&activations, profile, plan, run.id, generation, cancelled)
    };
    assert_eq!(apply(&bench(None, Some("Main")), &selected, false), None);
    assert_eq!(apply(&profile, &selected, true), None);
    assert!(log(&selected).is_empty());
    assert_eq!(
        apply(&profile, &selected, false).as_deref(),
        Some("Workspace 'Gone' layout unchanged: There is no Workspace with this name.")
    );
    focus_switch_target(
        &activations,
        &selected,
        run.id,
        generation,
        false,
        None,
        Some("Main"),
    );
    assert_eq!(log(&selected), ["Zones Dev", "Zones Main", "show Main"]);

    let loose = [slot("code", None)];
    let unnamed = bench(Some("tiles"), None);
    assert_eq!(
        apply(&unnamed, &plan(managed(), &loose), false).as_deref(),
        Some(NO_LAYOUT_DESK)
    );
    assert_eq!(
        apply(
            &profile,
            &LayoutPlan::Unavailable("No access.".into()),
            false
        )
        .as_deref(),
        Some("Workspace layout unchanged: No access.")
    );
    assert_eq!(
        apply(
            &profile,
            &LayoutPlan::Wayland {
                command: None,
                has_linux_layouts: false
            },
            false
        )
        .as_deref(),
        Some("Workspace layout is not supported on this platform.")
    );
    activations.start_switch_run(&profile).unwrap();
    assert_eq!(apply(&profile, &selected, false), None);
    assert_eq!(log(&selected).len(), 3);
}

#[test]
fn a_workspace_keeps_its_layout_whether_the_bench_names_it_or_uses_its_id() {
    for (key, desks) in [
        ("Deep work", ["deep-work", "Deep work"]),
        ("deep-work", ["Deep work", "deep-work"]),
    ] {
        let mut slots = desks.map(|desk| slot("code", Some(desk)));
        slots[1].id = "second".into();
        let selected = plan(
            Scripted {
                managed: true,
                ..Default::default()
            },
            &slots,
        );
        let mut profile = bench(Some("zones"), Some(desks[1]));
        profile.workspace_layouts = [(key.into(), "tiles".into())].into();
        let activations = Activations::default();
        let (run, generation) = activations.start_switch_run(&profile).unwrap();
        assert_eq!(
            apply_desk_layout(&activations, &profile, &selected, run.id, generation, false),
            None
        );
        assert_eq!(log(&selected), [format!("Tiles {}", desks[0])]);
    }
}

#[test]
fn applies_each_mode_only_to_enabled_destinations_in_the_selected_setup_and_landing() {
    let mut profile = bench(Some("zones"), Some("Landing"));
    profile
        .items
        .extend([item("legacy", None), item("skip", None), item("off", None)]);
    profile.disabled_items.push("off".into());
    profile.workspace_layouts = [
        ("Dev".into(), "tiles".into()),
        ("Skip".into(), "unchanged".into()),
        ("Landing".into(), "accordion".into()),
        ("Disabled".into(), "accordion".into()),
        ("Other setup".into(), "tiles".into()),
    ]
    .into();
    let setup = |id: &str, placements: Vec<Placement>| layout::SavedLayout {
        platform: Platform::Macos,
        displays: vec![id.into()],
        display_names: Default::default(),
        display_work_areas: Default::default(),
        placements,
    };
    profile.layouts = vec![
        setup(
            "screen",
            vec![
                slot("code", Some("Dev")),
                slot("legacy", Some("Legacy")),
                slot("off", Some("Disabled")),
                slot("skip", Some("Skip")),
            ],
        ),
        setup("other", vec![slot("code", Some("Other setup"))]),
    ];
    let profile = profile.enabled().unwrap();
    let LayoutPlan::Selected { displays, .. } = plan(Scripted::default(), &[]) else {
        unreachable!();
    };
    let planned = plan_layout(&profile, Platform::Macos, false, Default::default(), || {
        Ok((
            Scripted {
                managed: true,
                ..Default::default()
            },
            displays,
        ))
    });
    let selected = wrap_bench_plan(planned, true);
    let activations = Activations::default();
    let (run, generation) = activations.start_switch_run(&profile).unwrap();
    assert_eq!(
        apply_desk_layout(&activations, &profile, &selected, run.id, generation, false),
        None
    );
    assert_eq!(
        log(&selected),
        ["Tiles Dev", "Zones Legacy", "Accordion Landing"]
    );
}

#[cfg(windows)]
#[test]
fn a_bench_runs_the_version_of_an_app_installed_now() {
    let dir = tempfile::tempdir().unwrap();
    let current = dir.path().join("app-1.0.10");
    std::fs::create_dir(&current).unwrap();
    std::fs::write(current.join("Chat.exe"), "").unwrap();
    std::fs::write(dir.path().join("Update.exe"), "").unwrap();
    let saved = dir.path().join("app-1.0.9").join("Chat.exe");
    let mut chat = item("chat", None);
    chat.targets.windows = Target::App {
        app: AppId::Exe {
            path: saved.to_str().unwrap().into(),
        },
        folder: None,
        args: Vec::new(),
    };
    let profile: Profile =
        serde_json::from_value(json!({"id": "dev", "name": "Dev", "items": [chat]})).unwrap();
    let running = runnable(profile).unwrap();
    let Target::App { app, .. } = &running.items[0].targets.windows else {
        panic!("the app is missing");
    };
    assert_eq!(
        app,
        &AppId::Exe {
            path: current.join("Chat.exe").to_str().unwrap().into()
        }
    );
}

#[test]
fn disabled_items_leave_every_run_and_keep_their_settings() {
    let mut profile: Profile = serde_json::from_value(json!({
        "id": "dev",
        "name": "Dev",
        "items": [item("code", None), item("off", None)],
        "disabledItems": ["off"],
        "layouts": [{
            "platform": "macos",
            "displays": ["screen"],
            "placements": [slot("code", None), slot("off", Some("Dev"))]
        }]
    }))
    .unwrap();
    let running = profile.clone().enabled().unwrap();
    assert_eq!(running.items.len(), 1);
    assert_eq!(running.layouts[0].placements.len(), 1);
    assert_eq!(profile.items.len(), 2);
    profile.disabled_items.push("code".into());
    assert!(profile.enabled().unwrap_err().contains("is off"));
}

#[test]
fn a_running_app_without_a_window_is_reopened_and_its_window_awaited() {
    let slots = [slot("code", Some("Dev"))];
    let code = item("code", None);
    let app = AppId::BundleId {
        id: "com.microsoft.VSCode".into(),
    };
    let empty = plan(
        Scripted {
            arrives: RefCell::new(Some((3, 5, "nimble".into()))),
            managed: true,
            ..Default::default()
        },
        &slots,
    );
    assert!(lacks_a_window(&empty, &app, IN_DOCK));
    let mut late = LatePlacements::new(&empty, Platform::Macos, POLL);
    late.place(&code, &ItemResult::Reused, Duration::ZERO, PATIENT, || {
        Ok(())
    });
    late.finish(|| Ok(()), |_, _| {});
    assert_eq!(log(&empty), ["send 5 Dev"]);
    assert!(!lacks_a_window(&empty, &app, IN_DOCK));
}

#[test]
fn a_missing_title_is_named_and_still_awaited() {
    let mut slots = [slot("code", None)];
    slots[0].title = "VS Code".into();
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "nimble".into())]),
            arrives: RefCell::new(Some((3, 2, "VS Code".into()))),
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let first = late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    assert_eq!(
        first,
        [PlacementResult::skipped("No window is titled 'VS Code'.")]
    );
    late.finish(|| Ok(()), |_, _| {});
    assert_eq!(log(&plan), ["place 2"]);
}

#[test]
fn a_palette_or_a_minimised_window_never_hides_the_apps_real_window() {
    let slots = [slot("code", None)];
    for extra in [WindowKind::Other, WindowKind::Minimised, WindowKind::Fixed] {
        let plan = plan(
            Scripted {
                windows: RefCell::new(vec![(2, "Find".into()), (1, "main.rs".into())]),
                kinds: vec![(2, extra)],
                ..Default::default()
            },
            &slots,
        );
        let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
        let placed = late.place(
            &item("code", None),
            &ItemResult::Reused,
            Duration::ZERO,
            Duration::ZERO,
            || Ok(()),
        );
        assert!(
            matches!(&placed[0], PlacementResult::Restored { .. }),
            "{extra:?} {placed:?}"
        );
        assert_eq!(log(&plan), ["place 1"]);
    }
}

#[test]
fn the_main_window_takes_its_place_after_a_splash_screen() {
    for (splash, refused, desk, expected) in [
        (WindowKind::Fixed, vec![1], None, vec!["place 2"]),
        (WindowKind::Other, vec![1], None, vec!["place 2"]),
        (WindowKind::Other, vec![], None, vec!["place 1", "place 2"]),
        (
            WindowKind::Other,
            vec![],
            Some("Dev"),
            vec!["send 1 Dev", "send 2 Dev"],
        ),
    ] {
        let slots = [slot("code", desk)];
        let plan = plan(
            Scripted {
                windows: RefCell::new(vec![(1, "Splash".into())]),
                arrives: RefCell::new(Some((3, 2, "Main".into()))),
                kinds: vec![(1, splash)],
                managed: desk.is_some(),
                refused,
                ..Default::default()
            },
            &slots,
        );
        let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
        late.place(
            &item("code", None),
            &ItemResult::HandedOff,
            Duration::ZERO,
            PATIENT,
            || Ok(()),
        );
        late.finish(|| Ok(()), |_, _| {});
        assert_eq!(log(&plan), expected);
        assert!(matches!(
            &late.results()[0],
            PlacementResult::Restored { .. }
        ));
        assert_eq!(late.focus.as_ref().map(|(_, window)| *window), Some(2));
    }
}

#[test]
fn a_launched_app_whose_only_window_stays_fixed_does_not_hold_the_run() {
    let slots = [slot("code", None)];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "Calculator".into())]),
            kinds: vec![(1, WindowKind::Fixed)],
            ..Default::default()
        },
        &slots,
    );
    let started = std::time::Instant::now();
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.settle = Duration::from_millis(30);
    late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    late.finish(|| Ok(()), |_, _| {});
    let took = started.elapsed();
    assert!(
        took >= Duration::from_millis(30) && took < PATIENT,
        "{took:?}"
    );
    assert_eq!(log(&plan), ["place 1"]);
}

#[test]
fn windows_that_cannot_be_told_apart_after_a_splash_screen_are_reported() {
    let slots = [slot("code", None)];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "Splash".into())]),
            kinds: vec![(1, WindowKind::Fixed)],
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    let first = late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    assert!(matches!(&first[0], PlacementResult::Restored { .. }));
    let LayoutPlan::Selected { desktop, .. } = &plan else {
        unreachable!()
    };
    *desktop.desktop.windows.borrow_mut() = vec![(2, "a".into()), (3, "b".into())];
    late.finish(|| Ok(()), |_, _| {});
    assert!(
        matches!(&late.results()[0], PlacementResult::Skipped { message } if message.starts_with("Several windows match.")),
        "{:?}",
        late.results()
    );
}

fn renamed(windows: &[(u32, &str)], kinds: Vec<(u32, WindowKind)>) -> Scripted {
    Scripted {
        windows: RefCell::new(
            windows
                .iter()
                .map(|(id, title)| (*id, (*title).to_owned()))
                .collect(),
        ),
        kinds,
        ..Default::default()
    }
}

#[test]
fn an_only_window_whose_title_changed_still_takes_the_apps_only_place() {
    let mut slots = [slot("code", None)];
    slots[0].title = "Inbox".into();
    let with_lone = |desktop: Scripted, is_lone: bool| {
        let mut plan = plan(desktop, &slots);
        if let LayoutPlan::Selected { lone, .. } = &mut plan
            && is_lone
        {
            lone.insert("code-slot".into());
        }
        plan
    };
    let palette = vec![(2, WindowKind::Other)];
    for (windows, folder, is_lone, expected) in [
        (vec![(1, "Drafts"), (2, "Find")], None, true, true),
        (vec![(1, "Drafts"), (2, "Find")], None, false, false),
        (vec![(1, "Drafts"), (3, "Sent")], None, true, false),
        (vec![(1, "a — nimble")], Some("/dev/nimble"), true, true),
        (vec![(1, "a — other")], Some("/dev/nimble"), true, false),
    ] {
        let code = item("code", folder);
        let want: &[&str] = if expected { &["place 1"] } else { &[] };

        let running = with_lone(renamed(&windows, palette.clone()), is_lone);
        let mut late = LatePlacements::new(&running, Platform::Macos, POLL);
        late.place(
            &code,
            &ItemResult::Reused,
            Duration::ZERO,
            Duration::ZERO,
            || Ok(()),
        );
        late.finish(|| Ok(()), |_, _| {});
        assert_eq!(log(&running), want, "launch {windows:?} {folder:?}");

        let switched = with_lone(renamed(&windows, palette.clone()), is_lone);
        let (_, focus) = switch_item_placements(
            &switched,
            &code,
            Platform::Macos,
            &ItemResult::Reused,
            false,
            || Ok(()),
        );
        assert_eq!(
            focus.map(|(_, window)| window),
            expected.then_some(1),
            "switch {windows:?} {folder:?}"
        );
    }
}

#[test]
fn a_launched_apps_only_window_waits_briefly_for_the_saved_title() {
    let mut slots = [slot("code", None)];
    slots[0].title = "Inbox".into();
    for (arrives, settle, expected) in [
        (None, Duration::from_millis(30), "place 1"),
        (Some((3, 2, "Inbox".into())), PATIENT, "place 2"),
    ] {
        let mut plan = plan(
            Scripted {
                arrives: RefCell::new(arrives),
                ..renamed(&[(1, "Loading")], Vec::new())
            },
            &slots,
        );
        if let LayoutPlan::Selected { lone, .. } = &mut plan {
            lone.insert("code-slot".into());
        }
        let started = std::time::Instant::now();
        let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
        late.settle = settle;
        late.place(
            &item("code", None),
            &ItemResult::HandedOff,
            Duration::ZERO,
            PATIENT,
            || Ok(()),
        );
        late.finish(|| Ok(()), |_, _| {});
        assert!(started.elapsed() < PATIENT);
        assert_eq!(log(&plan), [expected]);
    }
}

#[test]
fn only_an_app_with_one_place_in_the_setup_counts_as_lone() {
    let mut profile = bench(None, None);
    let mut other = item("mail", None);
    other.targets.macos = Target::App {
        app: AppId::BundleId {
            id: "com.apple.mail".into(),
        },
        folder: None,
        args: Vec::new(),
    };
    profile
        .items
        .extend([item("again", Some("/dev/nimble")), other]);
    let lone = |slots: Vec<Placement>| {
        let layout = layout::SavedLayout {
            platform: Platform::Macos,
            displays: vec!["screen".into()],
            display_names: Default::default(),
            display_work_areas: Default::default(),
            placements: slots,
        };
        let mut ids: Vec<String> = layout::lone_placements(&profile, &layout)
            .into_iter()
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(
        lone(vec![slot("code", None), slot("mail", None)]),
        ["code-slot", "mail-slot"]
    );
    assert_eq!(
        lone(vec![
            slot("code", None),
            slot("again", None),
            slot("mail", None)
        ]),
        ["mail-slot"]
    );
}

#[test]
fn switch_passes_over_a_minimised_window_within_one_app() {
    let titled = |id: &str| Placement {
        id: id.into(),
        title: id.into(),
        ..slot("code", None)
    };
    let slots = [titled("Draft"), titled("Notes")];
    let plan = plan(
        renamed(
            &[(1, "Draft"), (2, "Notes")],
            vec![(1, WindowKind::Minimised)],
        ),
        &slots,
    );
    let (_, focus) = switch_item_placements(
        &plan,
        &item("code", None),
        Platform::Macos,
        &ItemResult::Reused,
        false,
        || Ok(()),
    );
    assert_eq!(focus.map(|(_, window)| window), Some(2));
}

#[test]
fn a_running_app_with_only_a_fixed_window_is_not_waited_for() {
    let slots = [slot("code", None)];
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "Calculator".into())]),
            kinds: vec![(1, WindowKind::Fixed)],
            refused: vec![1],
            ..Default::default()
        },
        &slots,
    );
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.place(
        &item("code", None),
        &ItemResult::Reused,
        Duration::ZERO,
        Duration::ZERO,
        || Ok(()),
    );
    late.after_item(true, || Ok(()), |_, _| {});
    late.finish(|| Ok(()), |_, _| {});
    let LayoutPlan::Selected { desktop, .. } = &plan else {
        unreachable!()
    };
    assert_eq!(desktop.desktop.reads.get(), 1);
    assert_eq!(
        late.results(),
        [PlacementResult::skipped("This window can't be resized.")]
    );
}

#[derive(Default)]
struct Opened(RefCell<Vec<String>>);

impl crate::runtime::executor::Launcher for Opened {
    fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), String> {
        self.0
            .borrow_mut()
            .push(format!("{program} {}", args.join(" ")));
        Ok(())
    }
}

#[test]
fn launch_shows_a_hidden_app_and_reopens_one_whose_windows_are_closed_or_unknown() {
    let code = item("code", None);
    let reopened = ["open -b com.microsoft.VSCode"];
    let hidden = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "nimble".into())]),
            ..Default::default()
        },
        &[],
    );
    let opened = Opened::default();
    let requested = RefCell::new(Vec::new());
    let back = |plan: &LayoutPlan<'_, BenchDesktop<Scripted>>, platform, presence| {
        bring_back(
            plan,
            &code,
            platform,
            &opened,
            |_| presence,
            &mut requested.borrow_mut(),
        )
    };
    assert!(!back(&hidden, Platform::Macos, IN_DOCK));
    assert_eq!(log(&hidden), ["unhide"]);
    assert!(requested.borrow().is_empty());
    assert!(opened.0.borrow().is_empty());

    let on_screen = apps::Presence {
        on_screen: true,
        ..IN_DOCK
    };
    let menu_bar_only = apps::Presence::default();
    let closed = plan(Scripted::default(), &[]);
    assert!(back(&closed, Platform::Macos, IN_DOCK));
    assert_eq!(requested.take(), [(code_app(), Vec::new())]);
    assert_eq!(opened.0.take(), reopened);
    assert!(!back(&closed, Platform::Macos, menu_bar_only));
    assert!(!back(&closed, Platform::Linux, IN_DOCK));
    assert!(requested.borrow().is_empty());

    for unknown in [
        LayoutPlan::None,
        LayoutPlan::Unavailable("Allow Nimble.".into()),
    ] {
        assert!(back(&unknown, Platform::Macos, IN_DOCK));
        assert_eq!(opened.0.take(), reopened);
        assert!(!back(&unknown, Platform::Macos, on_screen));
        assert!(!back(&unknown, Platform::Macos, menu_bar_only));
        assert!(!back(&unknown, Platform::Linux, IN_DOCK));
    }
    assert!(opened.0.borrow().is_empty());
}

#[test]
fn a_bench_without_saved_places_still_reads_its_apps_windows() {
    let profile: Profile = serde_json::from_value(json!({
        "id": "dev",
        "name": "Dev",
        "items": [item("code", None)]
    }))
    .unwrap();
    let LayoutPlan::Selected { displays, .. } = plan(Scripted::default(), &[]) else {
        unreachable!();
    };
    let planned = plan_layout(&profile, Platform::Macos, false, Default::default(), || {
        Ok((
            Scripted {
                windows: RefCell::new(vec![(4, "main.rs — nimble".into())]),
                ..Default::default()
            },
            displays,
        ))
    });
    let app = AppId::BundleId {
        id: "com.microsoft.VSCode".into(),
    };
    assert!(folder_is_open(&planned, &app, "/dev/nimble"));
    assert!(!folder_is_open(&planned, &app, "/dev/other"));
    let (placements, focus) = switch_item_placements(
        &planned,
        &profile.items[0],
        Platform::Macos,
        &ItemResult::Reused,
        false,
        || Ok(()),
    );
    assert!(placements.is_empty());
    assert_eq!(focus.map(|(_, window)| window), Some(4));

    let denied =
        plan_layout::<Scripted>(&profile, Platform::Macos, false, Default::default(), || {
            Err("Allow Nimble in System Settings.".into())
        });
    assert!(matches!(denied, LayoutPlan::None));
    assert!(folder_is_open(&denied, &app, "/dev/nimble"));

    let mut links = profile;
    links.items[0].targets.macos = Target::Url {
        url: "https://example.com".into(),
    };
    let unread =
        plan_layout::<Scripted>(&links, Platform::Macos, false, Default::default(), || {
            panic!("a Bench without apps has no windows to read")
        });
    assert!(matches!(unread, LayoutPlan::None));
}

#[test]
fn switch_brings_the_first_window_you_can_see_to_the_front() {
    let titled = |id: &str, title: &str| Placement {
        title: title.into(),
        ..slot(id, None)
    };
    let slots = [
        titled("draft", "Draft"),
        titled("notes", "Notes"),
        titled("later", "Later"),
    ];
    let windows = || {
        RefCell::new(vec![
            (1, "Draft".into()),
            (2, "Notes".into()),
            (3, "Later".into()),
        ])
    };
    let front = |desktop: Scripted, slots: &[Placement]| {
        let plan = plan(desktop, slots);
        let mut focus = None;
        for id in ["draft", "notes", "later"] {
            let (_, found) = switch_item_placements(
                &plan,
                &item(id, None),
                Platform::Macos,
                &ItemResult::Reused,
                false,
                || Ok(()),
            );
            prefer_in_view(&plan, &mut focus, found);
        }
        focus.map(|(_, window)| window)
    };
    let all = |minimised: &[u32], parked: &[u32]| Scripted {
        windows: windows(),
        kinds: minimised
            .iter()
            .map(|window| (*window, WindowKind::Minimised))
            .collect(),
        parked: parked.to_vec(),
        ..Default::default()
    };
    assert_eq!(front(all(&[], &[]), &slots), Some(1));
    assert_eq!(front(all(&[1], &[]), &slots), Some(2));
    assert_eq!(front(all(&[], &[1]), &slots), Some(2));
    assert_eq!(front(all(&[1], &[2]), &slots), Some(3));
    assert_eq!(front(all(&[1, 2, 3], &[]), &slots), Some(1));
    assert_eq!(front(all(&[1], &[2]), &[]), Some(3));
}

#[test]
fn a_title_with_a_space_at_either_end_still_finds_its_window() {
    let mut slots = [slot("code", None)];
    slots[0].title = "Notes ".into();
    let plan = plan(
        Scripted {
            windows: RefCell::new(vec![(1, "Notes ".into()), (2, "Other".into())]),
            ..Default::default()
        },
        &slots,
    );
    let (_, placed) = restore_existing_item(&plan, &item("code", None), Platform::Macos, || Ok(()));
    assert_eq!(log(&plan), ["place 1"], "{placed:?}");
}

fn code_app() -> AppId {
    AppId::BundleId {
        id: "com.microsoft.VSCode".into(),
    }
}

#[test]
fn the_home_folders_window_is_found_by_the_folders_real_name() {
    let home = crate::runtime::executor::in_home("~");
    let name = home.file_name().unwrap().to_string_lossy().into_owned();
    for folder in ["~", "~/"] {
        let slots = [slot("code", None)];
        let plan = plan(
            Scripted {
                windows: RefCell::new(vec![(1, format!("notes.md — {name}"))]),
                ..Default::default()
            },
            &slots,
        );
        assert!(folder_is_open(&plan, &code_app(), folder));
        let code = item("code", Some(folder));
        let (_, placed) = restore_existing_item(&plan, &code, Platform::Macos, || Ok(()));
        assert_eq!(log(&plan), ["place 1"], "{placed:?}");
    }
}

#[test]
fn a_second_item_for_an_app_the_run_has_opened_waits_for_its_own_window() {
    let mail = item("mail", None);
    let docs = item("docs", None);
    let run = |running: bool,
               requested: &mut crate::workspace::activation::RequestedApps,
               item: &Action,
               switch: bool| {
        let opened = Opened::default();
        let result = if switch {
            execute_switch_action(
                item,
                Platform::Macos,
                &opened,
                |_| running,
                || Ok(()),
                requested,
                &[],
            )
        } else {
            execute_action(
                item,
                Platform::Macos,
                &opened,
                |_| running,
                || Ok(()),
                requested,
            )
        };
        (result, opened.0.borrow().len())
    };
    for switch in [false, true] {
        let mut requested = Vec::new();
        assert_eq!(
            run(false, &mut requested, &mail, switch),
            (ItemResult::HandedOff, 1)
        );
        assert_eq!(
            run(true, &mut requested, &docs, switch),
            (ItemResult::AlreadyRequested, 0)
        );
        assert_eq!(
            run(true, &mut Vec::new(), &docs, switch),
            (ItemResult::Reused, 0)
        );
    }
}

#[test]
fn a_window_that_opens_after_its_display_is_unplugged_goes_to_a_connected_one() {
    let slots = [slot("code", None)];
    let plan = plan(
        Scripted {
            arrives: RefCell::new(Some((3, 7, "nimble".into()))),
            ..Default::default()
        },
        &slots,
    );
    let LayoutPlan::Selected {
        desktop, displays, ..
    } = &plan
    else {
        unreachable!()
    };
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    let mut laptop = displays[0].clone();
    laptop.id = "laptop".into();
    laptop.name = "Laptop".into();
    *desktop.desktop.connected.borrow_mut() = Some(vec![laptop]);
    late.finish(|| Ok(()), |_, _| {});
    assert_eq!(
        late.results(),
        [PlacementResult::Fallback {
            message: "Preferred display unavailable. Window restored on Laptop.".into()
        }]
    );
}

fn stopped_while_opening(
    mode: WorkspaceMode,
    title: &str,
    windows: Vec<(u32, String)>,
) -> (Vec<String>, Value) {
    let mut slots = [slot("code", None)];
    slots[0].title = title.into();
    let mut plan = plan(
        Scripted {
            windows: RefCell::new(windows),
            ..Default::default()
        },
        &slots,
    );
    if let LayoutPlan::Selected { lone, .. } = &mut plan {
        lone.insert("code-slot".into());
    }
    let mut profile = bench(None, None);
    profile.items.push(item("next", None));
    let activations = Activations::default();
    let (progress, generation) = match mode {
        WorkspaceMode::Switch => activations.start_switch_run(&profile),
        _ => activations.start_activate_run(&profile),
    }
    .unwrap();
    let run = Run {
        activations: &activations,
        profile: &profile,
        mode,
        id: progress.id,
        generation,
    };
    let folder_ok = || Ok(());
    let check = || run.check(folder_ok);
    let report = |id: &str, placements: &[PlacementResult]| {
        activations.report_placements(run.id, generation, id, placements);
    };
    let late = RefCell::new(LatePlacements::new(&plan, Platform::Macos, POLL));
    let done = run
        .execute(
            &plan,
            &profile.items,
            None::<()>,
            folder_ok,
            |item| {
                activations.cancel(run.id);
                let result = ItemResult::HandedOff;
                let placements = late.borrow_mut().place_before_stopping(
                    item,
                    &result,
                    (Duration::ZERO, PATIENT),
                    folder_ok,
                    || check().is_err(),
                );
                (result, placements)
            },
            |_, _| Settled::placed(late.borrow_mut().settle(check, report)),
            || {},
        )
        .unwrap();
    (log(&plan), json!(done))
}

#[test]
fn stop_lets_the_app_being_opened_reach_its_place_or_says_the_run_was_stopped() {
    for mode in [WorkspaceMode::Activate, WorkspaceMode::Switch] {
        let (log, done) = stopped_while_opening(mode, "", vec![(1, "nimble".into())]);
        assert_eq!(log, ["place 1"]);
        assert_eq!(done["state"], "cancelled");
        assert_eq!(done["items"][0]["placements"][0]["state"], "restored");
        assert_eq!(done["items"][1]["result"]["state"], "cancelled");

        let (log, done) = stopped_while_opening(mode, "", Vec::new());
        assert!(log.is_empty());
        assert_eq!(done["items"][0]["placements"][0]["message"], CANCELLED);
    }
}

#[test]
fn stop_places_the_only_window_of_the_app_being_opened_even_under_another_title() {
    for mode in [WorkspaceMode::Activate, WorkspaceMode::Switch] {
        let (log, done) = stopped_while_opening(mode, "Inbox", vec![(1, "Drafts".into())]);
        assert_eq!(log, ["place 1"], "{done}");
        assert_eq!(done["items"][0]["placements"][0]["state"], "restored");
    }
}

#[test]
fn an_only_window_under_another_title_goes_to_a_connected_display() {
    let mut slots = [slot("code", None)];
    slots[0].title = "Inbox".into();
    let mut plan = plan(renamed(&[(1, "Drafts")], Vec::new()), &slots);
    if let LayoutPlan::Selected {
        desktop,
        displays,
        lone,
        ..
    } = &mut plan
    {
        lone.insert("code-slot".into());
        let mut laptop = displays[0].clone();
        laptop.id = "laptop".into();
        laptop.name = "Laptop".into();
        *desktop.desktop.connected.borrow_mut() = Some(vec![laptop]);
    }
    let mut late = LatePlacements::new(&plan, Platform::Macos, POLL);
    late.settle = Duration::from_millis(5);
    late.place(
        &item("code", None),
        &ItemResult::HandedOff,
        Duration::ZERO,
        PATIENT,
        || Ok(()),
    );
    let settled = late.settle(|| Ok(()), |_, _| {});
    assert_eq!(
        settled,
        [PlacementResult::Fallback {
            message: "Preferred display unavailable. Window restored on Laptop.".into()
        }]
    );
}
