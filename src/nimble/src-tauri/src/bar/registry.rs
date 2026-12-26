//! Which bars exist, what each one shows and which readings reach it. This
//! is the bar's shared state; the native window code in each backend only
//! reads and updates it.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};

use tauri::{AppHandle, Emitter, Listener, Manager, Runtime};

use super::bench::{BenchProgress, CaughtBench};
use super::layout::{Layout, Reservation};
use super::opt_in::Wanted;
use super::panels::{OpenPanel, PanelId, Panels};
use super::{
    Display, Snapshot, Workspaces, ai_usage, bluetooth, device, front_app, github, network, opt_in,
    system, teams,
};

/// The bars' shared state, managed on every system. A backend updates it;
/// the system, device and AI readings read it to decide which bars to
/// reach, so with no bar showing nothing is sampled or checked.
#[derive(Default)]
pub(super) struct State {
    pub(super) request: AtomicU64,
    pub(super) registry: Mutex<Registry>,
}

pub(super) const STATE_CHANGED: &str = "bar://state-changed";
const BENCH_CAUGHT: &str = "bar://bench-caught";

static RESERVATIONS: RwLock<BTreeMap<String, Reservation>> = RwLock::new(BTreeMap::new());

pub(super) fn reservation(id: &str) -> Option<Reservation> {
    RESERVATIONS
        .read()
        .unwrap_or_else(|poison| poison.into_inner())
        .get(id)
        .copied()
}

fn apply_reservations(
    current: &mut BTreeMap<String, Reservation>,
    next: BTreeMap<String, Reservation>,
) -> bool {
    if *current == next {
        return false;
    }
    *current = next;
    true
}

fn sync_reservations(
    app: &AppHandle,
    reserved: BTreeMap<String, Reservation>,
    visible: bool,
    ai_widget_visible: bool,
) {
    let changed = {
        let mut current = RESERVATIONS
            .write()
            .unwrap_or_else(|poison| poison.into_inner());
        apply_reservations(&mut current, reserved)
    };
    if changed {
        crate::manager::window_settled();
    }
    if follow_visibility(app, visible, ai_widget_visible) {
        crate::manager::bar_changed();
    }
}

pub(super) fn update_reservations(app: &AppHandle) {
    let ((reserved, visible), ai_widget_visible) = {
        let state = app.state::<State>();
        let registry = state
            .registry
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        (
            reservations(&registry.panels),
            registry.has_visible_ai_widget(),
        )
    };
    sync_reservations(app, reserved, visible, ai_widget_visible);
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) fn set_reservations(app: &AppHandle, reserved: BTreeMap<String, Reservation>) {
    let ((_, visible), ai_widget_visible) = {
        let state = app.state::<State>();
        let registry = state
            .registry
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        (
            reservations(&registry.panels),
            registry.has_visible_ai_widget(),
        )
    };
    sync_reservations(app, reserved, visible, ai_widget_visible);
}

pub(super) fn listen_for_settings(
    app: &AppHandle,
    on_change: impl Fn(&AppHandle) + Send + Sync + 'static,
) {
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::bar::bar_presets::touches_bar(payload["file"].as_str()) {
            on_change(&handle);
        }
    });
}

pub(super) fn snapshot(app: &AppHandle, label: &str) -> Option<Snapshot> {
    read(app, None, |registry| {
        let panel = registry.panels.get(label)?;
        Some(registry.snapshot(label, &panel.display))
    })
}

pub(super) fn emit_snapshot(app: &AppHandle, label: &str) {
    let snapshot = {
        let state = app.state::<State>();
        let mut registry = state
            .registry
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        registry.revision += 1;
        registry.update_for(label)
    };
    if let Some(snapshot) = snapshot {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

pub(super) fn emit_snapshots(app: &AppHandle, snapshots: Vec<(String, Snapshot)>) {
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

pub(super) fn is_panel_open(app: &AppHandle, id: PanelId) -> bool {
    read(app, false, |registry| registry.details.is_open(id))
}

pub(crate) fn open_sessions(app: &AppHandle, id: PanelId) -> Vec<(String, u64)> {
    read(app, Vec::new(), |registry| registry.details.sessions(id))
}

#[cfg_attr(not(feature = "desktop-tests"), allow(dead_code))]
pub(crate) fn primary_label(app: &AppHandle) -> Option<String> {
    read(app, None, Registry::primary_label)
}

pub(super) fn publish_workspaces(
    app: &AppHandle,
    workspaces: Workspaces,
    close_overviews: impl FnOnce(Vec<(String, u64)>),
) -> bool {
    if !workspaces.managing {
        let open = open_sessions(app, PanelId::Overview);
        if !open.is_empty() {
            close_overviews(open);
        }
    }
    let Some((tabs_changed, snapshots)) = app
        .state::<State>()
        .registry
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .set_workspaces(workspaces)
    else {
        return false;
    };
    emit_snapshots(app, snapshots);
    tabs_changed
}

pub(super) fn publish_overview(
    app: &AppHandle,
    sessions: Vec<(String, u64)>,
    overview: super::overview::Overview,
) {
    for (label, session) in sessions {
        let changed = app
            .state::<State>()
            .registry
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .details
            .update(&label, session, &overview);
        if changed {
            emit_snapshot(app, &label);
        }
    }
}

pub(super) fn showing_bench_progress(app: &AppHandle) -> bool {
    read(app, false, Registry::showing_bench_progress)
}

pub(super) fn publish_bench(app: &AppHandle, progress: BenchProgress) {
    let snapshots = app
        .state::<State>()
        .registry
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .set_bench(progress);
    emit_snapshots(app, snapshots);
}

pub(super) fn catch_bench(app: &AppHandle, caught: Option<&CaughtBench>) {
    for label in read(app, Vec::new(), Registry::bench_targets) {
        let _ = app.emit_to(label, BENCH_CAUGHT, caught);
    }
}

pub(super) fn sync_system_detail(app: &AppHandle) {
    let (open, system_shown, device_shown) = read(app, (false, false, false), |registry| {
        (
            registry.details.any_system(),
            registry.has_visible_system_widget(),
            registry.has_visible_device_widget(),
        )
    });
    system::set_detail_open(app, open);
    system::set_visible(app, system_shown);
    device::set_visible(app, device_shown);
}

pub(super) fn refresh_system_detail(app: &AppHandle) {
    sync_system_detail(app);
    follow_opt_in(app);
}

pub(super) fn forget_detail(app: &AppHandle, label: &str) -> bool {
    let closed = app
        .state::<State>()
        .registry
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .details
        .close(label);
    if closed {
        refresh_system_detail(app);
    }
    closed
}

pub(super) fn remove_panel(app: &AppHandle, label: &str) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .forget_panel(label)
}

pub(super) fn prepare<R: Runtime>(app: &AppHandle<R>) {
    app.manage(State::default());
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Desk {
    pub areas: Vec<super::window::DisplayArea>,
    pub desktop_top: f64,
    pub top_only: bool,
}

static DESK: Mutex<Option<Desk>> = Mutex::new(None);

pub(super) fn keep_desk(desk: Desk) {
    *DESK.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(desk);
}

pub(super) fn last_desk() -> Option<Desk> {
    DESK.lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

pub(super) fn windows(app: &AppHandle) -> Vec<Display> {
    read(app, Vec::new(), |registry| {
        registry
            .panels
            .values()
            .map(|panel| panel.display.clone())
            .collect()
    })
}

pub(super) fn workspaces(app: &AppHandle) -> Workspaces {
    read(app, Workspaces::default(), |registry| {
        registry.workspaces.clone()
    })
}

/// The look of each display's bar, for the Leader menu to match. A bar that a
/// full-screen app hides for now still has the theme its display was given.
pub(super) fn bar_presets<R: Runtime>(app: &AppHandle<R>) -> Vec<super::menu_theme::Shown> {
    read(app, Vec::new(), Registry::bar_presets)
}

fn read<R: Runtime, T>(app: &AppHandle<R>, none: T, read: impl FnOnce(&Registry) -> T) -> T {
    app.try_state::<State>().map_or(none, |state| {
        read(
            &state
                .registry
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()),
        )
    })
}

static VISIBLE: AtomicBool = AtomicBool::new(false);

/// Whether any bar is showing.
pub(crate) fn has_visible_panels() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

/// Starts or stops the system, device and AI readings to match the bars
/// that show, so nothing is sampled or checked while no bar shows them.
/// Returns whether any bar started or stopped showing.
pub(super) fn follow_visibility(app: &AppHandle, any_shown: bool, ai_widget_shown: bool) -> bool {
    follow_opt_in(app);
    let (system_shown, device_shown) = read(app, (false, false), |registry| {
        (
            registry.has_visible_system_widget(),
            registry.has_visible_device_widget(),
        )
    });
    follow(
        &VISIBLE,
        any_shown,
        ai_widget_shown,
        system_shown,
        device_shown,
        |shown| ai_usage::set_visible(app, shown),
        |shown| system::set_visible(app, shown),
        |shown| device::set_visible(app, shown),
    )
}

#[allow(clippy::too_many_arguments)]
fn follow(
    visible: &AtomicBool,
    any_shown: bool,
    ai_widget_shown: bool,
    system_widget_shown: bool,
    device_widget_shown: bool,
    ai_usage: impl FnOnce(bool),
    system: impl FnOnce(bool),
    device: impl FnOnce(bool),
) -> bool {
    ai_usage(ai_widget_shown);
    system(system_widget_shown);
    device(device_widget_shown);
    visible.swap(any_shown, Ordering::Relaxed) != any_shown
}

pub(super) fn follow_opt_in(app: &AppHandle) {
    for (label, widget) in take_returned(app) {
        let _ = app.emit_to(&label, &opt_in::again_event(widget, &label), ());
    }

    let wanted = |widget, panel| {
        read(app, Wanted::default(), |registry| {
            registry.wants(widget, panel)
        })
    };
    network::follow(app, wanted(network::WIDGET, PanelId::Network));
    bluetooth::follow(app, wanted(bluetooth::WIDGET, PanelId::Bluetooth));
    teams::follow(app, wanted(teams::WIDGET, PanelId::Teams));
    github::follow(app, wanted(github::WIDGET, PanelId::Github));
}

fn take_returned(app: &AppHandle) -> Vec<(String, &'static str)> {
    app.try_state::<State>().map_or_else(Vec::new, |state| {
        state
            .registry
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take_returned()
    })
}

pub(super) fn widget_targets(app: &AppHandle, widget: &str, panel: PanelId) -> Vec<(String, bool)> {
    read(app, Vec::new(), |registry| {
        registry.widget_targets(widget, panel)
    })
}

/// One display's bar as the page sees it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Showing {
    pub id: String,
    pub fallback: Option<String>,
    pub area: [f64; 4],
    pub main: bool,
}

pub(super) fn showing_of<'a>(displays: impl Iterator<Item = &'a Display>) -> Vec<Showing> {
    displays
        .filter(|display| display.layout != Layout::NotchTab.name())
        .map(|display| Showing {
            id: display.id.clone(),
            fallback: display.fallback.clone(),
            area: display.area,
            main: display.primary,
        })
        .collect()
}

/// The preset each display's bar shows now, and why it fell back, if so.
pub(super) fn showing(app: &AppHandle) -> Vec<Showing> {
    read(app, Vec::new(), Registry::showing)
}

pub(super) fn has_detail(app: &AppHandle, label: &str, id: PanelId) -> bool {
    read(app, false, |registry| registry.shows_detail(label, id))
}

pub(super) fn detail_targets(app: &AppHandle, id: PanelId) -> Vec<String> {
    read(app, Vec::new(), |registry| registry.detail_targets(id))
}

pub(super) fn ai_usage_targets(app: &AppHandle, changes: ai_usage::Changes) -> Vec<(String, bool)> {
    read(app, Vec::new(), |registry| {
        registry.ai_usage_targets(changes)
    })
}

#[cfg(not(target_os = "macos"))]
pub(super) fn has_visible_device_widget(app: &AppHandle) -> bool {
    read(app, false, Registry::has_visible_device_widget)
}

pub(super) fn device_reading_targets(app: &AppHandle, changes: &device::Changes) -> Vec<String> {
    read(app, Vec::new(), |registry| {
        registry.device_reading_targets(changes)
    })
}

pub(super) fn has_system_detail(app: &AppHandle, label: &str) -> bool {
    read(app, false, |registry| registry.shows_system_detail(label))
}

pub(super) fn system_reading_targets(
    app: &AppHandle,
    changes: system::Changes,
) -> Vec<(String, bool)> {
    read(app, Vec::new(), |registry| {
        registry.system_reading_targets(changes)
    })
}

#[derive(Default)]
pub(super) struct Registry {
    pub(super) revision: u64,
    pub(super) workspaces: Workspaces,
    pub(super) front_app: Option<front_app::FrontApp>,
    pub(super) bench: Option<BenchProgress>,
    pub(super) panels: BTreeMap<String, PanelState>,
    pub(super) details: Panels,
    pub(super) followed: BTreeMap<&'static str, BTreeSet<String>>,
    pub(super) icon_sent: BTreeSet<String>,
}

#[derive(Clone, PartialEq)]
pub(super) struct PanelState {
    pub(super) display: Display,
    pub(super) shown: bool,
    pub(super) reservation: Reservation,
}

impl PanelState {
    pub(super) fn catch_up_device(
        &self,
        previous: Option<&Self>,
        reused: bool,
        send: impl FnOnce(),
    ) {
        if !self.shown || self.display.layout == Layout::NotchTab.name() {
            return;
        }
        if reused
            || previous.is_some_and(|panel| {
                !panel.shown
                    || panel.display.layout == Layout::NotchTab.name()
                    || device::Interests::from_display(&self.display)
                        .newly_visible(device::Interests::from_display(&panel.display))
            })
        {
            send();
        }
    }

    pub(super) fn notify_after_reconcile(
        &self,
        previous: Option<&Self>,
        reused: bool,
        geometry_changed: bool,
        detail_closed: bool,
        send_snapshot: impl FnOnce(),
        send_reading: impl FnOnce(),
    ) {
        let changed = previous != Some(self);
        let existing = previous.is_some();
        if detail_closed || self.shown && (reused || existing && (changed || geometry_changed)) {
            send_snapshot();
        }
        let before = previous
            .filter(|panel| panel.shown)
            .map(|panel| &panel.display);
        if self.shown
            && (reused || existing && changed)
            && (system::needs_catch_up(before, &self.display)
                || ai_usage::needs_catch_up(before, &self.display))
        {
            send_reading();
        }
    }
}

impl Workspaces {
    pub(super) fn has_content(&self, display: &Display) -> bool {
        !self.managing
            || self
                .rows
                .iter()
                .any(|row| row.belongs_to(&display.id, display.primary))
    }
}

pub(super) fn shows_front_app(display: &Display) -> bool {
    display.layout != Layout::NotchTab.name()
        && display
            .widgets
            .iter()
            .find(|widget| widget.id == "frontApp")
            .is_none_or(|widget| widget.enabled)
}

pub(super) fn shows_workspaces_panel(display: &Display) -> bool {
    super::shows_workspaces(&display.widgets)
}

pub(super) fn shows_bench_progress(display: &Display) -> bool {
    !Layout::from_name(display.layout).is_some_and(Layout::is_rail)
}

impl Registry {
    pub(super) fn workspace_tabs_changed(&self, workspaces: &Workspaces) -> bool {
        self.panels.values().any(|panel| {
            let display = &panel.display;
            has_workspace_tab(display)
                && self.workspaces.has_content(display) != workspaces.has_content(display)
        })
    }

    pub(super) fn snapshot(&self, label: &str, display: &Display) -> Snapshot {
        self.snapshot_of(label, display, true)
    }

    fn update_for(&mut self, label: &str) -> Option<Snapshot> {
        let display = &self.panels.get(label)?.display;
        let with_icon = !self.icon_sent.contains(label);
        let snapshot = self.snapshot_of(label, display, with_icon);
        if with_icon && snapshot.front_app.is_some() {
            self.icon_sent.insert(label.to_owned());
        }
        Some(snapshot)
    }

    fn updates_for(&mut self, labels: Vec<String>) -> Vec<(String, Snapshot)> {
        labels
            .into_iter()
            .filter_map(|label| {
                let snapshot = self.update_for(&label)?;
                Some((label, snapshot))
            })
            .collect()
    }

    fn snapshot_of(&self, label: &str, display: &Display, with_icon: bool) -> Snapshot {
        Snapshot {
            revision: self.revision,
            platform: crate::runtime::action::Platform::current(),
            display: display.clone(),
            workspaces: super::DisplayWorkspaces {
                managing: self.workspaces.managing,
                rows: if shows_workspaces_panel(display) {
                    super::rows_for_display(&self.workspaces.rows, &display.id, display.primary)
                } else {
                    Vec::new()
                },
            },
            front_app: self
                .front_app
                .as_ref()
                .filter(|_| shows_front_app(display))
                .map(|app| app.shown(with_icon)),
            panel: self.details.get(label).cloned(),
            bench: shows_bench_progress(display)
                .then(|| self.bench.clone())
                .flatten(),
        }
    }

    pub(super) fn workspace_rows(&self) -> usize {
        self.workspaces
            .rows
            .iter()
            .map(|row| row.display_id.as_deref())
            .collect::<BTreeSet<_>>()
            .len()
    }

    #[cfg_attr(not(feature = "desktop-tests"), allow(dead_code))]
    pub(super) fn primary_label(&self) -> Option<String> {
        self.panels
            .iter()
            .find(|(_, panel)| panel.display.primary && panel.shown)
            .or_else(|| self.panels.iter().find(|(_, panel)| panel.shown))
            .map(|(label, _)| label.clone())
    }

    pub(super) fn showing_bench_progress(&self) -> bool {
        self.panels
            .values()
            .any(|panel| panel.shown && shows_bench_progress(&panel.display))
    }

    fn bar_presets(&self) -> Vec<super::menu_theme::Shown> {
        let in_use = self
            .workspaces
            .rows
            .iter()
            .find(|row| row.focused)
            .and_then(|row| row.display_id.as_deref());
        self.panels
            .values()
            .map(|panel| super::menu_theme::Shown {
                area: panel.display.area,
                primary: panel.display.primary,
                in_use: in_use == Some(panel.display.id.as_str()),
                preset: panel.display.preset.clone(),
            })
            .collect()
    }

    /// The bars a Bench's run shows on.
    pub(super) fn bench_targets(&self) -> Vec<String> {
        self.panels
            .iter()
            .filter(|(_, panel)| panel.shown && shows_bench_progress(&panel.display))
            .map(|(label, _)| label.clone())
            .collect()
    }

    pub(super) fn layout_notice_targets(&self, display: &str) -> Vec<String> {
        self.panels
            .iter()
            .filter(|(_, panel)| {
                panel.shown
                    && panel.display.id == display
                    && !Layout::from_name(panel.display.layout).is_some_and(Layout::is_rail)
            })
            .map(|(label, _)| label.clone())
            .collect()
    }

    pub(super) fn set_bench(&mut self, next: BenchProgress) -> Vec<(String, Snapshot)> {
        if self
            .bench
            .as_ref()
            .is_some_and(|current| current == &next || next.sequence < current.sequence)
        {
            return Vec::new();
        }
        self.bench = Some(next);
        self.revision += 1;
        let labels = self
            .panels
            .iter()
            .filter(|(_, panel)| panel.shown && shows_bench_progress(&panel.display))
            .map(|(label, _)| label.clone())
            .collect();
        self.updates_for(labels)
    }

    pub(super) fn set_front_app(
        &mut self,
        next: Option<front_app::FrontApp>,
    ) -> Vec<(String, Snapshot)> {
        if self.front_app == next {
            return Vec::new();
        }
        self.front_app = next;
        self.revision += 1;
        self.icon_sent.clear();
        let labels = self
            .panels
            .iter()
            .filter(|(_, panel)| panel.shown && shows_front_app(&panel.display))
            .map(|(label, _)| label.clone())
            .collect();
        self.updates_for(labels)
    }

    pub(super) fn set_workspaces(
        &mut self,
        workspaces: Workspaces,
    ) -> Option<(bool, Vec<(String, Snapshot)>)> {
        if self.workspaces == workspaces {
            return None;
        }
        let tabs_changed = cfg!(target_os = "macos") && self.workspace_tabs_changed(&workspaces);
        let previous = std::mem::replace(&mut self.workspaces, workspaces);
        self.revision += 1;
        let managing_changed = previous.managing != self.workspaces.managing;
        let labels = self
            .panels
            .iter()
            .filter(|(label, panel)| {
                if !panel.shown {
                    return false;
                }
                let shows_ws = shows_workspaces_panel(&panel.display);
                if !shows_ws && !self.shows_detail(label, PanelId::Overview) {
                    return false;
                }
                if managing_changed {
                    return true;
                }
                shows_ws
                    && !super::draws_the_same_rows(
                        &previous.rows,
                        &self.workspaces.rows,
                        &panel.display.id,
                        panel.display.primary,
                    )
            })
            .map(|(label, _)| label.clone())
            .collect();
        Some((tabs_changed, self.updates_for(labels)))
    }

    /// The bar that takes the keyboard: the one on the `wanted` display,
    /// preferring a rail's notch tab, or else any bar that takes input.
    pub(super) fn keyboard_target(
        &self,
        wanted: Option<&str>,
        start: Option<&str>,
    ) -> Option<String> {
        let reading = reading_for(start);
        let layouts = start == Some("layout");
        let eligible = |panel: &PanelState| {
            panel.shown
                && reading.is_none_or(|widget| super::opt_in::shows(&panel.display, widget.id))
                && (!layouts || shows_workspaces_panel(&panel.display))
        };
        let on = |id: &str| {
            let mut bars = self.bars_on(id);
            bars.retain(|(_, panel)| eligible(panel));
            bars.iter()
                .find(|(_, panel)| reading.is_some() || shows_workspaces_panel(&panel.display))
                .or(bars.first())
                .map(|(label, _)| (*label).clone())
        };
        wanted
            .and_then(on)
            .or_else(|| {
                let panel = self.panels.values().find(|panel| eligible(panel))?;
                on(&panel.display.id)
            })
            .filter(|label| !layouts || self.has_current_workspace(label))
    }

    /// Whether a bar's display is showing a Workspace, whose layouts the bar can open.
    fn has_current_workspace(&self, label: &str) -> bool {
        self.panels.get(label).is_some_and(|panel| {
            self.workspaces
                .rows
                .iter()
                .any(|row| row.showing && row.display_id.as_deref() == Some(&panel.display.id))
        })
    }

    fn bars_on(&self, id: &str) -> Vec<(&String, &PanelState)> {
        let mut bars: Vec<_> = self
            .panels
            .iter()
            .filter(|(_, panel)| panel.shown && panel.display.id == id)
            .collect();
        bars.sort_by_key(|(_, panel)| {
            (
                panel.display.layout != Layout::NotchTab.name(),
                panel.display.bar,
            )
        });
        bars
    }

    #[cfg(any(test, target_os = "macos", target_os = "linux"))]
    pub(super) fn keyboard_sibling(&self, label: &str, forward: bool) -> Option<String> {
        let bars = self.bars_on(&self.panels.get(label)?.display.id);
        let at = bars.iter().position(|(bar, _)| *bar == label)?;
        let step = if forward { 1 } else { bars.len() - 1 };
        let (next, _) = bars[(at + step) % bars.len()];
        (next != label).then(|| next.clone())
    }

    pub(super) fn no_keyboard_target(&self, start: Option<&str>) -> String {
        if start == Some("layout") && self.keyboard_target(None, None).is_some() {
            let listed = self
                .panels
                .values()
                .any(|panel| panel.shown && shows_workspaces_panel(&panel.display));
            return if listed {
                "This display has no Workspace.".into()
            } else {
                "Show the Workspaces widget on the Widgets page first.".into()
            };
        }
        match reading_for(start) {
            Some(widget) if self.keyboard_target(None, None).is_some() => {
                super::opt_in::show_first(widget)
            }
            _ => "No Workspace bar is showing.".into(),
        }
    }

    fn forget_panel(&mut self, label: &str) -> bool {
        self.icon_sent.remove(label);
        self.panels.remove(label).is_some()
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub(super) fn remove_bar(&mut self, label: &str) -> bool {
        self.forget_panel(label);
        self.details.close(label)
    }

    pub(super) fn shows_detail(&self, label: &str, id: PanelId) -> bool {
        self.details.get(label).is_some_and(|panel| panel.id == id)
    }

    pub(super) fn detail_targets(&self, id: PanelId) -> Vec<String> {
        self.panels
            .iter()
            .filter(|(label, panel)| panel.shown && self.shows_detail(label, id))
            .map(|(label, _)| label.clone())
            .collect()
    }

    pub(super) fn shows_system_detail(&self, label: &str) -> bool {
        self.details
            .get(label)
            .is_some_and(|panel| panel.id.is_system())
    }

    pub(super) fn has_visible_ai_widget(&self) -> bool {
        self.panels
            .values()
            .any(|panel| panel.shown && ai_usage::shows_widget(&panel.display))
    }

    pub(super) fn has_visible_system_widget(&self) -> bool {
        self.panels.iter().any(|(label, panel)| {
            panel.shown && (system::shows_any(&panel.display) || self.shows_system_detail(label))
        })
    }

    pub(super) fn has_visible_device_widget(&self) -> bool {
        self.panels.iter().any(|(label, panel)| {
            panel.shown
                && (device::Interests::from_display(&panel.display).any()
                    || self
                        .details
                        .get(label)
                        .is_some_and(|panel| panel.id.is_device()))
        })
    }

    pub(super) fn widget_targets(&self, widget: &str, id: PanelId) -> Vec<(String, bool)> {
        self.panels
            .iter()
            .filter(|(_, panel)| panel.shown && opt_in::shows(&panel.display, widget))
            .map(|(label, _)| (label.clone(), self.shows_detail(label, id)))
            .collect()
    }

    pub(super) fn take_returned(&mut self) -> Vec<(String, &'static str)> {
        let mut returned = Vec::new();
        for (panel, widget) in opt_in::watched() {
            let now: BTreeSet<String> = self
                .widget_targets(widget, panel)
                .into_iter()
                .map(|(label, _)| label)
                .collect();
            let before = self.followed.insert(widget, now.clone());
            if let Some(before) = before.filter(|before| !before.is_empty()) {
                returned.extend(now.difference(&before).map(|label| (label.clone(), widget)));
            }
        }
        returned
    }

    pub(super) fn wants(&self, widget: &str, id: PanelId) -> Wanted {
        let targets = self.widget_targets(widget, id);
        Wanted {
            shown: !targets.is_empty(),
            detail: targets.iter().any(|(_, open)| *open),
        }
    }

    pub(super) fn showing(&self) -> Vec<Showing> {
        showing_of(self.panels.values().map(|panel| &panel.display))
    }

    pub(super) fn ai_usage_targets(&self, changes: ai_usage::Changes) -> Vec<(String, bool)> {
        self.panels
            .iter()
            .filter(|(_, panel)| panel.shown)
            .filter_map(|(label, panel)| {
                let detail_open = self.shows_detail(label, PanelId::AiUsage);
                let ring = changes.summary && ai_usage::shows_widget(&panel.display);
                let panel_changed = detail_open && (changes.detail || changes.summary);
                (ring || panel_changed).then(|| (label.clone(), detail_open))
            })
            .collect()
    }

    pub(super) fn device_reading_targets(&self, changes: &device::Changes) -> Vec<String> {
        self.panels
            .iter()
            .filter(|(label, panel)| {
                panel.shown
                    && panel.display.layout != Layout::NotchTab.name()
                    && changes.affects(
                        device::Interests::from_display(&panel.display),
                        self.details
                            .get(label)
                            .is_some_and(|panel| panel.id.is_device()),
                    )
            })
            .map(|(label, _)| label.clone())
            .collect()
    }

    pub(super) fn system_reading_targets(&self, changes: system::Changes) -> Vec<(String, bool)> {
        self.panels
            .iter()
            .filter(|(_, panel)| panel.shown)
            .filter_map(|(label, panel)| {
                let detail_open = self.shows_system_detail(label);
                let detail_changed =
                    detail_open && (changes.detail || changes.cpu || changes.memory);
                (detail_changed || changes.affects(&panel.display))
                    .then(|| (label.clone(), detail_open))
            })
            .collect()
    }
}

/// A display id as a window label. Tauri labels allow only letters, digits
/// and `-`, `/`, `:` and `_`; Windows display ids carry `\\`, `#`, `{` and
/// `}`, so every other character becomes `_`. macOS UUIDs pass unchanged.
fn label_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | ':' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub(super) fn label(id: &str) -> String {
    format!("bar-{}", label_id(id))
}

/// The window label of a display's bar after its first: `bar-<id>:bar<n>`.
/// The colon keeps it apart from another display's ID ending in a number.
pub(super) fn extra_label(id: &str, bar: usize) -> String {
    format!("bar-{}:bar{bar}", label_id(id))
}

pub(super) fn tab_label(id: &str) -> String {
    format!("bar-{}-tab", label_id(id))
}

pub(super) fn has_workspace_tab(display: &Display) -> bool {
    display.bar == 0 && tab_round_notch(display) && super::shows_workspaces(&display.widgets)
}

fn tab_round_notch(display: &Display) -> bool {
    display.notch_height > 0.0
        && super::styles::get(&display.preset.skin).is_some_and(|style| style.workspace_tab)
        && display
            .shape
            .as_ref()
            .is_some_and(|shape| shape.side != "top")
}

pub(super) fn label_for(display: &Display) -> String {
    if display.layout == Layout::NotchTab.name() {
        tab_label(&display.id)
    } else if display.bar > 0 {
        extra_label(&display.id, display.bar)
    } else {
        label(&display.id)
    }
}
pub(super) fn pass_start(forward: bool) -> &'static str {
    if forward { "first" } else { "last" }
}

fn first_bar_label(label: &str) -> &str {
    if let Some(bar) = label.strip_suffix("-tab") {
        return bar;
    }
    label
        .rsplit_once(":bar")
        .filter(|(_, index)| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(label, |(bar, _)| bar)
}

/// Whether `label` is a display's first bar: not its Workspace tab and not
/// one of its preset's further bars.
pub(super) fn display_label_is_bar(label: &str) -> bool {
    first_bar_label(label) == label
}

pub(super) fn steps_aside(label: &str, aside: Option<&str>) -> bool {
    aside == Some(first_bar_label(label))
}

fn reading_for(start: Option<&str>) -> Option<super::widgets::Widget> {
    start
        .filter(|start| !matches!(*start, "layout" | "overview"))
        .and_then(super::widgets::by_panel_name)
}
pub(super) fn commit_detail(
    registry: &Mutex<Registry>,
    label: &str,
    detail: OpenPanel,
    send_device: impl FnOnce(&str),
) {
    let catch_up_device = detail.id.is_device();
    registry.lock().unwrap().details.open(label, detail);
    if catch_up_device {
        send_device(label);
    }
}
pub(super) fn reservations(
    panels: &BTreeMap<String, PanelState>,
) -> (BTreeMap<String, Reservation>, bool) {
    let mut reserved: BTreeMap<String, Reservation> = BTreeMap::new();
    for panel in panels.values() {
        let entry = reserved.entry(panel.display.id.clone()).or_default();
        *entry = combine(*entry, panel.reservation);
    }
    (reserved, panels.values().any(|panel| panel.shown))
}

pub(super) fn combine(first: Reservation, second: Reservation) -> Reservation {
    Reservation {
        top: first.top.max(second.top),
        left: first.left.or(second.left),
        right: first.right.or(second.right),
        bottom: match (first.bottom, second.bottom) {
            (Some(one), Some(other)) => Some(one.min(other)),
            (one, other) => one.or(other),
        },
    }
}

#[cfg(test)]
fn test_shape(layout: Layout) -> Option<super::screens::Shape> {
    use super::bar_presets::{Align, Finish, Length};
    if layout == Layout::NotchTab {
        return None;
    }
    let rail = layout.is_rail();
    Some(super::screens::Shape {
        side: if rail { "left" } else { "top" },
        length: Length::Full,
        thickness: if rail { 48 } else { 32 },
        margin: 0,
        radius: 0,
        align: Align::Centre,
        finish: Finish::Plain,
        start: vec!["frontApp".into()],
        centre: if rail {
            Vec::new()
        } else {
            vec!["workspaces".into()]
        },
        end: vec!["cpu".into(), "memory".into(), "clock".into()],
    })
}

#[cfg(test)]
pub(in crate::bar) fn test_panel(id: &str, shown: bool, bottom: i32) -> (String, PanelState) {
    let display = Display {
        id: id.into(),
        notch_width: 0.0,
        notch_height: 0.0,
        notch_offset: 0.0,
        layout: "full",
        narrow: false,
        widgets: Vec::new(),
        preset: super::preset::Preset::default(),
        bar_preset: String::new(),
        fallback: None,
        primary: false,
        window_sides: None,
        bar: 0,
        area: [0.0; 4],
        frame: [0.0; 4],
        shape: test_shape(Layout::Full),
        kind: "external",
        drawn_notch: false,
        more_bars: false,
        hidden_percentages: Vec::new(),
    };
    (
        label(id),
        PanelState {
            display,
            shown,
            reservation: Reservation {
                top: Some(bottom),
                ..Reservation::default()
            },
        },
    )
}

#[cfg(test)]
mod tests {
    use super::test_panel as panel;
    use super::*;
    use crate::bar::layout::Frame;
    use crate::bar::{edge, settings};

    #[test]
    fn the_page_learns_each_display_s_fallback_without_tabs() {
        let mut registry = Registry::default();
        let (label_a, mut a) = panel("a", true, 40);
        a.display.bar_preset = "floating-bar".into();
        a.display.fallback = Some("GNOME can only show a floating bar".into());
        let mut tab = a.clone();
        tab.display.layout = Layout::NotchTab.name();
        tab.display.shape = None;
        tab.display.bar_preset = "outer-rail".into();
        registry.panels.insert(label_a, a);
        registry.panels.insert(tab_label("a"), tab);
        assert_eq!(
            registry.showing(),
            [Showing {
                id: "a".into(),
                fallback: Some("GNOME can only show a floating bar".into()),
                area: [0.0; 4],
                main: false,
            }]
        );
    }

    fn top(bottom: i32) -> Reservation {
        Reservation {
            top: Some(bottom),
            ..Reservation::default()
        }
    }

    #[test]
    fn notch_tab_content_follows_display_assignments_and_the_management_status() {
        let (_, panel) = panel("external", true, 32);
        let mut display = panel.display;
        let mut workspaces = Workspaces::default();
        assert!(workspaces.has_content(&display));
        workspaces.managing = true;
        assert!(!workspaces.has_content(&display));
        workspaces.rows.push(super::super::Workspace {
            name: "Code".into(),
            label: "Code".into(),
            display_id: Some("external".into()),
            showing: false,
            focused: false,
            windows: 0,
        });
        assert!(workspaces.has_content(&display));
        workspaces.rows[0].display_id = None;
        assert!(!workspaces.has_content(&display));
        display.primary = true;
        assert!(workspaces.has_content(&display));
    }

    #[test]
    fn monolith_s_workspace_tab_changes_only_when_its_display_gains_or_loses_content() {
        use crate::bar::bar_presets::{Align, Finish, Length};
        let (label, mut rail) = panel("external", true, 32);
        rail.display.layout = Layout::RailLeft.name();
        rail.display.notch_height = 32.0;
        rail.display.preset.skin = "monolith".into();
        rail.display.shape = Some(crate::bar::screens::Shape {
            side: "left",
            length: Length::Floating,
            thickness: 48,
            margin: 8,
            radius: 10,
            align: Align::Centre,
            finish: Finish::Plain,
            start: Vec::new(),
            centre: vec!["workspaces".into()],
            end: Vec::new(),
        });
        let mut registry = Registry {
            workspaces: Workspaces {
                managing: true,
                rows: vec![super::super::Workspace {
                    name: "Code".into(),
                    label: "Code".into(),
                    display_id: Some("primary".into()),
                    showing: false,
                    focused: false,
                    windows: 0,
                }],
            },
            panels: BTreeMap::from([(label.clone(), rail)]),
            ..Registry::default()
        };
        let mut moved = registry.workspaces.clone();
        moved.rows[0].windows = 1;
        assert!(!registry.workspace_tabs_changed(&moved));
        moved.rows[0].display_id = Some("external".into());
        assert!(registry.workspace_tabs_changed(&moved));
        let before = std::mem::replace(&mut registry.workspaces, moved);
        assert!(registry.workspace_tabs_changed(&before));

        registry.panels.get_mut(&label).unwrap().display.widgets = vec![settings::WidgetSetting {
            id: "workspaces".into(),
            enabled: false,
            zone: None,
        }];
        assert!(!registry.workspace_tabs_changed(&before));
    }

    #[test]
    fn a_bar_hidden_by_a_full_screen_app_still_gives_the_menu_its_look() {
        let (label, mut only) = panel("a", false, 32);
        only.display.preset.skin = "ember".into();
        let mut registry = Registry::default();
        assert!(registry.bar_presets().is_empty());
        registry.panels.insert(label, only);
        let skins: Vec<_> = registry
            .bar_presets()
            .into_iter()
            .map(|bar| bar.preset.skin)
            .collect();
        assert_eq!(skins, ["ember"]);
    }

    #[test]
    fn a_pressed_bench_shows_on_the_bars_that_will_show_its_run() {
        let (shown, bar) = panel("a", true, 32);
        let (hidden, other) = panel("b", false, 32);
        let (rail, mut side) = panel("c", true, 32);
        side.display.layout = Layout::RailLeft.name();
        let registry = Registry {
            panels: BTreeMap::from([(shown.clone(), bar), (hidden, other), (rail, side)]),
            ..Registry::default()
        };
        assert_eq!(registry.bench_targets(), [shown]);
    }

    #[test]
    fn only_a_shown_bar_that_is_not_a_rail_shows_bench_progress() {
        let mut registry = Registry::default();
        assert!(!registry.showing_bench_progress());
        let (label, bar) = panel("a", false, 32);
        registry.panels.insert(label.clone(), bar);
        assert!(!registry.showing_bench_progress());
        registry.panels.get_mut(&label).unwrap().shown = true;
        assert!(registry.showing_bench_progress());
        registry.panels.get_mut(&label).unwrap().display.layout = Layout::RailLeft.name();
        assert!(!registry.showing_bench_progress());
    }

    #[test]
    fn a_layout_notice_goes_to_the_shown_bar_or_notch_tab_on_its_own_display() {
        let (bar, other) = (panel("a", true, 32), panel("b", true, 32));
        let mut registry = Registry {
            panels: BTreeMap::from([bar, other]),
            ..Registry::default()
        };
        assert_eq!(registry.layout_notice_targets("a"), [label("a")]);
        assert!(registry.layout_notice_targets("missing").is_empty());

        let rail = registry.panels.get_mut(&label("a")).unwrap();
        rail.display.layout = Layout::RailLeft.name();
        let mut tab = rail.clone();
        tab.display.layout = Layout::NotchTab.name();
        tab.display.shape = None;
        registry.panels.insert("bar-a-tab".into(), tab);
        assert_eq!(registry.layout_notice_targets("a"), ["bar-a-tab"]);
        registry.panels.get_mut("bar-a-tab").unwrap().shown = false;
        assert!(registry.layout_notice_targets("a").is_empty());
    }

    #[test]
    fn closing_a_bar_releases_its_space_and_hiding_does_not() {
        let mut panels = BTreeMap::from([panel("a", true, 32), panel("b", false, 40)]);
        let (reserved, visible) = reservations(&panels);
        assert_eq!(
            reserved,
            BTreeMap::from([("a".into(), top(32)), ("b".into(), top(40))])
        );
        assert!(visible);
        panels.remove(&label("a"));
        let (reserved, visible) = reservations(&panels);
        assert_eq!(reserved, BTreeMap::from([("b".into(), top(40))]));
        assert!(!visible);
        panels.clear();
        assert_eq!(reservations(&panels), (BTreeMap::new(), false));
    }

    #[test]
    fn a_returning_bar_gets_the_reading_it_missed_while_another_bar_stayed_visible() {
        let (a, shown_a) = panel("a", true, 32);
        let (b, shown_b) = panel("b", true, 40);
        let cpu_changed = system::Changes {
            cpu: true,
            memory: false,
            detail: false,
        };
        let unchanged = system::Changes {
            cpu: false,
            memory: false,
            detail: false,
        };

        for reused in [false, true] {
            let mut registry = Registry::default();
            let mut received = BTreeMap::from([(a.clone(), 20), (b.clone(), 20)]);
            registry.panels.insert(b.clone(), shown_b.clone());
            if !reused {
                registry.panels.extend([panel("a", false, 32)]);
            }

            let current_cpu = 35;
            let targets = registry.system_reading_targets(cpu_changed);
            assert_eq!(targets, [(b.clone(), false)]);
            for (target, _) in targets {
                received.insert(target, current_cpu);
            }
            assert_eq!(received[&a], 20);
            assert_eq!(received[&b], current_cpu);

            let previous = registry.panels.insert(a.clone(), shown_a.clone());
            assert!(registry.system_reading_targets(unchanged).is_empty());
            shown_a.notify_after_reconcile(
                previous.as_ref(),
                reused,
                false,
                false,
                || {},
                || {
                    received.insert(a.clone(), current_cpu);
                },
            );
            assert_eq!(received[&a], current_cpu);
        }
    }

    #[test]
    fn device_changes_skip_uninterested_bars_and_catch_up_on_demand() {
        let (a, disabled_bar) = {
            let (label, mut bar) = panel("a", true, 32);
            bar.display.widgets.push(settings::WidgetSetting {
                id: "battery".into(),
                enabled: false,
                zone: None,
            });
            (label, bar)
        };
        let (b, enabled_bar) = panel("b", true, 32);
        let (hidden, hidden_bar) = panel("hidden", false, 32);
        let registry = Mutex::new(Registry {
            panels: BTreeMap::from([
                (a.clone(), disabled_bar.clone()),
                (b.clone(), enabled_bar),
                (hidden, hidden_bar),
            ]),
            ..Registry::default()
        });
        let changes = device::Changes::battery_only();
        let mut cache = device::Snapshot::default();
        cache.revision = 2;
        let mut received = BTreeMap::from([(a.clone(), 1), (b.clone(), 1)]);
        let deliver =
            |label: &str, cache: &device::Snapshot, received: &mut BTreeMap<String, u64>| {
                device::deliver_current(
                    label,
                    || cache.clone(),
                    |label, reading| {
                        received.insert(label.to_owned(), reading.revision);
                    },
                );
            };
        for label in registry.lock().unwrap().device_reading_targets(&changes) {
            deliver(&label, &cache, &mut received);
        }
        assert_eq!(received, BTreeMap::from([(a.clone(), 1), (b.clone(), 2)]));

        commit_detail(
            &registry,
            &a,
            OpenPanel {
                id: PanelId::Clock,
                session: 1,
                width: 440.0,
                height: 340.0,
                inset: 0.0,
                last_start: 100.0,
                overview: None,
            },
            |label| deliver(label, &cache, &mut received),
        );
        assert_eq!(received[&a], cache.revision);
        let mut registry = registry.into_inner().unwrap();
        assert_eq!(
            registry.device_reading_targets(&changes),
            vec![a.clone(), b.clone()]
        );
        registry.details.close(&a);
        assert_eq!(registry.device_reading_targets(&changes), vec![b.clone()]);

        cache.revision = 3;
        let mut enabled = disabled_bar.clone();
        enabled.display.widgets[0].enabled = true;
        enabled.catch_up_device(Some(&disabled_bar), false, || {
            deliver(&a, &cache, &mut received)
        });
        assert_eq!(received[&a], cache.revision);
        enabled.catch_up_device(Some(&enabled), false, || {
            panic!("unchanged widget visibility")
        });
        registry.panels.insert(a.clone(), enabled);
        assert_eq!(registry.device_reading_targets(&changes), vec![a, b]);
    }

    #[test]
    fn a_returning_bar_catches_up_while_another_bar_kept_the_watch_running() {
        let network = vec![settings::WidgetSetting {
            id: "network".into(),
            enabled: true,
            zone: None,
        }];
        let (a, mut first) = panel("a", true, 32);
        let (b, mut second) = panel("b", true, 32);
        first.display.widgets = network.clone();
        second.display.widgets = network;
        let mut registry = Registry {
            panels: BTreeMap::from([
                (a.clone(), first),
                (b.clone(), second),
                panel("c", true, 32),
            ]),
            ..Registry::default()
        };
        let mut show = |shown: [bool; 2]| {
            for (label, shown) in [&a, &b].into_iter().zip(shown) {
                registry.panels.get_mut(label).unwrap().shown = shown;
            }
            registry.take_returned()
        };
        assert_eq!(show([true, true]), [], "the first reading reaches both");
        assert_eq!(show([true, false]), []);
        assert_eq!(show([true, true]), [(b.clone(), "network")]);
        assert_eq!(show([true, true]), [], "once");
        assert_eq!(show([true, false]), []);
        assert_eq!(show([false, true]), [(b.clone(), "network")]);
        assert_eq!(show([false, false]), []);
        assert_eq!(show([true, true]), [], "the watch starts again for both");
        assert_eq!(
            opt_in::again_event("network", &b),
            "bar://network-reading/bar-b/again"
        );
    }

    #[test]
    fn a_returning_bar_catches_up_on_teams() {
        let widgets = vec![settings::WidgetSetting {
            id: "teams".into(),
            enabled: true,
            zone: None,
        }];
        let (a, mut first) = panel("a", true, 32);
        let (b, mut second) = panel("b", false, 32);
        first.display.widgets = widgets.clone();
        second.display.widgets = widgets;
        let mut registry = Registry {
            panels: BTreeMap::from([(a, first), (b.clone(), second)]),
            ..Registry::default()
        };
        assert_eq!(registry.take_returned(), []);
        registry.panels.get_mut(&b).unwrap().shown = true;
        assert_eq!(registry.take_returned(), [(b, "teams")]);
    }

    #[test]
    fn an_opt_in_widget_is_watched_only_while_a_visible_bar_shows_it() {
        let (a, mut shown) = panel("a", true, 32);
        let mut registry = Registry {
            panels: BTreeMap::from([(a.clone(), shown.clone()), panel("b", true, 32)]),
            ..Registry::default()
        };
        let wants = |registry: &Registry| registry.wants("network", PanelId::Network);
        assert_eq!(wants(&registry), Wanted::default(), "nobody added it");

        shown.display.widgets = vec![settings::WidgetSetting {
            id: "network".into(),
            enabled: true,
            zone: None,
        }];
        registry.panels.insert(a.clone(), shown.clone());
        assert_eq!(
            registry.widget_targets("network", PanelId::Network),
            [(a.clone(), false)]
        );
        assert_eq!(
            wants(&registry),
            Wanted {
                shown: true,
                detail: false
            }
        );
        registry.details.open(
            &a,
            OpenPanel {
                id: PanelId::Network,
                session: 1,
                width: 340.0,
                height: 240.0,
                inset: 0.0,
                last_start: 0.0,
                overview: None,
            },
        );
        assert!(wants(&registry).detail);
        assert!(!registry.wants("ai", PanelId::AiUsage).shown);

        shown.shown = false;
        registry.panels.insert(a, shown);
        assert_eq!(wants(&registry), Wanted::default(), "its bar is hidden");
    }

    #[test]
    fn display_awake_reaches_visible_bars_even_without_device_widgets() {
        let (a, mut shown) = panel("a", true, 32);
        shown.display.widgets = ["clock", "battery", "volume"]
            .map(|id| settings::WidgetSetting {
                id: id.into(),
                enabled: false,
                zone: None,
            })
            .to_vec();
        let (b, other) = panel("b", true, 32);
        let mut hidden = shown.clone();
        hidden.shown = false;
        let registry = Registry {
            panels: BTreeMap::from([
                (a.clone(), shown.clone()),
                (b.clone(), other),
                ("hidden".into(), hidden.clone()),
            ]),
            ..Registry::default()
        };
        assert_eq!(
            registry.device_reading_targets(&device::Changes::display_awake()),
            vec![a, b]
        );

        let mut catch_ups = 0;
        shown.catch_up_device(Some(&hidden), false, || catch_ups += 1);
        shown.catch_up_device(None, true, || catch_ups += 1);
        shown.catch_up_device(None, false, || panic!("new bars read on mount"));
        assert_eq!(catch_ups, 2);
    }

    #[test]
    fn memory_only_updates_go_to_bars_that_show_memory() {
        let (wide, wide_bar) = panel("wide", true, 32);
        let (narrow, mut narrow_bar) = panel("narrow", true, 32);
        narrow_bar.display.narrow = true;
        let (disabled, mut disabled_bar) = panel("disabled", true, 32);
        disabled_bar.display.widgets.push(settings::WidgetSetting {
            id: "memory".into(),
            enabled: false,
            zone: None,
        });
        let registry = Registry {
            panels: BTreeMap::from([
                (wide.clone(), wide_bar),
                (narrow, narrow_bar),
                (disabled, disabled_bar),
            ]),
            ..Registry::default()
        };

        let targets = registry.system_reading_targets(system::Changes {
            cpu: false,
            memory: true,
            detail: false,
        });
        assert_eq!(targets, [(wide, false)]);
    }

    #[test]
    fn a_visible_bar_catches_up_when_it_widens_to_show_memory() {
        let (target, wide) = panel("a", true, 32);
        let mut narrow = wide.clone();
        narrow.display.narrow = true;
        let mut registry = Registry {
            panels: BTreeMap::from([(target.clone(), narrow)]),
            ..Registry::default()
        };
        let mut received_memory = 20;
        let current_memory = 35;
        let changes = system::Changes {
            memory: true,
            ..system::Changes::default()
        };
        assert!(registry.system_reading_targets(changes).is_empty());
        assert_eq!(received_memory, 20);

        let previous = registry.panels.insert(target, wide.clone());
        wide.notify_after_reconcile(
            previous.as_ref(),
            false,
            false,
            false,
            || {},
            || received_memory = current_memory,
        );
        assert_eq!(received_memory, current_memory);
    }

    #[test]
    fn a_bar_that_already_shows_its_readings_gets_no_catch_up() {
        let (_, shown) = panel("a", true, 32);
        let mut moved = shown.clone();
        moved.display.layout = "rail-right";
        moved.reservation = top(40);
        let mut narrowed = shown.clone();
        narrowed.display.narrow = true;

        let cases = [
            (Some(&shown), &shown, false, false),
            (Some(&shown), &shown, false, true),
            (Some(&shown), &moved, false, false),
            (Some(&shown), &narrowed, false, false),
            (None, &shown, false, false),
        ];
        for (previous, next, reused, geometry_changed) in cases {
            let mut sent = false;
            next.notify_after_reconcile(
                previous,
                reused,
                geometry_changed,
                false,
                || {},
                || sent = true,
            );
            assert!(!sent);
        }
    }

    #[test]
    fn a_rail_and_its_notch_tab_step_under_the_menu_bar_together() {
        let rail = label("a");
        let tab = tab_label("a");
        assert!(display_label_is_bar(&rail));
        assert!(!display_label_is_bar(&tab));
        let frame = Frame {
            x: 0.0,
            y: 0.0,
            width: 1512.0,
            height: 982.0,
        };
        let aside = edge::aside(None, (700.0, 981.0), [(rail.as_str(), frame)]);
        assert_eq!(aside, Some(rail.as_str()));
        assert!(steps_aside(&rail, aside));
        assert!(steps_aside(&tab, aside));
        assert!(!steps_aside(&tab_label("b"), aside));
        assert!(!steps_aside(&tab, None));
    }

    #[test]
    fn every_bar_of_a_theme_file_steps_under_the_menu_bar_on_its_display() {
        let first = label("a");
        let aside = Some(first.as_str());
        assert!(steps_aside(&extra_label("a", 1), aside));
        assert!(steps_aside(&extra_label("a", 12), aside));
        assert!(!steps_aside(&extra_label("b", 1), aside));
        assert!(!steps_aside(&extra_label("a", 1), None));
    }

    fn with_a_tab(registry: &mut Registry) {
        let mut tab = registry.panels["bar-a"].clone();
        tab.display.layout = Layout::NotchTab.name();
        tab.display.shape = None;
        registry.panels.insert(tab_label("a"), tab);
    }

    fn with_a_second_bar(registry: &mut Registry) {
        let mut second = registry.panels["bar-a"].clone();
        second.display.bar = 1;
        registry.panels.insert(extra_label("a", 1), second);
    }

    #[test]
    fn the_keyboard_passes_between_a_bar_and_its_notch_tab() {
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32), panel("b", true, 32)]),
            ..Registry::default()
        };
        assert_eq!(registry.keyboard_sibling("bar-a", true), None);
        assert_eq!(registry.keyboard_sibling("main", true), None);
        with_a_tab(&mut registry);
        for forward in [true, false] {
            let next = |label| registry.keyboard_sibling(label, forward);
            assert_eq!(next("bar-a-tab").as_deref(), Some("bar-a"));
            assert_eq!(next("bar-a").as_deref(), Some("bar-a-tab"));
        }
        registry.panels.get_mut("bar-a-tab").unwrap().shown = false;
        assert_eq!(registry.keyboard_sibling("bar-a", true), None);
        assert_eq!(pass_start(true), "first");
        assert_eq!(pass_start(false), "last");
    }

    #[test]
    fn the_keyboard_passes_through_every_bar_of_a_display() {
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32), panel("b", true, 32)]),
            ..Registry::default()
        };
        with_a_tab(&mut registry);
        with_a_second_bar(&mut registry);
        let order = ["bar-a-tab", "bar-a", "bar-a:bar1", "bar-a-tab"];
        for step in order.windows(2) {
            assert_eq!(
                registry.keyboard_sibling(step[0], true).as_deref(),
                Some(step[1])
            );
            assert_eq!(
                registry.keyboard_sibling(step[1], false).as_deref(),
                Some(step[0])
            );
        }
    }

    #[test]
    fn the_keyboard_goes_to_the_bar_of_the_display_that_shows_the_workspaces() {
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32)]),
            workspaces: Workspaces {
                managing: true,
                rows: vec![super::super::Workspace {
                    name: "1".into(),
                    label: "1".into(),
                    display_id: Some("a".into()),
                    focused: true,
                    showing: true,
                    windows: 1,
                }],
                ..Workspaces::default()
            },
            ..Registry::default()
        };
        with_a_second_bar(&mut registry);
        let workspaces = |enabled| crate::bar::settings::WidgetSetting {
            id: "workspaces".into(),
            enabled,
            zone: None,
        };
        let mut show = |label: &str, enabled| {
            registry.panels.get_mut(label).unwrap().display.widgets = vec![workspaces(enabled)];
        };
        show("bar-a", false);
        show("bar-a:bar1", true);
        for wanted in [Some("a"), None] {
            for start in [None, Some("layout"), Some("overview")] {
                assert_eq!(
                    registry.keyboard_target(wanted, start).as_deref(),
                    Some("bar-a:bar1")
                );
            }
        }
        let mut show = |label: &str, enabled| {
            registry.panels.get_mut(label).unwrap().display.widgets = vec![workspaces(enabled)];
        };
        show("bar-a:bar1", false);
        assert_eq!(
            registry.keyboard_target(Some("a"), None).as_deref(),
            Some("bar-a")
        );
    }

    #[test]
    fn a_rail_and_its_notch_tab_combine_their_edges() {
        let rail = Reservation {
            top: Some(38),
            left: Some(48),
            ..Reservation::default()
        };
        let tab = Reservation {
            top: Some(44),
            ..Reservation::default()
        };
        assert_eq!(
            combine(rail, tab),
            Reservation {
                top: Some(44),
                left: Some(48),
                right: None,
                bottom: None,
            }
        );
        assert_eq!(combine(Reservation::default(), rail), rail);
    }

    #[test]
    fn notch_tab_receives_no_system_device_or_ai_reading_targets() {
        use crate::bar::preset::Preset;
        use crate::bar::settings::WidgetSetting;

        let mut registry = Registry::default();
        let rail = Display {
            id: "d1".into(),
            primary: true,
            notch_width: 160.0,
            notch_height: 32.0,
            notch_offset: 0.0,
            layout: Layout::RailLeft.name(),
            narrow: false,
            widgets: vec![
                WidgetSetting {
                    id: "cpu".into(),
                    enabled: true,
                    zone: None,
                },
                WidgetSetting {
                    id: "memory".into(),
                    enabled: true,
                    zone: None,
                },
                WidgetSetting {
                    id: "ai".into(),
                    enabled: true,
                    zone: None,
                },
                WidgetSetting {
                    id: "clock".into(),
                    enabled: true,
                    zone: None,
                },
                WidgetSetting {
                    id: "battery".into(),
                    enabled: true,
                    zone: None,
                },
                WidgetSetting {
                    id: "volume".into(),
                    enabled: true,
                    zone: None,
                },
            ],
            preset: Preset::default(),
            bar_preset: String::new(),
            fallback: None,
            window_sides: None,
            bar: 0,
            area: [0.0; 4],
            frame: [0.0; 4],
            shape: test_shape(Layout::RailLeft),
            kind: "external",
            drawn_notch: false,
            more_bars: false,
            hidden_percentages: Vec::new(),
        };
        let mut tab = rail.clone();
        tab.layout = Layout::NotchTab.name();
        tab.shape = None;
        registry.panels.insert(
            "bar-d1".into(),
            PanelState {
                display: rail.clone(),
                reservation: Reservation::default(),
                shown: true,
            },
        );
        registry.panels.insert(
            "bar-d1-tab".into(),
            PanelState {
                display: tab.clone(),
                reservation: Reservation::default(),
                shown: true,
            },
        );

        let sys_targets = registry.system_reading_targets(system::Changes {
            cpu: true,
            memory: true,
            detail: false,
        });
        assert_eq!(sys_targets, vec![("bar-d1".into(), false)]);

        let ai_targets = registry.ai_usage_targets(ai_usage::Changes {
            summary: true,
            detail: false,
        });
        assert_eq!(ai_targets, vec![("bar-d1".into(), false)]);
        assert_eq!(
            registry.device_reading_targets(&device::Changes::battery_only()),
            vec!["bar-d1".to_owned()]
        );
        assert_eq!(
            registry.device_reading_targets(&device::Changes::display_awake()),
            vec!["bar-d1".to_owned()]
        );

        let tab_only = Registry {
            panels: BTreeMap::from([(
                "bar-d1-tab".into(),
                PanelState {
                    display: tab.clone(),
                    reservation: Reservation::default(),
                    shown: true,
                },
            )]),
            ..Registry::default()
        };
        assert!(!tab_only.has_visible_ai_widget());
        let mut caught_up = false;
        tab_only.panels["bar-d1-tab"].catch_up_device(None, true, || caught_up = true);
        assert!(!caught_up);
    }

    #[test]
    fn workspace_and_front_app_updates_skip_unchanged_displays_rails_and_tabs_while_preserving_revisions()
     {
        use crate::bar::Workspace;
        use crate::bar::preset::Preset;
        use crate::bar::settings::WidgetSetting;

        let make_display =
            |id: &str, primary: bool, layout: Layout, widgets: Vec<WidgetSetting>| Display {
                id: id.into(),
                primary,
                notch_width: 0.0,
                notch_height: 0.0,
                notch_offset: 0.0,
                layout: layout.name(),
                narrow: false,
                widgets,
                preset: Preset::default(),
                bar_preset: String::new(),
                fallback: None,
                window_sides: None,
                bar: 0,
                area: [0.0; 4],
                frame: [0.0; 4],
                shape: test_shape(layout),
                kind: "external",
                drawn_notch: false,
                more_bars: false,
                hidden_percentages: Vec::new(),
            };
        let mut registry = Registry::default();
        registry.panels.insert(
            "bar-a".into(),
            PanelState {
                display: make_display(
                    "a",
                    true,
                    Layout::RailLeft,
                    vec![WidgetSetting {
                        id: "workspaces".into(),
                        enabled: false,
                        zone: None,
                    }],
                ),
                reservation: Reservation::default(),
                shown: true,
            },
        );
        registry.panels.insert(
            "bar-a-tab".into(),
            PanelState {
                display: make_display("a", true, Layout::NotchTab, Vec::new()),
                reservation: Reservation::default(),
                shown: true,
            },
        );
        registry.panels.insert(
            "bar-b".into(),
            PanelState {
                display: make_display(
                    "b",
                    false,
                    Layout::Full,
                    vec![WidgetSetting {
                        id: "frontApp".into(),
                        enabled: false,
                        zone: None,
                    }],
                ),
                reservation: Reservation::default(),
                shown: true,
            },
        );
        registry.panels.insert(
            "bar-hidden".into(),
            PanelState {
                display: make_display("c", false, Layout::Full, Vec::new()),
                reservation: Reservation::default(),
                shown: false,
            },
        );

        let app = front_app::FrontApp {
            pid: 42,
            name: "Zed".into(),
            bundle_id: Some("dev.zed.Zed".into()),
            icon: Some("data:image/png;base64,AAA".into()),
        };
        let app_events = registry.set_front_app(Some(app.clone()));
        assert_eq!(app_events.len(), 1);
        assert_eq!(app_events[0].0, "bar-a");
        assert_eq!(app_events[0].1.revision, 1);
        assert_eq!(app_events[0].1.front_app, Some(app.shown(true)));
        assert_eq!(
            registry
                .snapshot("bar-a-tab", &registry.panels["bar-a-tab"].display)
                .front_app,
            None
        );
        assert_eq!(
            registry
                .snapshot("bar-b", &registry.panels["bar-b"].display)
                .front_app,
            None
        );
        assert!(registry.set_front_app(Some(app)).is_empty());

        let initial_ws = Workspaces {
            managing: true,
            rows: vec![
                Workspace {
                    name: "1".into(),
                    label: "1".into(),
                    display_id: Some("a".into()),
                    focused: true,
                    showing: true,
                    windows: 1,
                },
                Workspace {
                    name: "2".into(),
                    label: "2".into(),
                    display_id: Some("b".into()),
                    focused: false,
                    showing: true,
                    windows: 1,
                },
            ],
        };
        let (_, first_events) = registry.set_workspaces(initial_ws.clone()).unwrap();
        let labels: Vec<&str> = first_events.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, vec!["bar-a-tab", "bar-b"]);
        assert_eq!(first_events[0].1.revision, 2);
        assert!(
            registry
                .snapshot("bar-a", &registry.panels["bar-a"].display)
                .workspaces
                .rows
                .is_empty()
        );

        let mut switched_a = initial_ws;
        switched_a.rows[0].windows = 2;
        let (_, second_events) = registry.set_workspaces(switched_a).unwrap();
        let labels: Vec<&str> = second_events.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, vec!["bar-a-tab"]);
        assert_eq!(second_events[0].1.revision, 3);
    }

    fn two_displays_with_a_workspace_each() -> (Registry, Workspaces) {
        let workspaces = Workspaces {
            managing: true,
            rows: ["a", "b"]
                .into_iter()
                .map(|display| crate::bar::Workspace {
                    name: display.to_uppercase(),
                    label: display.to_uppercase(),
                    display_id: Some(display.into()),
                    focused: display == "a",
                    showing: true,
                    windows: 1,
                })
                .collect(),
        };
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32), panel("b", true, 32)]),
            ..Registry::default()
        };
        registry.set_workspaces(workspaces.clone());
        (registry, workspaces)
    }

    #[test]
    fn focus_moving_to_another_display_redraws_no_bar_and_still_names_the_display_in_use() {
        let (mut registry, mut workspaces) = two_displays_with_a_workspace_each();
        let in_use = |registry: &Registry| {
            registry
                .bar_presets()
                .into_iter()
                .map(|bar| bar.in_use)
                .collect::<Vec<_>>()
        };
        assert_eq!(in_use(&registry), [true, false]);

        workspaces.rows[0].focused = false;
        workspaces.rows[1].focused = true;
        let (_, redrawn) = registry.set_workspaces(workspaces.clone()).unwrap();
        assert!(redrawn.is_empty());
        assert_eq!(in_use(&registry), [false, true]);
        assert!(registry.set_workspaces(workspaces.clone()).is_none());

        workspaces.rows[1].windows = 2;
        let (_, redrawn) = registry.set_workspaces(workspaces.clone()).unwrap();
        let labels: Vec<&str> = redrawn.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["bar-b"]);
        assert_eq!(redrawn[0].1.workspaces.rows[0].workspace.windows, 2);

        workspaces.rows[0].focused = true;
        workspaces.rows[1].focused = false;
        workspaces.rows[0].showing = false;
        let (_, redrawn) = registry.set_workspaces(workspaces).unwrap();
        let labels: Vec<&str> = redrawn.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["bar-a"]);
        assert_eq!(in_use(&registry), [true, false]);
    }

    #[test]
    fn the_front_app_s_icon_goes_out_once_per_bar_and_not_with_each_later_update() {
        const ICON: &str = "data:image/png;base64,AAA";
        let (mut registry, mut workspaces) = two_displays_with_a_workspace_each();
        registry.panels.extend([panel("hidden", false, 32)]);
        let sent = |updates: &[(String, Snapshot)]| {
            updates
                .iter()
                .map(|(label, snapshot)| {
                    let json = serde_json::to_value(snapshot).unwrap();
                    (label.clone(), json["frontApp"].clone())
                })
                .collect::<Vec<_>>()
        };
        let zed = |icon: Option<&str>| front_app::FrontApp {
            pid: 42,
            name: "Zed".into(),
            bundle_id: Some("dev.zed.Zed".into()),
            icon: icon.map(Into::into),
        };
        let with_icon = serde_json::json!({
            "pid": 42, "name": "Zed", "bundleId": "dev.zed.Zed", "icon": ICON,
        });
        let without_icon =
            serde_json::json!({ "pid": 42, "name": "Zed", "bundleId": "dev.zed.Zed" });

        let changed = registry.set_front_app(Some(zed(Some(ICON))));
        assert_eq!(
            sent(&changed),
            [
                ("bar-a".to_owned(), with_icon.clone()),
                ("bar-b".to_owned(), with_icon.clone())
            ]
        );

        workspaces.rows[0].windows = 2;
        workspaces.rows[1].windows = 3;
        let (_, switched) = registry.set_workspaces(workspaces).unwrap();
        assert_eq!(
            sent(&switched),
            [
                ("bar-a".to_owned(), without_icon.clone()),
                ("bar-b".to_owned(), without_icon.clone())
            ]
        );
        let later = registry.update_for("bar-a").unwrap();
        assert_eq!(sent(&[("bar-a".to_owned(), later)])[0].1, without_icon);

        let asked = registry.snapshot("bar-a", &registry.panels["bar-a"].display);
        assert_eq!(sent(&[("bar-a".to_owned(), asked)])[0].1, with_icon);

        registry.panels.get_mut("bar-hidden").unwrap().shown = true;
        let returned = registry.update_for("bar-hidden").unwrap();
        assert_eq!(sent(&[("bar-hidden".to_owned(), returned)])[0].1, with_icon);
        let again = registry.update_for("bar-hidden").unwrap();
        assert_eq!(sent(&[("bar-hidden".to_owned(), again)])[0].1, without_icon);

        assert!(registry.forget_panel("bar-b"));
        registry.panels.extend([panel("b", true, 32)]);
        let recreated = registry.update_for("bar-b").unwrap();
        assert_eq!(sent(&[("bar-b".to_owned(), recreated)])[0].1, with_icon);

        let redrawn = registry.set_front_app(Some(zed(Some("data:image/png;base64,BBB"))));
        assert_eq!(redrawn.len(), 3);
        for (_, app) in sent(&redrawn) {
            assert_eq!(app["pid"], 42);
            assert_eq!(app["icon"], "data:image/png;base64,BBB");
        }
        assert!(
            registry
                .set_front_app(Some(zed(Some("data:image/png;base64,BBB"))))
                .is_empty()
        );

        let plain = registry.set_front_app(Some(zed(None)));
        assert_eq!(plain.len(), 3);
        for (_, app) in sent(&plain) {
            assert_eq!(app["icon"], serde_json::Value::Null);
            assert!(app.as_object().unwrap().contains_key("icon"));
        }
        let later = registry.update_for("bar-a").unwrap();
        assert_eq!(sent(&[("bar-a".to_owned(), later)])[0].1, without_icon);

        assert_eq!(
            sent(&registry.set_front_app(None))[0].1,
            serde_json::Value::Null
        );
        assert!(registry.update_for("bar-missing").is_none());
    }

    #[test]
    fn the_keyboard_goes_to_the_wanted_display_or_else_any_bar_that_takes_input() {
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32), panel("b", false, 32)]),
            ..Registry::default()
        };
        assert_eq!(
            registry.keyboard_target(Some("a"), None).as_deref(),
            Some("bar-a")
        );
        assert_eq!(
            registry.keyboard_target(Some("b"), None).as_deref(),
            Some("bar-a")
        );
        assert_eq!(
            registry.keyboard_target(None, None).as_deref(),
            Some("bar-a")
        );
        let clock = |enabled| crate::bar::settings::WidgetSetting {
            id: "clock".into(),
            enabled,
            zone: None,
        };
        registry.panels.get_mut("bar-a").unwrap().display.widgets = vec![clock(true)];
        let (tab, mut rail_tab) = panel("a", true, 32);
        rail_tab.display.layout = Layout::NotchTab.name();
        rail_tab.display.shape = None;
        registry.panels.insert(format!("{tab}-tab"), rail_tab);
        assert_eq!(
            registry.keyboard_target(Some("a"), None).as_deref(),
            Some("bar-a-tab")
        );
        assert_eq!(
            registry
                .keyboard_target(Some("a"), Some("clock"))
                .as_deref(),
            Some("bar-a")
        );
        registry.panels.get_mut("bar-a").unwrap().shown = false;
        registry.panels.get_mut("bar-a-tab").unwrap().shown = false;
        assert_eq!(registry.keyboard_target(Some("a"), None), None);
    }

    #[test]
    fn a_panel_opens_on_a_bar_that_shows_its_widget() {
        let network = |enabled| crate::bar::settings::WidgetSetting {
            id: "network".into(),
            enabled,
            zone: None,
        };
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32), panel("b", true, 32)]),
            ..Registry::default()
        };
        let widgets = |registry: &mut Registry, label: &str, enabled| {
            registry.panels.get_mut(label).unwrap().display.widgets = vec![network(enabled)];
        };
        let target = |registry: &Registry| registry.keyboard_target(Some("a"), Some("network"));
        widgets(&mut registry, "bar-a", false);
        widgets(&mut registry, "bar-b", true);
        assert_eq!(target(&registry).as_deref(), Some("bar-b"));

        let (_, mut second) = panel("a", true, 32);
        second.display.widgets = vec![network(true)];
        registry.panels.insert("bar-a:bar2".into(), second);
        assert_eq!(target(&registry).as_deref(), Some("bar-a:bar2"));

        registry.panels.remove("bar-a:bar2");
        widgets(&mut registry, "bar-b", false);
        assert_eq!(target(&registry), None);
        assert_eq!(
            registry.no_keyboard_target(Some("network")),
            "Show the Network widget on the Widgets page first."
        );
        assert_eq!(
            Registry::default().no_keyboard_target(Some("network")),
            "No Workspace bar is showing."
        );
    }

    #[test]
    fn the_layouts_open_only_where_the_display_shows_a_workspace() {
        let (mut registry, mut workspaces) = two_displays_with_a_workspace_each();
        let layouts =
            |registry: &Registry, on: &str| registry.keyboard_target(Some(on), Some("layout"));
        assert_eq!(layouts(&registry, "b").as_deref(), Some("bar-b"));

        workspaces.rows.remove(1);
        registry.set_workspaces(workspaces);
        assert_eq!(layouts(&registry, "a").as_deref(), Some("bar-a"));
        assert_eq!(layouts(&registry, "b"), None);
        assert_eq!(
            registry.no_keyboard_target(Some("layout")),
            "This display has no Workspace."
        );
        assert_eq!(
            registry.keyboard_target(Some("b"), None).as_deref(),
            Some("bar-b")
        );

        for panel in registry.panels.values_mut() {
            panel.display.widgets = vec![crate::bar::settings::WidgetSetting {
                id: "workspaces".into(),
                enabled: false,
                zone: None,
            }];
        }
        assert_eq!(layouts(&registry, "a"), None);
        assert_eq!(
            registry.no_keyboard_target(Some("layout")),
            "Show the Workspaces widget on the Widgets page first."
        );
        assert_eq!(
            Registry::default().no_keyboard_target(Some("layout")),
            "No Workspace bar is showing."
        );
    }

    #[test]
    fn the_bar_page_is_told_its_platform() {
        let (label, bar) = panel("a", true, 32);
        let registry = Registry::default();
        let json = serde_json::to_value(registry.snapshot(&label, &bar.display)).unwrap();
        let expected = if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else {
            "linux"
        };
        assert_eq!(json["platform"], expected);
    }

    #[test]
    fn readings_start_when_a_bar_shows_and_stop_when_the_last_one_hides() {
        let visible = AtomicBool::new(false);
        let mut calls = Vec::new();
        let mut step = |shown: bool, ai: bool, sys: bool, dev: bool| {
            let seen = std::cell::RefCell::new(Vec::new());
            let changed = follow(
                &visible,
                shown,
                ai,
                sys,
                dev,
                |on| seen.borrow_mut().push(format!("ai {on}")),
                |on| seen.borrow_mut().push(format!("system {on}")),
                |on| seen.borrow_mut().push(format!("device {on}")),
            );
            calls.push((changed, seen.into_inner()));
        };
        step(false, false, false, false);
        step(true, false, true, true);
        step(true, true, false, false);
        step(false, false, false, false);
        assert_eq!(
            calls,
            [
                (
                    false,
                    vec![
                        "ai false".to_string(),
                        "system false".into(),
                        "device false".into()
                    ]
                ),
                (
                    true,
                    vec![
                        "ai false".into(),
                        "system true".into(),
                        "device true".into()
                    ]
                ),
                (
                    false,
                    vec![
                        "ai true".into(),
                        "system false".into(),
                        "device false".into()
                    ]
                ),
                (
                    true,
                    vec![
                        "ai false".into(),
                        "system false".into(),
                        "device false".into()
                    ]
                ),
            ]
        );
    }

    #[test]
    fn system_and_device_samplers_follow_widget_visibility_and_open_panels() {
        let (a, mut shown) = panel("a", true, 32);
        shown.display.widgets = ["cpu", "memory", "clock", "battery", "volume", "frontApp"]
            .map(|id| settings::WidgetSetting {
                id: id.into(),
                enabled: false,
                zone: None,
            })
            .to_vec();
        let mut registry = Registry {
            panels: BTreeMap::from([(a.clone(), shown.clone())]),
            ..Registry::default()
        };
        assert!(!registry.has_visible_system_widget());
        assert!(!registry.has_visible_device_widget());

        registry.details.open(
            &a,
            OpenPanel {
                id: PanelId::Cpu,
                session: 1,
                width: 340.0,
                height: 240.0,
                inset: 0.0,
                last_start: 0.0,
                overview: None,
            },
        );
        assert!(registry.has_visible_system_widget());
        assert!(!registry.has_visible_device_widget());

        registry.details.open(
            &a,
            OpenPanel {
                id: PanelId::Clock,
                session: 2,
                width: 340.0,
                height: 240.0,
                inset: 0.0,
                last_start: 0.0,
                overview: None,
            },
        );
        assert!(!registry.has_visible_system_widget());
        assert!(registry.has_visible_device_widget());
    }

    #[test]
    fn windows_display_ids_make_valid_window_labels() {
        let id = r"\\?\DISPLAY#GSM5B09#5&1a2b3c&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        let bar = super::label(id);
        assert!(bar.starts_with("bar-"));
        assert!(
            bar.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | ':' | '_'))
        );
        assert_eq!(
            super::label("37D8832A-2D66-02CA-B9F7-8F30A301B230"),
            "bar-37D8832A-2D66-02CA-B9F7-8F30A301B230"
        );
        assert_eq!(super::tab_label("a{b}"), "bar-a_b_-tab");
        assert_eq!(super::extra_label("a{b}", 1), "bar-a_b_:bar1");
        assert!(super::display_label_is_bar("bar-a"));
        assert!(super::display_label_is_bar("bar-a:bar"));
        assert!(!super::display_label_is_bar("bar-a-tab"));
        assert!(!super::display_label_is_bar("bar-a:bar1"));
    }

    #[test]
    fn a_bar_whose_display_goes_ends_its_open_panel() {
        let open = |id, session| OpenPanel {
            id,
            session,
            width: 380.0,
            height: 300.0,
            inset: 10.0,
            last_start: 100.0,
            overview: None,
        };
        let (a, b) = (label("a"), label("b"));
        let sampled = system::Changes {
            cpu: false,
            memory: false,
            detail: true,
        };
        let mut registry = Registry {
            panels: BTreeMap::from([panel("a", true, 32), panel("b", true, 32)]),
            ..Registry::default()
        };

        registry.details.open(&a, open(PanelId::Overview, 1));
        assert_eq!(
            registry.details.sessions(PanelId::Overview),
            [(a.clone(), 1)]
        );
        assert!(registry.remove_bar(&a));
        assert!(registry.details.sessions(PanelId::Overview).is_empty());
        assert!(!registry.details.update(&a, 1, &Default::default()));
        assert!(!registry.panels.contains_key(&a));

        registry.details.open(&b, open(PanelId::Cpu, 2));
        assert!(registry.details.any_system());
        assert_eq!(
            registry.system_reading_targets(sampled),
            [(b.clone(), true)]
        );
        registry.details.open(&b, open(PanelId::Battery, 3));
        assert!(!registry.details.any_system(), "switching away");
        assert!(registry.system_reading_targets(sampled).is_empty());
        registry.details.open(&b, open(PanelId::Memory, 4));
        assert!(registry.details.any_system());
        assert!(registry.remove_bar(&b));
        assert!(!registry.details.any_system(), "unplugging the display");
        assert!(!registry.remove_bar(&b));
    }

    #[test]
    fn primary_label_prefers_shown_primary_bar_and_falls_back_to_any_shown() {
        let mut registry = Registry::default();
        assert_eq!(registry.primary_label(), None);

        let (label_a, mut bar_a) = panel("a", true, 32);
        let (label_b, mut bar_b) = panel("b", true, 32);
        bar_b.display.primary = true;
        registry.panels.insert(label_a.clone(), bar_a.clone());
        registry.panels.insert(label_b.clone(), bar_b.clone());
        assert_eq!(registry.primary_label().as_deref(), Some(label_b.as_str()));

        registry.panels.get_mut(&label_b).unwrap().shown = false;
        assert_eq!(registry.primary_label().as_deref(), Some(label_a.as_str()));

        bar_a.shown = false;
        registry.panels.insert(label_a, bar_a);
        assert_eq!(registry.primary_label(), None);
    }

    #[test]
    fn workspace_rows_counts_distinct_display_assignments() {
        let mut registry = Registry::default();
        assert_eq!(registry.workspace_rows(), 0);
        let row = |name: &str, display_id: Option<&str>| super::super::Workspace {
            name: name.into(),
            label: name.into(),
            display_id: display_id.map(Into::into),
            focused: false,
            showing: false,
            windows: 0,
        };
        registry.workspaces.rows = vec![
            row("1", Some("a")),
            row("2", Some("a")),
            row("3", None),
            row("4", Some("b")),
        ];
        assert_eq!(registry.workspace_rows(), 3);
    }

    #[test]
    fn a_bar_returning_from_fullscreen_restores_visibility_and_catches_up() {
        let (label_a, shown) = panel("a", true, 32);
        let mut hidden = shown.clone();
        hidden.shown = false;

        let mut registry = Registry {
            panels: BTreeMap::from([(label_a.clone(), shown.clone())]),
            ..Registry::default()
        };
        let mut reserved = BTreeMap::new();
        let (next, visible) = reservations(&registry.panels);
        assert!(apply_reservations(&mut reserved, next));
        assert!(visible);
        assert_eq!(reserved.get("a"), Some(&top(32)));

        registry.panels.insert(label_a.clone(), hidden.clone());
        let (next, visible) = reservations(&registry.panels);
        assert!(!apply_reservations(&mut reserved, next));
        assert!(!visible);
        assert_eq!(reserved.get("a"), Some(&top(32)));
        assert_eq!(registry.primary_label(), None);

        registry.panels.insert(label_a.clone(), shown.clone());
        let (next, visible) = reservations(&registry.panels);
        assert!(!apply_reservations(&mut reserved, next));
        assert!(visible);
        assert_eq!(registry.primary_label().as_deref(), Some(label_a.as_str()));

        let mut sent_snapshot = false;
        let mut sent_reading = false;
        shown.notify_after_reconcile(
            Some(&hidden),
            false,
            false,
            false,
            || sent_snapshot = true,
            || sent_reading = true,
        );
        assert!(sent_snapshot);
        assert!(sent_reading);
    }

    #[test]
    fn unplugging_a_display_clears_its_reservation_and_panel_state() {
        let (label_a, bar_a) = panel("a", true, 32);
        let (label_b, bar_b) = panel("b", true, 40);
        let mut registry = Registry {
            panels: BTreeMap::from([(label_a.clone(), bar_a), (label_b.clone(), bar_b)]),
            ..Registry::default()
        };
        let mut reserved = BTreeMap::new();
        let (next, visible) = reservations(&registry.panels);
        assert!(apply_reservations(&mut reserved, next));
        assert!(visible);

        registry.remove_bar(&label_b);
        let (next, visible) = reservations(&registry.panels);
        assert!(apply_reservations(&mut reserved, next));
        assert!(visible);
        assert_eq!(reserved, BTreeMap::from([("a".into(), top(32))]));
        assert_eq!(registry.primary_label().as_deref(), Some(label_a.as_str()));

        registry.remove_bar(&label_a);
        let (next, visible) = reservations(&registry.panels);
        assert!(apply_reservations(&mut reserved, next));
        assert!(!visible);
        assert!(reserved.is_empty());
        assert_eq!(registry.primary_label(), None);
    }
}
