use std::collections::{BTreeMap, BTreeSet};

use crate::tiling::{
    DeskView, Membership, Move, Observed, Rect, Screen, WindowId, display_of, screen_for,
};
use serde_json::{Value, json};

pub(super) use super::desk_config::{Config, Named};
use super::preferred::{PreferredDisplays, main_screen};

impl Config {
    fn index(&self, name: &str) -> Option<usize> {
        self.named.iter().position(|desk| desk.name == name)
    }

    pub fn overlay(&self, window: &Observed) -> bool {
        crate::tiling::rules::names_overlay(&self.overlay, window.app())
    }
}

impl Named {
    fn screen<'a>(&self, screens: &'a [Screen]) -> Option<&'a Screen> {
        self.displays
            .screen(screens)
            .or_else(|| main_screen(screens))
    }

    fn waits(&self, screens: &[Screen]) -> bool {
        self.only_when_connected && self.displays.waiting(screens)
    }
}

pub(super) struct Switch {
    pub moves: Vec<Move>,
    pub display: String,
    pub raise: Vec<WindowId>,
    pub focus: Option<WindowId>,
}

enum SwitchFocus {
    Current(Option<WindowId>),
    Prefer(WindowId),
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ParkedSend {
    Already,
    SameDisplay,
    Elsewhere(String),
}

#[derive(Default, Clone)]
pub(super) struct Desks {
    pub config: Config,
    members: Membership,
    active: BTreeMap<String, Vec<String>>,
    previous_screens: Vec<Screen>,
    waited: BTreeSet<String>,
    current: String,
    previous: String,
    last: BTreeMap<String, Vec<WindowId>>,
    observed_focus: Option<WindowId>,
    excluded: BTreeSet<WindowId>,
    laid_out: BTreeSet<WindowId>,
    excluded_frames: BTreeMap<WindowId, Rect>,
    pending: BTreeMap<WindowId, u8>,
    overlay_tries: BTreeMap<WindowId, (String, u8)>,
    sent: BTreeMap<WindowId, (String, crate::tiling::NewWindows)>,
    recalled: BTreeSet<WindowId>,
    places: bool,
    fresh: BTreeMap<WindowId, Fresh>,
    /// The app of each known window, minimised ones included.
    apps: std::sync::Arc<BTreeMap<WindowId, String>>,
    away: Vec<(WindowId, String)>,
    to_hide: BTreeSet<WindowId>,
    reopen: Reopen,
}

/// Reopen memory and what it needs between ticks: whether it is on, whether the
/// windows open when Nimble started have been seen, so only later windows are
/// sent, each window's app and title hash, and the Workspace IDs it last
/// checked for deleted ones.
#[derive(Default, Clone)]
struct Reopen {
    launches: Vec<Launch>,
    opened: BTreeSet<WindowId>,
    memory: std::sync::Arc<super::reopen::Memory>,
    on: bool,
    ready: bool,
    seen: BTreeMap<WindowId, (String, u64)>,
    ids: Vec<String>,
    shapes: BTreeMap<WindowId, crate::tiling::Shape>,
    /// What the engine looks new windows up in, made again when the memory
    /// or the Workspaces change.
    recall: Option<std::sync::Arc<dyn crate::tiling::Recall>>,
}

/// A window that joined a Workspace in the last
/// [`SETTLE`](crate::tiling::title_latch::SETTLE): its title then,
/// whether a rule sent it there, and the Workspace it joined. A title change
/// re-runs the rules only while the window is still on that Workspace, so a
/// Bench, Opens on or the user moving it afterwards wins.
#[derive(Clone)]
struct Fresh {
    at: std::time::Instant,
    title: String,
    sent: bool,
    desk: Option<String>,
}

#[derive(Clone)]
struct Launch {
    app: crate::runtime::action::AppId,
    at: std::time::Instant,
}

impl Launch {
    fn matches(&self, window: &Observed) -> bool {
        #[cfg(target_os = "macos")]
        {
            let crate::runtime::action::AppId::BundleId { id } = &self.app else {
                return false;
            };
            super::LeaderApp::Bundle(id).owns(window)
        }
        #[cfg(not(target_os = "macos"))]
        super::LeaderApp::Local {
            app: &self.app,
            windows: &[],
        }
        .owns(window)
    }
}

const REHOME_ATTEMPTS: u8 = 3;

const HISTORY: usize = 16;

pub(super) type Summary = Vec<(
    String,
    Option<String>,
    Option<usize>,
    bool,
    bool,
    bool,
    Option<WindowId>,
)>;

impl Desks {
    pub fn color_of(&self, id: WindowId) -> Option<String> {
        let desk = self.members.get(&id)?;
        let position = self.config.index(desk)?;
        super::desk_config::desk_color(&self.config.named, position)
    }

    pub fn focus(&self) -> (&str, Option<WindowId>) {
        (self.current(), self.observed_focus)
    }

    /// The display a Workspace shows on now.
    pub fn display_of<'a>(&self, desk: &str, screens: &'a [Screen]) -> Option<&'a Screen> {
        let index = self.config.index(desk)?;
        self.config.named[index].screen(screens)
    }

    pub fn member(&self, id: WindowId) -> Option<&str> {
        self.members.get(&id).map(String::as_str)
    }

    pub fn belongs_to_other_desk(&self, id: WindowId) -> bool {
        self.members
            .get(&id)
            .is_some_and(|desk| desk != self.current() && self.config.index(desk).is_some())
    }

    #[cfg(any(target_os = "macos", test))]
    pub(super) fn is_on_unselected_desk(&self, id: WindowId, screens: &[Screen]) -> bool {
        !self.is_excluded(id)
            && self.members.get(&id).is_some_and(|desk| {
                self.config.index(desk).is_some() && !self.is_selected(desk, screens)
            })
    }

    #[cfg(any(not(target_os = "macos"), test))]
    pub(super) fn windows_elsewhere(&self, screens: &[Screen]) -> Vec<WindowId> {
        let showing: BTreeSet<_> = screens
            .iter()
            .filter_map(|screen| self.active_on(&screen.id, screens))
            .collect();
        self.members
            .iter()
            .filter(|(_, desk)| !showing.contains(desk.as_str()))
            .map(|(id, _)| *id)
            .collect()
    }

    fn current(&self) -> &str {
        if self.config.index(&self.current).is_some() {
            &self.current
        } else {
            self.config
                .named
                .first()
                .map_or("", |desk| desk.name.as_str())
        }
    }

    pub(super) fn preferred_displays(&self, name: &str) -> PreferredDisplays {
        self.config
            .index(name)
            .map(|index| self.config.named[index].displays.clone())
            .unwrap_or_default()
    }

    fn hidden(&self, screens: &[Screen]) -> Vec<usize> {
        let named = &self.config.named;
        if !named.iter().any(|desk| desk.only_when_connected) {
            return Vec::new();
        }
        let mut hidden: Vec<usize> = (0..named.len())
            .filter(|index| named[*index].waits(screens))
            .collect();
        let Some(main) = main_screen(screens).filter(|_| !hidden.is_empty()) else {
            return Vec::new();
        };
        let chosen = self.active.get(&main.id).and_then(|history| {
            history.iter().rev().find_map(|name| {
                self.config.index(name).filter(|index| {
                    named[*index]
                        .screen(screens)
                        .is_some_and(|screen| screen.id == main.id)
                })
            })
        });
        hidden.retain(|index| {
            Some(*index) != chosen
                && !self
                    .members
                    .values()
                    .any(|member| *member == named[*index].name)
        });
        if hidden.len() == named.len() {
            hidden.remove(0);
        }
        hidden
    }

    pub(super) fn is_hidden(&self, desk: &str, screens: &[Screen]) -> bool {
        self.config
            .index(desk)
            .is_some_and(|index| self.hidden(screens).contains(&index))
    }

    pub(super) fn hidden_target(
        &self,
        command: &str,
        target: Option<&str>,
        screens: &[Screen],
    ) -> Option<(String, &str)> {
        let desk = match command {
            "desk-switch" | "desk-send" | "desk-send-and-follow" | "desk-move-all-then-switch" => {
                target?
            }
            "desk-back" => &self.previous,
            _ => return None,
        };
        let index = self.config.index(desk)?;
        if !self.hidden(screens).contains(&index) {
            return None;
        }
        let label = super::desk_config::labels(&self.config.named).swap_remove(index);
        let display = self.config.named[index].displays.as_slice().first()?;
        Some((label, display))
    }

    fn forget_visits(&mut self, screens: &[Screen]) {
        if screens.is_empty() {
            return;
        }
        for desk in self.config.named.iter().filter(|d| d.only_when_connected) {
            if desk.waits(screens) {
                if !self.waited.contains(&desk.name) {
                    self.waited.insert(desk.name.clone());
                }
            } else if self.waited.remove(&desk.name) {
                let shown_on = desk.screen(screens).map(|screen| screen.id.as_str());
                for (screen, history) in &mut self.active {
                    if Some(screen.as_str()) != shown_on {
                        history.retain(|name| *name != desk.name);
                    }
                }
            }
        }
    }

    fn stay_on_current(&mut self, screens: &[Screen]) -> bool {
        let stays = self
            .config
            .find(&self.current)
            .is_some_and(|desk| desk.waits(screens) && !self.waited.contains(&desk.name));
        let Some(main) = main_screen(screens).filter(|_| stays) else {
            return false;
        };
        let current = self.current.clone();
        self.select_on(&main.id, &current);
        true
    }

    fn leave_hidden(&mut self, screens: &[Screen]) {
        self.forget_visits(screens);
        let hidden = self.hidden(screens);
        let Some(main) = main_screen(screens).filter(|_| !hidden.is_empty()) else {
            return;
        };
        let named = &self.config.named;
        if let Some(history) = self.active.get_mut(&main.id) {
            history.retain(|name| !hidden.iter().any(|index| named[*index].name == *name));
        }
        if self
            .config
            .index(self.current())
            .is_some_and(|index| hidden.contains(&index))
        {
            let shown = self
                .active_on(&main.id, screens)
                .map(str::to_owned)
                .or_else(|| {
                    (0..named.len())
                        .find(|index| !hidden.contains(index))
                        .map(|index| named[index].name.clone())
                });
            self.leave_for(shown.unwrap_or_default());
        }
    }

    pub(super) fn active_on(&self, screen: &str, screens: &[Screen]) -> Option<&str> {
        let hidden = self.hidden(screens);
        let mut local = self
            .config
            .named
            .iter()
            .enumerate()
            .filter(|(index, d)| {
                !hidden.contains(index) && d.screen(screens).is_some_and(|s| s.id == screen)
            })
            .map(|(_, d)| d);
        self.active
            .get(screen)
            .and_then(|history| {
                history
                    .iter()
                    .rev()
                    .find_map(|name| local.clone().find(|d| &d.name == name))
            })
            .or_else(|| local.next())
            .map(|d| d.name.as_str())
    }

    /// The Workspace `workspace-back` goes to.
    pub(super) fn previous(&self) -> &str {
        &self.previous
    }

    /// Makes `desk` current because a display changed, so Back returns to the
    /// Workspace that was current.
    fn leave_for(&mut self, desk: String) {
        if self.config.index(&self.current).is_some() {
            self.previous = std::mem::take(&mut self.current);
        }
        self.current = desk;
    }

    pub(super) fn set_current(&mut self, current: String) {
        self.current = current;
    }

    pub(super) fn set_previous(&mut self, previous: String) {
        self.previous = previous;
    }

    fn select(&mut self, name: &str, screens: &[Screen]) {
        let Some(index) = self.config.index(name) else {
            return;
        };
        if self.current() != name {
            self.previous = self.current().into();
        }
        self.current = name.into();
        if let Some(screen) = self.config.named[index].screen(screens) {
            self.select_on(&screen.id, name);
        }
    }

    pub fn restore_selection(
        &mut self,
        screens: &[Screen],
        selected: &BTreeMap<String, String>,
        current: &str,
    ) {
        for (screen, desk) in selected {
            if self
                .config
                .index(desk)
                .and_then(|index| self.config.named[index].screen(screens))
                .is_some_and(|found| &found.id == screen)
            {
                self.select_on(screen, desk);
            }
        }
        let fresh = self.previous.is_empty();
        let left = |desk: &Named| {
            desk.waits(screens)
                && main_screen(screens)
                    .is_none_or(|main| selected.get(&main.id).is_none_or(|shown| shown != current))
        };
        if self.config.find(current).is_some_and(left) {
            self.leave_hidden(screens);
        } else {
            self.select(current, screens);
        }
        // A fresh start has no previous Workspace, not the first one it falls back to.
        if fresh {
            self.previous.clear();
        }
    }

    fn select_on(&mut self, screen: &str, name: &str) {
        let history = self.active.entry(screen.to_owned()).or_default();
        history.retain(|n| n != name && self.config.index(n).is_some());
        history.push(name.into());
    }

    /// Reads and saves reopen memory at `path`.
    pub fn open_reopen_memory(&mut self, path: std::path::PathBuf) {
        self.reopen.memory = std::sync::Arc::new(super::reopen::Memory::open(path));
        self.reopen.recall = None;
    }

    /// Reopen memory for the engine to look up each new window in before its
    /// first layout, while reopen memory may send windows.
    pub fn reopen_recall(&mut self) -> Option<std::sync::Arc<dyn crate::tiling::Recall>> {
        if !self.reopen.on || !self.reopen.ready {
            return None;
        }
        if self.reopen.recall.is_none() {
            self.reopen.recall = Some(std::sync::Arc::new(super::reopen::Recall {
                memory: self.reopen.memory.clone(),
                ids: self.config.named.iter().map(|d| d.id.clone()).collect(),
                apps: self.apps.clone(),
            }));
        }
        self.reopen.recall.clone()
    }

    /// Stops reopen memory sending windows until the next observation: while
    /// Nimble doesn't manage windows, the windows that open stay where they
    /// are when it manages them again, as at startup.
    /// Keeps each window's zone, column width and floating frame, so a closing
    /// window's go into reopen memory.
    pub fn note_shapes(
        &mut self,
        shapes: impl FnOnce() -> BTreeMap<WindowId, crate::tiling::Shape>,
    ) {
        if self.reopen.on {
            self.reopen.shapes = shapes();
        }
    }

    pub fn expect_launch(&mut self, app: crate::runtime::action::AppId) -> std::time::Instant {
        let at = std::time::Instant::now();
        self.reopen.launches.retain(|launch| launch.app != app);
        self.reopen.launches.push(Launch { app, at });
        at
    }

    pub fn cancel_launch(&mut self, at: std::time::Instant) {
        self.reopen.launches.retain(|launch| launch.at != at);
    }

    fn match_launches(&mut self, windows: &[Observed]) {
        self.reopen
            .launches
            .retain(|launch| launch.at.elapsed() < std::time::Duration::from_secs(20));
        if self.reopen.launches.is_empty() {
            return;
        }
        for window in windows {
            if !self.members.contains_key(&window.id)
                && !self.reopen.opened.contains(&window.id)
                && let Some(index) = self
                    .reopen
                    .launches
                    .iter()
                    .position(|launch| launch.matches(window))
            {
                self.reopen.launches.remove(index);
                self.reopen.opened.insert(window.id);
            }
        }
    }

    pub fn pause_reopen(&mut self) {
        self.reopen.ready = false;
    }

    pub fn prune(&mut self, live: Option<BTreeSet<WindowId>>) {
        if live
            .as_ref()
            .is_none_or(|live| self.apps.keys().any(|id| !live.contains(id)))
        {
            std::sync::Arc::make_mut(&mut self.apps)
                .retain(|id, _| live.as_ref().is_some_and(|live| live.contains(id)));
            self.reopen.recall = None;
        }
        if let Some(live) = live {
            self.remember_closed(&live);
            self.reopen.opened.retain(|id| live.contains(id));
            self.members.retain(|id, _| live.contains(id));
            for history in self.last.values_mut() {
                history.retain(|id| live.contains(id));
            }
            self.last.retain(|_, history| !history.is_empty());
            self.pending.retain(|id, _| live.contains(id));
            self.overlay_tries.retain(|id, _| live.contains(id));
        }
    }

    /// Notes in reopen memory the Workspace of each window that closed.
    fn remember_closed(&mut self, live: &BTreeSet<WindowId>) {
        if !self.reopen.on {
            self.reopen.seen.retain(|id, _| live.contains(id));
            return;
        }
        let closed: Vec<WindowId> = self
            .reopen
            .seen
            .keys()
            .filter(|id| !live.contains(id))
            .copied()
            .collect();
        let at = super::reopen::now();
        for id in closed {
            let Some((app, title)) = self.reopen.seen.remove(&id) else {
                continue;
            };
            let Some(workspace) = self
                .members
                .get(&id)
                .and_then(|name| self.config.index(name))
                .map(|index| self.config.named[index].id.clone())
            else {
                continue;
            };
            let shape = self.reopen.shapes.remove(&id).unwrap_or_default();
            self.reopen.recall = None;
            std::sync::Arc::make_mut(&mut self.reopen.memory)
                .remember_shaped(app, workspace, title, at, shape);
        }
    }

    /// The Workspace reopen memory sends a new window to: where the app's closed
    /// window with the same title was, else its most recent one, while none of
    /// the app's other windows is on a Workspace.
    fn recalled(&self, window: &Observed) -> Option<String> {
        if !self.reopen.on || !self.reopen.ready {
            return None;
        }
        if self.reopen.opened.contains(&window.id) {
            return None;
        }
        let (app, title) = self.reopen.seen.get(&window.id)?;
        if self.app_has_another_window(window) {
            return None;
        }
        let closed = self
            .reopen
            .memory
            .recall_closed(app, *title, super::reopen::now())?;
        self.config
            .find(&closed.workspace)
            .map(|desk| desk.id.clone())
    }

    /// Whether another window of the app is on a Workspace, minimised or not.
    fn app_has_another_window(&self, window: &Observed) -> bool {
        let app = self.apps.get(&window.id);
        app.is_some()
            && self
                .members
                .keys()
                .any(|id| *id != window.id && self.apps.get(id) == app)
    }

    pub fn update_exclusions(
        &mut self,
        windows: &[Observed],
        config: &crate::tiling::TilingConfig,
    ) {
        self.excluded = windows
            .iter()
            .filter(|w| config.excludes_beside_overlay(w.app(), &self.config.overlay))
            .map(|w| w.id)
            .collect();
    }

    /// Notes the Workspace a rule sends each window not yet on one to.
    pub fn update_placements(
        &mut self,
        windows: &[Observed],
        config: &crate::tiling::TilingConfig,
    ) {
        for w in windows {
            if !self.apps.contains_key(&w.id) {
                std::sync::Arc::make_mut(&mut self.apps)
                    .insert(w.id, super::reopen::app_key(w.app()));
                self.reopen.recall = None;
            }
        }
        self.reopen.on = config.return_reopened_apps;
        if self.reopen.on {
            self.match_launches(windows);
            for w in windows {
                let title = super::reopen::title_hash(&w.traits.title);
                match self.reopen.seen.get_mut(&w.id) {
                    Some(seen) => seen.1 = title,
                    None => {
                        let app = super::reopen::app_key(w.app());
                        self.reopen.seen.insert(w.id, (app, title));
                    }
                }
            }
            let ids: Vec<String> = self.config.named.iter().map(|d| d.id.clone()).collect();
            if ids != self.reopen.ids {
                self.reopen.recall = None;
                std::sync::Arc::make_mut(&mut self.reopen.memory)
                    .forget_missing(|id| ids.iter().any(|known| known == id));
                self.reopen.ids = ids;
            }
        } else {
            self.reopen.seen.clear();
            self.reopen.opened.clear();
            self.reopen.launches.clear();
        }
        self.places = config.rules.iter().any(|rule| rule.workspace.is_some())
            || (self.reopen.on && self.reopen.ready);
        if !self.places {
            self.sent.clear();
            self.recalled.clear();
            self.fresh.clear();
            return;
        }
        let mut recalled = BTreeSet::new();
        let ids: Vec<&str> = self
            .config
            .named
            .iter()
            .map(|desk| desk.id.as_str())
            .collect();
        self.sent = windows
            .iter()
            .filter(|w| {
                !self.members.contains_key(&w.id)
                    || self
                        .fresh
                        .get(&w.id)
                        .is_some_and(|fresh| fresh.title != w.traits.title)
            })
            .filter_map(|w| {
                let placement = config.placement_for(w.app(), &ids);
                match placement.workspace {
                    Some(workspace) => Some((w.id, (workspace, placement.windows))),
                    None => {
                        let workspace = self.recalled(w)?;
                        recalled.insert(w.id);
                        Some((w.id, (workspace, crate::tiling::NewWindows::Every)))
                    }
                }
            })
            .collect();
        self.recalled = recalled;
    }

    pub fn waiting(
        &self,
        windows: &[Observed],
        screens: &[Screen],
        held: BTreeSet<WindowId>,
        unshown: BTreeSet<WindowId>,
    ) -> BTreeSet<WindowId> {
        let hidden_by_rule = |id: &WindowId| {
            !self.recalled.contains(id)
                && windows
                    .iter()
                    .find(|window| window.id == *id)
                    .and_then(|window| self.sent_to(window))
                    .is_some_and(|desk| !self.is_selected(&desk, screens))
        };
        let unshown = unshown
            .into_iter()
            .filter(|id| !self.members.contains_key(id) && !hidden_by_rule(id));
        held.into_iter().chain(unshown).collect()
    }

    /// The Workspace a rule sends a new window to. A rule for the app's first
    /// window sends nothing while another of its windows is on a Workspace.
    fn sent_to(&self, window: &Observed) -> Option<String> {
        let (id, which) = self.sent.get(&window.id)?;
        if *which == crate::tiling::NewWindows::First && self.app_has_another_window(window) {
            return None;
        }
        self.config.find(id).map(|desk| desk.name.clone())
    }

    pub fn is_excluded(&self, id: WindowId) -> bool {
        self.excluded.contains(&id)
    }

    fn overlay(&self, window: &Observed) -> bool {
        !self.is_excluded(window.id) && self.config.overlay(window)
    }

    #[cfg(test)]
    pub fn observe(&mut self, windows: &[Observed], focused: Option<WindowId>, screens: &[Screen]) {
        self.observe_with_mode(windows, focused, screens, false, &BTreeSet::new());
    }

    pub fn observe_with_mode(
        &mut self,
        windows: &[Observed],
        focused: Option<WindowId>,
        screens: &[Screen],
        isolated: bool,
        held: &BTreeSet<WindowId>,
    ) -> bool {
        if screens.is_empty() {
            return false;
        }
        self.members
            .retain(|_, name| self.config.index(name).is_some());
        self.leave_hidden(screens);
        if self.config.named.is_empty() {
            self.excluded_frames.clear();
            self.observed_focus = focused;
            return false;
        }
        let previous_excluded = std::mem::take(&mut self.excluded_frames);
        let mut sent_now = Vec::new();
        let mut focus_moved = false;
        let mut shown_by_focus = false;
        let now = std::time::Instant::now();
        self.fresh.retain(|_, fresh| {
            now.saturating_duration_since(fresh.at) < crate::tiling::title_latch::SETTLE
        });
        for w in windows {
            if self.overlay(w) {
                self.members.remove(&w.id);
                continue;
            }
            let excluded = self.is_excluded(w.id);
            if !self.members.contains_key(&w.id) && !held.contains(&w.id) {
                let screen = screen_for(screens, w.frame);
                let sent = self.sent_to(w);
                let was_sent = sent.is_some();
                let desk = sent
                    .or_else(|| self.active_on(&screen.id, screens).map(str::to_owned))
                    .or_else(|| {
                        self.config
                            .index(self.current())
                            .map(|_| self.current().to_owned())
                    });
                if self.places {
                    self.fresh.insert(
                        w.id,
                        Fresh {
                            at: now,
                            title: w.traits.title.clone(),
                            sent: was_sent,
                            desk: desk.clone(),
                        },
                    );
                }
                if let Some(desk) = desk {
                    if was_sent {
                        sent_now.push((w.id, desk.clone()));
                    }
                    self.members.insert(w.id, desk);
                }
            } else if !held.contains(&w.id)
                && self.fresh.get(&w.id).is_some_and(|fresh| {
                    fresh.title != w.traits.title && fresh.desk.as_ref() == self.members.get(&w.id)
                })
            {
                let sent = self.sent_to(w);
                if let Some(fresh) = self.fresh.get_mut(&w.id) {
                    fresh.title.clone_from(&w.traits.title);
                    fresh.sent |= sent.is_some();
                    if sent.is_some() {
                        fresh.desk.clone_from(&sent);
                    }
                }
                if let Some(desk) = sent {
                    sent_now.push((w.id, desk.clone()));
                    self.members.insert(w.id, desk);
                }
            } else if let Some(fresh) = self.fresh.get_mut(&w.id) {
                fresh.title.clone_from(&w.traits.title);
            }
            if excluded {
                let previous = previous_excluded.get(&w.id).copied();
                focus_moved |=
                    self.observe_excluded_position(w, screens, previous) && focused == Some(w.id);
            }
        }
        if !focused.is_some_and(|id| held.contains(&id))
            && (focused != self.observed_focus || focus_moved)
        {
            self.observed_focus = focused;
            if let Some((id, desk)) =
                focused.and_then(|id| self.members.get(&id).cloned().map(|d| (id, d)))
                && (!isolated
                    || self.fresh.get(&id).is_some_and(|fresh| fresh.sent)
                    || self.is_selected(&desk, screens))
            {
                shown_by_focus = !self.is_selected(&desk, screens);
                self.select(&desk, screens);
                self.remember(&desk, id);
            }
        }
        for (id, desk) in sent_now {
            if focused != Some(id) && !self.is_selected(&desk, screens) {
                self.away.retain(|(other, _)| *other != id);
                self.away.push((id, desk));
                self.to_hide.insert(id);
            }
        }
        self.reopen.ready = true;
        shown_by_focus
    }

    /// The windows a rule sent to a Workspace that isn't showing and that are still to be
    /// hidden, each with the display that Workspace is on and, when the window is on
    /// another display, the move that takes it there. A window leaves the list once it is
    /// `hidden`, closed, on another Workspace, or its Workspace shows.
    pub fn sent_to_hide(
        &mut self,
        windows: &[Observed],
        screens: &[Screen],
        hidden: impl Fn(WindowId) -> bool,
    ) -> Vec<(WindowId, String, Option<Move>)> {
        let mut found = Vec::new();
        let to_hide = std::mem::take(&mut self.to_hide);
        for id in to_hide {
            let Some(window) = windows.iter().find(|w| w.id == id) else {
                continue;
            };
            let Some(desk) = self.members.get(&id) else {
                continue;
            };
            let Some(screen) = self
                .config
                .index(desk)
                .and_then(|index| self.config.named[index].screen(screens))
            else {
                continue;
            };
            if hidden(id) || self.is_selected(desk, screens) {
                continue;
            }
            self.to_hide.insert(id);
            found.push((id, screen.id.clone(), move_to(window, screen, screens)));
        }
        found
    }

    pub fn hide_later(&mut self, windows: std::collections::BTreeSet<WindowId>) {
        self.to_hide.extend(windows);
    }

    /// The windows a rule sent to a Workspace that isn't showing, each with
    /// that Workspace, since the last call: what the bar's notice names.
    pub fn take_sent_away(&mut self) -> Vec<(WindowId, String)> {
        std::mem::take(&mut self.away)
    }

    fn observe_excluded_position(
        &mut self,
        window: &Observed,
        screens: &[Screen],
        previous: Option<Rect>,
    ) -> bool {
        let here = screen_for(screens, window.frame);
        let (x, y) = window.frame.centre();
        if !here.work_area.contains(x, y) {
            if let Some(frame) = previous {
                self.excluded_frames.insert(window.id, frame);
            }
            return false;
        }
        self.excluded_frames.insert(window.id, window.frame);
        let crossed = previous.is_some_and(|frame| {
            let (x, y) = frame.centre();
            screens
                .iter()
                .find(|screen| screen.work_area.contains(x, y))
                .is_some_and(|screen| screen.id != here.id)
        });
        if !crossed {
            return false;
        }
        let assigned = self
            .members
            .get(&window.id)
            .and_then(|name| self.config.index(name))
            .and_then(|index| self.config.named[index].screen(screens));
        if assigned.is_none_or(|screen| screen.id == here.id) {
            return false;
        }
        let Some(desk) = self.active_on(&here.id, screens).map(str::to_owned) else {
            return false;
        };
        self.assign(window.id, &desk);
        true
    }

    fn resolved_screens(&self, screens: &[Screen]) -> Vec<Option<usize>> {
        self.config
            .named
            .iter()
            .map(|desk| {
                desk.screen(screens)
                    .and_then(|found| screens.iter().position(|screen| screen.id == found.id))
            })
            .collect()
    }

    fn shown_screens(&self, screens: &[Screen]) -> Vec<Option<usize>> {
        let mut resolved = self.resolved_screens(screens);
        for index in self.hidden(screens) {
            resolved[index] = None;
        }
        resolved
    }

    fn active_desk_by_screen(
        &self,
        screens: &[Screen],
        desk_screens: &[Option<usize>],
    ) -> Vec<Option<usize>> {
        screens
            .iter()
            .enumerate()
            .map(|(screen_index, screen)| {
                let first_local = desk_screens
                    .iter()
                    .position(|assigned| *assigned == Some(screen_index));
                self.active
                    .get(&screen.id)
                    .and_then(|history| {
                        history.iter().rev().find_map(|name| {
                            self.config
                                .named
                                .iter()
                                .enumerate()
                                .find(|(index, desk)| {
                                    desk_screens[*index] == Some(screen_index) && desk.name == *name
                                })
                                .map(|(index, _)| index)
                        })
                    })
                    .or(first_local)
            })
            .collect()
    }

    pub fn view(&self, screens: &[Screen]) -> DeskView {
        let desk_screens = self.resolved_screens(screens);
        let active_by_screen = self.active_desk_by_screen(screens, &self.shown_screens(screens));
        DeskView {
            members: self.members.clone(),
            displays: self
                .config
                .named
                .iter()
                .enumerate()
                .filter_map(|(index, d)| {
                    Some((d.name.clone(), screens[desk_screens[index]?].id.clone()))
                })
                .collect(),
            selected: screens
                .iter()
                .enumerate()
                .filter_map(|(index, s)| {
                    Some((
                        s.id.clone(),
                        self.config.named[active_by_screen[index]?].name.clone(),
                    ))
                })
                .collect(),
            layouts: self
                .config
                .named
                .iter()
                .filter_map(|d| Some((d.name.clone(), d.layout?)))
                .collect(),
            zone_layouts: self
                .config
                .named
                .iter()
                .filter_map(|d| Some((d.name.clone(), d.zone_layout.clone()?)))
                .collect(),
            display_layouts: self
                .config
                .named
                .iter()
                .filter(|d| !d.display_layouts.is_empty())
                .map(|d| (d.name.clone(), d.display_layouts.clone()))
                .collect(),
        }
    }

    pub fn assign(&mut self, id: WindowId, desk: &str) {
        if self.config.index(desk).is_some() {
            self.members.insert(id, desk.to_owned());
            for (name, history) in &mut self.last {
                if name != desk {
                    history.retain(|w| *w != id);
                }
            }
        }
    }

    /// Takes the Workspace the tiler gave a window, unless the window is new
    /// and a rule sends it elsewhere: `observe_with_mode` places that one.
    pub fn adopt(&mut self, id: WindowId, desk: &str, windows: &[Observed]) {
        if !self.members.contains_key(&id)
            && windows
                .iter()
                .find(|window| window.id == id)
                .and_then(|window| self.sent_to(window))
                .is_some_and(|sent| sent != desk)
        {
            return;
        }
        self.assign(id, desk);
    }

    pub fn parked_send(&self, id: WindowId, target: &str, screens: &[Screen]) -> ParkedSend {
        let display = |desk: &str| {
            let index = self.config.index(desk)?;
            Some(&self.config.named[index].screen(screens)?.id)
        };
        let Some(home) = self.members.get(&id) else {
            return ParkedSend::SameDisplay;
        };
        if home == target && !self.is_selected(target, screens) {
            ParkedSend::Already
        } else if display(target).is_none() || display(home) == display(target) {
            ParkedSend::SameDisplay
        } else {
            ParkedSend::Elsewhere(home.clone())
        }
    }

    pub fn retarget(&mut self, old: &str, target: Option<&str>, removing: bool) {
        if !removing && let Some(new) = target {
            super::desk_config::rename_live_id(old, new);
        }
        self.members.make_mut().retain(|id, name| {
            if name != old {
                return true;
            }
            let Some(target) = target else {
                self.pending.remove(id);
                return false;
            };
            *name = target.into();
            if removing {
                self.pending.insert(*id, 0);
            }
            true
        });
        for name in [&mut self.current, &mut self.previous] {
            if name == old {
                *name = target.unwrap_or_default().into();
            }
        }
        if self.previous == self.current {
            self.previous.clear();
        }
        if self.waited.remove(old)
            && let Some(target) = target
        {
            self.waited.insert(target.into());
        }
        for history in self.active.values_mut() {
            for name in history.iter_mut().filter(|name| *name == old) {
                *name = target.unwrap_or_default().into();
            }
            let mut seen = BTreeSet::new();
            history.reverse();
            history.retain(|name| !name.is_empty() && seen.insert(name.clone()));
            history.reverse();
        }
        if let Some(history) = self.last.remove(old)
            && let Some(target) = target
        {
            let destination = self.last.entry(target.into()).or_default();
            destination.extend(history);
            destination.truncate(HISTORY);
        }
    }

    /// Returns whether the current Workspace stayed current on the main display
    /// after its own was unplugged, so the caller can select it there through a
    /// switch.
    pub fn reconcile_selection(&mut self, screens: &[Screen]) -> bool {
        let before = self.previous_screens.clone();
        for screen in screens
            .iter()
            .filter(|s| before.iter().any(|b| b.id == s.id))
        {
            if self.active.get(&screen.id).is_none_or(|h| h.is_empty())
                && let Some(shown) = self.active_on(&screen.id, &before).map(str::to_owned)
            {
                self.active
                    .entry(screen.id.clone())
                    .or_default()
                    .push(shown);
            }
        }
        let stayed = self.stay_on_current(screens);
        let Some(current) = self
            .config
            .index(self.current())
            .map(|index| &self.config.named[index])
        else {
            return false;
        };
        if let Some(screen) = current.screen(screens)
            && let Some(active) = self.active_on(&screen.id, screens)
            && active != self.current()
        {
            let active = active.to_owned();
            self.leave_for(active);
        }
        self.leave_hidden(screens);
        stayed
    }

    /// Returns whether the current Workspace moved to another display, so the
    /// caller can select it there through a switch.
    pub fn replace_config(&mut self, config: Config, screens: &[Screen]) -> bool {
        if self.config == config {
            return false;
        }
        let current_display = |config: &Config| {
            config
                .index(self.current())
                .and_then(|index| config.named[index].screen(screens))
                .map(|screen| screen.id.clone())
        };
        let moved = current_display(&config)
            .is_some_and(|display| Some(display) != current_display(&self.config));
        for (id, name) in self.members.iter() {
            let display = |config: &Config| {
                config
                    .named
                    .iter()
                    .find(|desk| &desk.name == name)
                    .and_then(|desk| desk.screen(screens))
                    .map(|screen| &screen.id)
            };
            if display(&config) != display(&self.config) {
                self.pending.insert(*id, 0);
            }
        }
        self.members.retain(|_, name| config.index(name).is_some());
        super::desk_config::remember_live_ids(&config.named);
        for desk in config.named.iter().filter(|d| d.only_when_connected) {
            if self
                .config
                .find(&desk.name)
                .is_some_and(|old| !old.only_when_connected || old.displays != desk.displays)
            {
                self.waited.insert(desk.name.clone());
            }
        }
        self.config = config;
        self.leave_hidden(screens);
        moved
    }

    pub(super) fn summary(&self, screens: &[Screen]) -> Summary {
        let current = self.current();
        let hidden = self.hidden(screens);
        let desk_screens = self.shown_screens(screens);
        let active_by_screen = self.active_desk_by_screen(screens, &desk_screens);
        self.config
            .named
            .iter()
            .enumerate()
            .map(|(index, d)| {
                let screen_index = desk_screens[index];
                let screen = screen_index.map(|i| &screens[i]);
                (
                    d.name.clone(),
                    screen.map(|s| s.id.clone()),
                    screen.and_then(|s| s.app_kit_screen_index),
                    screen_index.is_some_and(|i| active_by_screen[i] == Some(index)),
                    current == d.name,
                    hidden.contains(&index),
                    self.last.get(&d.name).and_then(|h| h.first()).copied(),
                )
            })
            .collect()
    }

    pub fn snapshot(&self, screens: &[Screen]) -> Value {
        let current = self.current();
        let hidden = self.hidden(screens);
        let desk_screens = self.shown_screens(screens);
        let active_by_screen = self.active_desk_by_screen(screens, &desk_screens);
        self.config
            .named
            .iter()
            .enumerate()
            .map(|(index, d)| {
                let screen_index = desk_screens[index];
                let screen = screen_index.map(|i| &screens[i]);
                json!({"name":d.name, "displayId": screen.map(|s| &s.id),
                "appKitScreenIndex": screen.and_then(|s| s.app_kit_screen_index),
                "active":screen_index.is_some_and(|i| active_by_screen[i] == Some(index)),
                "focused":current == d.name,
                "hidden":hidden.contains(&index),
                "lastFocusedWindow":self.last.get(&d.name).and_then(|h| h.first())})
            })
            .collect()
    }

    #[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
    pub(super) fn bar_rows(&self, screens: &[Screen]) -> Vec<crate::bar::Workspace> {
        let hidden = self.hidden(screens);
        let desk_screens = self.shown_screens(screens);
        let active_by_screen = self.active_desk_by_screen(screens, &desk_screens);
        let labels = super::desk_config::labels(&self.config.named);
        let len = self.config.named.len();
        let mut counts = vec![0usize; len];
        if len <= 16 {
            for member in self.members.values() {
                if let Some(index) = self.config.named.iter().position(|d| d.name == *member) {
                    counts[index] += 1;
                }
            }
        } else {
            let mut by_name = BTreeMap::<&str, usize>::new();
            for member in self.members.values() {
                *by_name.entry(member.as_str()).or_default() += 1;
            }
            for (index, desk) in self.config.named.iter().enumerate() {
                counts[index] = by_name.get(desk.name.as_str()).copied().unwrap_or(0);
            }
        }
        let current = self.current();
        self.config
            .named
            .iter()
            .zip(labels)
            .enumerate()
            .filter(|(index, _)| !hidden.contains(index))
            .map(|(index, (desk, label))| {
                let screen_index = desk_screens[index];
                crate::bar::Workspace {
                    name: desk.name.clone(),
                    label,
                    display_id: screen_index.map(|i| screens[i].id.clone()),
                    focused: desk.name == current,
                    showing: screen_index.is_some_and(|i| active_by_screen[i] == Some(index)),
                    windows: counts[index],
                }
            })
            .collect()
    }

    pub fn describe(
        &self,
        row: &mut Value,
        screens: &[Screen],
        apps: &[(WindowId, String)],
        centred: Option<WindowId>,
    ) {
        let Some(name) = row["name"].as_str() else {
            return;
        };
        if let Some(desk) = self.config.named.iter().find(|desk| desk.name == name) {
            let mut windows: Vec<(usize, WindowId, &str)> = self
                .members
                .iter()
                .filter(|(_, member)| *member == name)
                .map(|(id, _)| {
                    apps.iter()
                        .position(|(known, _)| known == id)
                        .map_or((usize::MAX, *id, ""), |at| (at, *id, apps[at].1.as_str()))
                })
                .collect();
            windows.sort_unstable();
            let members = windows.len();
            row["apps"] = json!(windows.iter().map(|(_, _, app)| *app).collect::<Vec<_>>());
            if let Some(at) = windows.iter().position(|(_, id, _)| Some(*id) == centred) {
                row["centredApp"] = json!(at);
            }
            row["fallback"] = json!(
                !desk.displays.is_empty()
                    && desk.displays.screen(screens).is_none()
                    && !screens.is_empty()
            );
            row["members"] = json!(members);
        }
    }

    pub fn remember_selection(&mut self, screens: &[Screen]) {
        self.current = self.current().to_owned();
        for screen in screens {
            if let Some(name) = self.active_on(&screen.id, screens).map(str::to_owned) {
                self.select_on(&screen.id, &name);
            }
        }
    }

    pub fn is_selected(&self, desk: &str, screens: &[Screen]) -> bool {
        self.config
            .index(desk)
            .and_then(|index| self.config.named[index].screen(screens))
            .is_some_and(|screen| self.active_on(&screen.id, screens) == Some(desk))
    }

    pub fn app_window(
        &self,
        candidates: impl Iterator<Item = (WindowId, bool)>,
        screens: &[Screen],
    ) -> Option<(&str, WindowId, bool)> {
        candidates
            .filter_map(|(id, visible)| Some((self.members.get(&id)?.as_str(), id, visible)))
            .min_by_key(|&(desk, id, visible)| {
                let recency = self
                    .last
                    .get(desk)
                    .and_then(|history| history.iter().position(|&window| window == id));
                (
                    !(visible && self.is_selected(desk, screens)),
                    desk != self.current(),
                    desk != self.previous,
                    recency.unwrap_or(usize::MAX),
                )
            })
    }

    pub fn switch_to_window(
        &mut self,
        desk: &str,
        window: WindowId,
        windows: &[Observed],
        screens: &[Screen],
    ) -> Result<Option<Switch>, String> {
        self.switch_with_focus(
            "desk-switch",
            Some(desk),
            false,
            windows,
            SwitchFocus::Prefer(window),
            screens,
        )
    }

    pub fn switch(
        &mut self,
        command: &str,
        target: Option<&str>,
        no_wrap: bool,
        windows: &[Observed],
        focused: Option<WindowId>,
        screens: &[Screen],
    ) -> Result<Option<Switch>, String> {
        self.switch_with_focus(
            command,
            target,
            no_wrap,
            windows,
            SwitchFocus::Current(focused),
            screens,
        )
    }

    fn switch_with_focus(
        &mut self,
        command: &str,
        target: Option<&str>,
        no_wrap: bool,
        windows: &[Observed],
        focus: SwitchFocus,
        screens: &[Screen],
    ) -> Result<Option<Switch>, String> {
        let (focused, preferred) = match focus {
            SwitchFocus::Current(focused) => (focused, None),
            SwitchFocus::Prefer(id) => (None, Some(id)),
        };
        if no_wrap && !crate::tiling::actions::desk_steps(command) {
            return Err(format!("{command} does not accept --no-wrap."));
        }
        let current = self.current().to_owned();
        let index = self.config.index(&current).unwrap_or(0);
        let hidden = self.hidden(screens);
        let shown: Vec<usize> = (0..self.config.named.len())
            .filter(|at| *at == index || !hidden.contains(at))
            .collect();
        let count = shown.len();
        let index = shown.iter().position(|at| *at == index).unwrap_or(0);
        let name = match command {
            "desk-next" | "desk-send-next" => {
                if count == 0 || (no_wrap && index + 1 >= count) {
                    return Ok(None);
                }
                &self.config.named[shown[(index + 1) % count]].name
            }
            "desk-previous" | "desk-send-previous" => {
                if count == 0 || (no_wrap && index == 0) {
                    return Ok(None);
                }
                &self.config.named[shown[(index + count - 1) % count]].name
            }
            "desk-back" if self.config.index(&self.previous).is_some() => &self.previous,
            "desk-back" => return Err("There is no previous Workspace.".into()),
            "desk-switch" | "desk-send" | "desk-send-and-follow" | "desk-move-all-then-switch" => {
                let index = target
                    .and_then(|name| self.config.index(name))
                    .ok_or("Unknown Workspace.")?;
                &self.config.named[index].name
            }
            _ => return Err("Unknown Workspace command.".into()),
        }
        .clone();
        let screen = &self.config.named[self.config.index(&name).unwrap()]
            .screen(screens)
            .cloned()
            .ok_or("No display is available.")?;
        let stay = command == "desk-send";
        let send = stay
            || matches!(
                command,
                "desk-send-and-follow" | "desk-send-next" | "desk-send-previous"
            );
        let all = command == "desk-move-all-then-switch";
        if send
            && !windows
                .iter()
                .any(|w| Some(w.id) == focused && self.members.contains_key(&w.id))
        {
            return Err("No eligible window has focus.".into());
        }
        if stay && name == current && focused.is_some_and(|id| self.members.get(&id) == Some(&name))
        {
            return Ok(None);
        }
        let mut moves = Vec::new();
        for w in windows {
            let transfer = (send && Some(w.id) == focused)
                || (all && self.members.get(&w.id) == Some(&current));
            if transfer {
                self.members.insert(w.id, name.clone());
                self.forget(w.id);
                if Some(w.id) == focused && !stay {
                    self.remember(&name, w.id);
                }
            }
            if (transfer || (!stay && self.overlay(w)))
                && !(self.laid_out.contains(&w.id)
                    && display_of(screens, w.frame).is_some_and(|here| here.id == screen.id))
                && let Some(m) = if transfer {
                    move_to(w, screen, screens)
                } else {
                    self.overlay_move(w, screen, screens)
                }
            {
                if transfer && self.is_excluded(w.id) {
                    self.excluded_frames.insert(w.id, m.frame);
                }
                moves.push(m);
            }
        }
        let shown = if stay { current } else { name };
        let display = self.config.named[self.config.index(&shown).unwrap()]
            .screen(screens)
            .map(|s| s.id.clone());
        let mut raise: Vec<WindowId> = windows
            .iter()
            .filter(|w| {
                self.members.get(&w.id) == Some(&shown)
                    && !(stay && Some(w.id) == focused)
                    && (display.as_ref() == Some(&screen_for(screens, w.frame).id)
                        || moves.iter().any(|m| m.id == w.id))
            })
            .map(|w| w.id)
            .collect();
        let history = self.last.get(&shown).cloned().unwrap_or_default();
        let recency = |id: &WindowId| history.iter().position(|h| h == id);
        raise.sort_by_key(|id| std::cmp::Reverse(recency(id).unwrap_or(usize::MAX)));
        let away = if stay { focused } else { None };
        let focus = self.focus_in(&shown, windows, away, preferred);
        raise.retain(|id| Some(*id) != focus);
        if !stay {
            self.select(&shown, screens);
        }
        if let Some(id) = focus {
            self.remember(&shown, id);
        }
        Ok(Some(Switch {
            moves,
            display: screen.id.clone(),
            raise,
            focus,
        }))
    }

    /// The window to focus in `desk`: `preferred` when it is there, otherwise the most
    /// recently focused one, otherwise the first. `away` is never chosen.
    fn focus_in(
        &self,
        desk: &str,
        windows: &[Observed],
        away: Option<WindowId>,
        preferred: Option<WindowId>,
    ) -> Option<WindowId> {
        let history = self.last.get(desk).map(Vec::as_slice).unwrap_or_default();
        let recency = |id: &WindowId| history.iter().position(|h| h == id);
        let eligible = windows
            .iter()
            .filter(|w| {
                self.members.get(&w.id).is_some_and(|member| member == desk) && Some(w.id) != away
            })
            .map(|w| w.id);
        preferred
            .filter(|preferred| eligible.clone().any(|id| id == *preferred))
            .or_else(|| {
                eligible
                    .clone()
                    .filter(|id| recency(id).is_some())
                    .min_by_key(|id| recency(id))
            })
            .or_else(|| eligible.clone().next())
    }

    /// When `focused` sits in a hidden Workspace, returns the window that sending it there
    /// with `desk-send` would focus: the most recent other window in the current Workspace.
    /// Returns `None` when `focused` is visible or the current Workspace has no other window.
    pub fn focus_away_from_hidden(
        &mut self,
        focused: WindowId,
        windows: &[Observed],
        screens: &[Screen],
    ) -> Option<WindowId> {
        let home = self.members.get(&focused)?;
        if self.config.index(home).is_none() || self.is_selected(home, screens) {
            return None;
        }
        let current = self.current().to_owned();
        let focus = self.focus_in(&current, windows, Some(focused), None)?;
        self.remember(&current, focus);
        Some(focus)
    }

    fn remember(&mut self, desk: &str, id: WindowId) {
        self.forget(id);
        let history = self.last.entry(desk.to_owned()).or_default();
        history.insert(0, id);
        history.truncate(HISTORY);
    }

    fn forget(&mut self, id: WindowId) {
        for history in self.last.values_mut() {
            history.retain(|w| *w != id);
        }
        self.last.retain(|_, history| !history.is_empty());
    }

    /// The focused window, when its Workspace shows but another one is current.
    pub fn focus_off_current(&self, screens: &[Screen]) -> Option<WindowId> {
        self.observed_focus.filter(|id| {
            self.members
                .get(id)
                .is_some_and(|desk| desk != self.current() && self.is_selected(desk, screens))
        })
    }

    pub fn acknowledge_focus(&mut self, focused: Option<WindowId>) {
        self.observed_focus = focused;
    }

    pub fn focus_window(&mut self, id: WindowId, screens: &[Screen]) {
        if let Some(desk) = self.members.get(&id).cloned()
            && self.is_selected(&desk, screens)
        {
            self.observed_focus = Some(id);
            self.select(&desk, screens);
            self.remember(&desk, id);
        }
    }

    pub fn set_laid_out(&mut self, windows: BTreeSet<WindowId>) {
        self.laid_out = windows;
    }

    fn overlay_move(
        &mut self,
        window: &Observed,
        target: &Screen,
        screens: &[Screen],
    ) -> Option<Move> {
        let Some(movement) = move_to(window, target, screens) else {
            self.overlay_tries.remove(&window.id);
            return None;
        };
        let (display, tries) = self.overlay_tries.entry(window.id).or_default();
        if *display != target.id {
            *display = target.id.clone();
            *tries = 0;
        }
        if *tries >= REHOME_ATTEMPTS {
            return None;
        }
        *tries += 1;
        Some(movement)
    }

    #[cfg(test)]
    pub fn follow(&mut self, screens: &[Screen], windows: &[Observed]) -> Vec<Move> {
        self.follow_answering(screens, windows, &BTreeSet::new())
    }

    pub fn follow_answering(
        &mut self,
        screens: &[Screen],
        windows: &[Observed],
        stale: &BTreeSet<WindowId>,
    ) -> Vec<Move> {
        if screens != self.previous_screens {
            for (id, name) in self.members.iter() {
                let Some(desk) = self.config.index(name).map(|i| &self.config.named[i]) else {
                    continue;
                };
                let previous = desk.screen(&self.previous_screens);
                if previous.is_some_and(|p| desk.screen(screens).is_some_and(|s| s.id != p.id)) {
                    self.pending.insert(*id, 0);
                }
            }
            for w in windows {
                let (x, y) = w.frame.centre();
                if self.members.contains_key(&w.id)
                    && !screens.iter().any(|s| s.work_area.contains(x, y))
                {
                    self.pending.insert(w.id, 0);
                }
            }
            self.previous_screens = screens.to_vec();
        }
        self.pending.retain(|id, _| !self.laid_out.contains(id));
        let overlay_target = self
            .config
            .index(self.current())
            .and_then(|i| self.config.named[i].screen(screens))
            .cloned();
        let mut moves = Vec::new();
        for w in windows.iter().filter(|w| !stale.contains(&w.id)) {
            if self.overlay(w) {
                if let Some(target) = &overlay_target {
                    moves.extend(self.overlay_move(w, target, screens));
                }
                continue;
            }
            let Some(attempts) = self.pending.get_mut(&w.id) else {
                continue;
            };
            let Some(target) = self
                .members
                .get(&w.id)
                .and_then(|name| self.config.index(name))
                .and_then(|i| self.config.named[i].screen(screens))
            else {
                continue;
            };
            let m = move_to(w, target, screens);
            if m.is_none() || *attempts >= REHOME_ATTEMPTS {
                self.pending.remove(&w.id);
                continue;
            }
            *attempts += 1;
            moves.extend(m);
        }
        moves
    }
}

pub(crate) fn move_to(window: &Observed, target: &Screen, screens: &[Screen]) -> Option<Move> {
    let (x, y) = window.frame.centre();
    if target.work_area.contains(x, y) {
        return None;
    }
    let area = target.work_area;
    let source = screen_for(screens, window.frame).work_area;
    let width = window.frame.width.min(area.width);
    let height = window.frame.height.min(area.height);
    Some(Move {
        id: window.id,
        frame: Rect {
            x: area.x + (window.frame.x - source.x).clamp(0, area.width - width),
            y: area.y + (window.frame.y - source.y).clamp(0, area.height - height),
            width,
            height,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screens() -> Vec<Screen> {
        crate::tiling::screens(&json!([
            {"id":"ext","name":"HISENSE","primary":true,"appKitScreenIndex":0,
             "workArea":{"x":0,"y":0,"width":1000,"height":800}},
            {"id":"int","name":"Retina","primary":false,"builtIn":true,"appKitScreenIndex":1,
             "workArea":{"x":1000,"y":0,"width":800,"height":500}}
        ]))
    }

    fn window(id: WindowId, name: &str, x: i32) -> Observed {
        Observed {
            app_ids: Vec::new(),
            id,
            app_name: name.into(),
            traits: Default::default(),
            bundle_id: None,
            frame: Rect {
                x,
                y: 30,
                width: 100,
                height: 50,
            },
        }
    }

    #[test]
    fn a_workspace_saved_on_a_former_display_name_stays_on_that_display() {
        let screens = crate::tiling::screens(&json!([
            {"id":"main","name":"HKM 2700","formerName":r"\\.\DISPLAY1","primary":true,
             "workArea":{"x":0,"y":0,"width":2560,"height":1400}},
            {"id":"side","name":"Dell 40F1","formerName":r"\\.\DISPLAY2","primary":false,
             "workArea":{"x":2560,"y":0,"width":1080,"height":1880}}
        ]));
        let config = Config::parse(Some(&json!({"named": [
            {"name": "Main", "display": r"\\.\DISPLAY1"},
            {"name": "Side", "display": r"\\.\display2"}
        ]})))
        .unwrap();
        let home = |index: usize| config.named[index].screen(&screens).map(|s| s.id.as_str());
        assert_eq!(home(0), Some("main"));
        assert_eq!(home(1), Some("side"));
    }

    #[test]
    fn the_bar_keeps_configured_order_and_distinguishes_display_selection_from_focus() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::parse(Some(&json!({"named": [
                {"name": "Mail", "display": "ext"},
                {"name": "Code", "display": "int"},
                {"name": "Review", "display": "ext"}
            ]})))
            .unwrap(),
            ..Default::default()
        };
        desks.assign(1, "Mail");
        desks.assign(2, "Mail");
        desks.assign(3, "Code");
        desks.select("Review", &screens);
        desks.select("Code", &screens);

        let rows = desks.bar_rows(&screens);
        let values: Vec<_> = rows
            .iter()
            .map(|row| {
                (
                    row.name.as_str(),
                    row.display_id.as_deref(),
                    row.focused,
                    row.showing,
                    row.windows,
                )
            })
            .collect();
        assert_eq!(
            values,
            [
                ("Mail", Some("ext"), false, false, 2),
                ("Code", Some("int"), true, true, 1),
                ("Review", Some("ext"), false, true, 0),
            ]
        );
    }

    #[test]
    fn switching_reuses_membership_until_a_window_moves_or_closes() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.assign(1, "1");
        desks.assign(2, "2");
        desks.select("1", &screens);
        let before = desks.view(&screens);
        desks.prune(Some(BTreeSet::from([1, 2])));
        desks.observe_with_mode(&[], None, &screens, false, &BTreeSet::new());
        desks.select("2", &screens);
        let switched = desks.view(&screens);
        assert_ne!(before.selected, switched.selected);
        assert!(std::ptr::eq(&before.members[&1], &switched.members[&1]));

        desks.assign(1, "2");
        let moved = desks.view(&screens);
        assert_eq!(switched.members[&1], "1");
        assert_eq!(moved.members[&1], "2");
        desks.prune(Some(BTreeSet::from([1])));
        assert_eq!(moved.members[&2], "2");
        assert!(!desks.view(&screens).members.contains_key(&2));
    }

    #[test]
    fn a_window_still_being_dragged_joins_the_workspace_where_it_is_dropped() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks
            .switch("desk-switch", Some("7"), false, &[], None, &screens)
            .unwrap();
        desks
            .switch("desk-switch", Some("1"), false, &[], None, &screens)
            .unwrap();
        let held = BTreeSet::from([9]);
        desks.observe_with_mode(
            &[window(9, "Browser", 100)],
            Some(9),
            &screens,
            false,
            &held,
        );
        assert!(!desks.view(&screens).members.contains_key(&9));
        assert_eq!(desks.focus().0, "1");
        desks.observe_with_mode(
            &[window(9, "Browser", 1100)],
            Some(9),
            &screens,
            false,
            &BTreeSet::new(),
        );
        assert_eq!(desks.view(&screens).members[&9], "7");
        assert_eq!(desks.focus(), ("7", Some(9)));
    }

    fn reopen_config(rules: serde_json::Value) -> crate::tiling::TilingConfig {
        crate::tiling::TilingConfig::from_namespace(Some(&json!({ "rules": rules }))).unwrap()
    }

    /// One tick: what the manager does with the windows it sees.
    fn tick(desks: &mut Desks, windows: &[Observed], config: &crate::tiling::TilingConfig) {
        let screens = screens();
        desks.prune(Some(windows.iter().map(|w| w.id).collect()));
        desks.update_placements(windows, config);
        desks.observe_with_mode(windows, None, &screens, true, &BTreeSet::new());
    }

    fn titled(id: WindowId, name: &str, title: &str) -> Observed {
        let mut window = window(id, name, 10 * i32::try_from(id).unwrap());
        window.traits.title = title.into();
        window
    }

    /// Opens Mail on Workspace 1 when Nimble starts, moves it to `desk`, then closes it.
    fn mail_closed_on(desk: &str, config: &crate::tiling::TilingConfig) -> Desks {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        let mail = titled(2, "Mail", "Inbox");
        tick(&mut desks, std::slice::from_ref(&mail), config);
        assert_eq!(desks.view(&screens).members[&2], "1");
        desks
            .switch(
                "desk-send",
                Some(desk),
                false,
                std::slice::from_ref(&mail),
                Some(2),
                &screens,
            )
            .unwrap();
        tick(&mut desks, &[], config);
        desks
    }

    #[test]
    fn a_reopened_app_returns_to_the_workspace_its_window_closed_on() {
        let config = reopen_config(json!([]));
        let mut desks = mail_closed_on("4", &config);
        tick(&mut desks, &[titled(5, "Mail", "Inbox")], &config);
        assert_eq!(desks.view(&screens()).members[&5], "4");
        assert_eq!(desks.take_sent_away(), [(5, "4".to_owned())]);
    }

    #[test]
    fn opens_on_beats_reopen_memory_only_for_the_launched_app() {
        let config = reopen_config(json!([]));
        let mut desks = mail_closed_on("4", &config);
        let mut mail = titled(5, "Mail", "Starting");
        #[cfg(target_os = "macos")]
        let app = {
            mail.bundle_id = Some("mail".into());
            crate::runtime::action::AppId::BundleId { id: "mail".into() }
        };
        #[cfg(not(target_os = "macos"))]
        let app = crate::runtime::action::AppId::DesktopId { id: "mail".into() };
        mail.app_ids.push(app.clone());
        std::sync::Arc::make_mut(&mut desks.reopen.memory).remember(
            super::super::reopen::app_key(mail.app()),
            "4".into(),
            super::super::reopen::title_hash("Inbox"),
            super::super::reopen::now(),
        );
        desks.expect_launch(app);
        tick(&mut desks, &[titled(6, "Mail", "Inbox")], &config);
        assert_eq!(desks.member(6), Some("4"));
        tick(&mut desks, std::slice::from_ref(&mail), &config);
        assert_eq!(desks.member(5), Some("1"));
        mail.traits.title = "Inbox".into();
        tick(&mut desks, &[mail], &config);
        assert_eq!(desks.member(5), Some("1"));
    }

    #[test]
    fn windows_open_when_nimble_starts_stay_where_they_are() {
        let config = reopen_config(json!([]));
        let mail = mail_closed_on("4", &config);
        let mut desks = Desks {
            config: Config::legacy(),
            reopen: Reopen {
                memory: mail.reopen.memory.clone(),
                ..Reopen::default()
            },
            ..Desks::default()
        };
        tick(&mut desks, &[titled(5, "Mail", "Inbox")], &config);
        assert_eq!(desks.view(&screens()).members[&5], "1");
    }

    #[test]
    fn a_window_with_the_closed_window_s_title_returns_to_its_workspace() {
        let config = reopen_config(json!([]));
        let screens = screens();
        let mut desks = mail_closed_on("4", &config);
        let calendar = titled(3, "Mail", "Calendar");
        tick(&mut desks, std::slice::from_ref(&calendar), &config);
        assert_eq!(desks.view(&screens).members[&3], "4");
        desks
            .switch(
                "desk-send",
                Some("6"),
                false,
                std::slice::from_ref(&calendar),
                Some(3),
                &screens,
            )
            .unwrap();
        tick(&mut desks, &[], &config);
        tick(&mut desks, &[titled(7, "Mail", "Inbox")], &config);
        assert_eq!(desks.view(&screens).members[&7], "4");
        tick(&mut desks, &[], &config);
        tick(&mut desks, &[titled(8, "Mail", "Drafts")], &config);
        assert_eq!(desks.view(&screens).members[&8], "4");
    }

    #[test]
    fn a_new_window_of_an_app_already_open_opens_where_you_are() {
        let config = reopen_config(json!([]));
        let mut desks = mail_closed_on("4", &config);
        let windows = [titled(5, "Mail", "Inbox")];
        tick(&mut desks, &windows, &config);
        let windows = [titled(5, "Mail", "Inbox"), titled(6, "Mail", "Inbox")];
        tick(&mut desks, &windows, &config);
        assert_eq!(desks.view(&screens()).members[&6], "1");
    }

    /// One tick in which the windows of `known` that aren't in `windows` are
    /// minimised.
    fn tick_with_minimised(
        desks: &mut Desks,
        windows: &[Observed],
        known: &[WindowId],
        config: &crate::tiling::TilingConfig,
    ) {
        let screens = screens();
        desks.prune(Some(known.iter().copied().collect()));
        desks.update_placements(windows, config);
        desks.observe_with_mode(windows, None, &screens, true, &BTreeSet::new());
    }

    #[test]
    fn an_app_whose_only_window_is_minimised_still_has_a_window_open() {
        let config = reopen_config(json!([]));
        let mut desks = mail_closed_on("4", &config);
        let screens = screens();
        desks.expect_launch(crate::runtime::action::AppId::DesktopId { id: "x".into() });
        let first = titled(5, "Mail", "Inbox");
        desks.reopen.opened.insert(5);
        tick(&mut desks, std::slice::from_ref(&first), &config);
        assert_eq!(desks.view(&screens).members[&5], "1");
        tick_with_minimised(&mut desks, &[], &[5], &config);
        let recall = desks.reopen_recall().unwrap();
        let new = titled(6, "Mail", "Inbox");
        assert_eq!(
            recall.shape(&new, &[], &desks.members, &config),
            None,
            "nor does it take the closed window's place"
        );
        tick_with_minimised(&mut desks, &[new], &[5, 6], &config);
        assert_eq!(desks.view(&screens).members[&6], "1");

        let rule = reopen_config(json!([
            {"appName": "Slack", "manage": "tile", "workspace": "3", "windows": "first"}
        ]));
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        tick(&mut desks, &[window(2, "Slack", 20)], &rule);
        assert_eq!(desks.view(&screens).members[&2], "3");
        tick_with_minimised(&mut desks, &[window(3, "Slack", 30)], &[2, 3], &rule);
        assert_eq!(desks.view(&screens).members[&3], "1");
        tick_with_minimised(&mut desks, &[], &[], &rule);
        tick(&mut desks, &[window(4, "Slack", 30)], &rule);
        assert_eq!(desks.view(&screens).members[&4], "3");
    }

    #[test]
    fn a_rule_and_a_bench_place_a_window_before_reopen_memory() {
        let plain = reopen_config(json!([]));
        let rule = reopen_config(json!([{"appName": "Mail", "manage": "tile", "workspace": "3"}]));
        let mut desks = mail_closed_on("4", &plain);
        tick(&mut desks, &[titled(5, "Mail", "Inbox")], &rule);
        assert_eq!(desks.view(&screens()).members[&5], "3");

        let mut desks = mail_closed_on("4", &plain);
        let windows = [titled(5, "Mail", "Inbox")];
        desks.update_placements(&windows, &plain);
        desks.observe_with_mode(&windows, None, &screens(), true, &BTreeSet::from([5]));
        assert!(!desks.view(&screens()).members.contains_key(&5));
    }

    #[test]
    fn switching_return_reopened_apps_off_opens_windows_where_you_are() {
        let config = reopen_config(json!([]));
        let mut desks = mail_closed_on("4", &config);
        let off = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "returnReopenedApps": false
        })))
        .unwrap();
        tick(&mut desks, &[titled(5, "Mail", "Inbox")], &off);
        assert_eq!(desks.view(&screens()).members[&5], "1");
    }

    #[test]
    fn a_deleted_workspace_is_forgotten() {
        let config = reopen_config(json!([]));
        let mut desks = mail_closed_on("4", &config);
        desks.config.named.retain(|desk| desk.id != "4");
        tick(&mut desks, &[], &config);
        desks.config = Config::legacy();
        tick(&mut desks, &[titled(5, "Mail", "Inbox")], &config);
        assert_eq!(desks.view(&screens()).members[&5], "1");
    }

    #[test]
    fn reopen_memory_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reopen-memory.json");
        let config = reopen_config(json!([]));
        let started = || {
            let mut desks = Desks {
                config: Config::legacy(),
                ..Desks::default()
            };
            desks.open_reopen_memory(path.clone());
            desks
        };
        let screens = screens();
        let mut desks = started();
        tick(&mut desks, &[], &config);
        let mail = titled(2, "Mail", "Inbox");
        tick(&mut desks, std::slice::from_ref(&mail), &config);
        assert_eq!(desks.view(&screens).members[&2], "1");
        desks
            .switch(
                "desk-send",
                Some("4"),
                false,
                std::slice::from_ref(&mail),
                Some(2),
                &screens,
            )
            .unwrap();
        tick(&mut desks, &[], &config);
        drop(desks);

        let mut restarted = started();
        tick(&mut restarted, &[], &config);
        tick(&mut restarted, &[titled(9, "Mail", "Inbox")], &config);
        assert_eq!(restarted.view(&screens).members[&9], "4");
        assert!(!std::fs::read_to_string(path).unwrap().contains("Inbox"));
    }

    #[test]
    fn a_rule_sends_new_windows_to_its_workspace_and_shows_it_when_they_take_focus() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [{"appName": "Slack", "manage": "tile", "workspace": "3"}]
        })))
        .unwrap();
        let windows = [window(1, "Editor", 10), window(2, "Slack", 20)];
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, Some(1), &screens, true, &BTreeSet::new());
        assert_eq!(desks.view(&screens).members[&2], "3");
        assert_eq!(desks.view(&screens).members[&1], "1");
        assert_eq!(desks.focus(), ("1", Some(1)));

        let windows = [
            window(1, "Editor", 10),
            window(2, "Slack", 20),
            window(3, "Slack", 30),
        ];
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, Some(3), &screens, true, &BTreeSet::new());
        assert_eq!(desks.view(&screens).members[&3], "3");
        assert_eq!(desks.focus(), ("3", Some(3)));
    }

    #[test]
    fn a_sent_window_that_takes_focus_a_moment_later_still_shows_its_workspace() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [{"appName": "Slack", "manage": "tile", "workspace": "3"}]
        })))
        .unwrap();
        let windows = [window(1, "Editor", 10), window(2, "Slack", 20)];
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, Some(1), &screens, true, &BTreeSet::new());
        assert_eq!(desks.focus(), ("1", Some(1)));
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, Some(2), &screens, true, &BTreeSet::new());
        assert_eq!(desks.focus(), ("3", Some(2)));
    }

    #[test]
    fn a_title_that_changes_as_the_window_opens_lets_its_rule_send_it() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [{"title": "Slack", "manage": "tile", "workspace": "3"}]
        })))
        .unwrap();
        let mut browser = window(2, "Browser", 20);
        browser.traits.title = "Untitled".into();
        desks.update_placements(std::slice::from_ref(&browser), &config);
        desks.observe(std::slice::from_ref(&browser), None, &screens);
        assert_eq!(desks.view(&screens).members[&2], "1");
        browser.traits.title = "Slack | general".into();
        desks.update_placements(std::slice::from_ref(&browser), &config);
        desks.observe(std::slice::from_ref(&browser), None, &screens);
        assert_eq!(desks.view(&screens).members[&2], "3");
    }

    #[test]
    fn a_bench_window_keeps_its_workspace_before_any_rule() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [{"appName": "Slack", "manage": "tile", "workspace": "3"}]
        })))
        .unwrap();
        let windows = [window(2, "Slack", 20)];
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, None, &screens, false, &BTreeSet::from([2]));
        assert!(!desks.view(&screens).members.contains_key(&2));
    }

    #[test]
    fn a_window_sent_to_a_hidden_workspace_is_listed_for_the_bar_once() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [
                {"appName": "Slack", "manage": "tile", "workspace": "3"},
                {"appName": "Notes", "manage": "tile", "workspace": "1"}
            ]
        })))
        .unwrap();
        let windows = [
            window(1, "Editor", 10),
            window(2, "Slack", 20),
            window(4, "Notes", 40),
        ];
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, Some(1), &screens, true, &BTreeSet::new());
        assert_eq!(desks.take_sent_away(), [(2, "3".to_owned())]);
        assert!(desks.take_sent_away().is_empty());

        let windows = [
            window(1, "Editor", 10),
            window(2, "Slack", 20),
            window(4, "Notes", 40),
            window(5, "Slack", 50),
        ];
        desks.update_placements(&windows, &config);
        desks.observe_with_mode(&windows, Some(5), &screens, true, &BTreeSet::new());
        assert!(desks.take_sent_away().is_empty());
    }

    #[test]
    fn a_window_a_bench_moves_after_it_opens_stays_when_its_title_changes() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [{"title": "general", "manage": "tile", "workspace": "3"}]
        })))
        .unwrap();
        let mut slack = window(2, "Slack", 20);
        slack.traits.title = "Slack".into();
        desks.update_placements(std::slice::from_ref(&slack), &config);
        desks.observe(std::slice::from_ref(&slack), None, &screens);
        assert_eq!(desks.view(&screens).members[&2], "1");

        desks
            .switch(
                "desk-send",
                Some("5"),
                false,
                std::slice::from_ref(&slack),
                Some(2),
                &screens,
            )
            .unwrap();
        assert_eq!(desks.view(&screens).members[&2], "5");

        slack.traits.title = "Slack | general".into();
        desks.update_placements(std::slice::from_ref(&slack), &config);
        desks.observe(std::slice::from_ref(&slack), None, &screens);
        assert_eq!(desks.view(&screens).members[&2], "5");
    }

    #[test]
    fn a_first_window_rule_sends_only_the_apps_first_window() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "rules": [
                {"appName": "Slack", "manage": "tile", "workspace": "3", "windows": "first"},
                {"appName": "Mail", "manage": "tile", "workspace": "nowhere"}
            ]
        })))
        .unwrap();
        let first = [window(2, "Slack", 20), window(4, "Mail", 40)];
        desks.update_placements(&first, &config);
        desks.observe(&first, None, &screens);
        assert_eq!(desks.view(&screens).members[&2], "3");
        assert_eq!(desks.view(&screens).members[&4], "1");
        let second = [window(2, "Slack", 20), window(3, "Slack", 30)];
        desks.update_placements(&second, &config);
        desks.observe(&second, None, &screens);
        assert_eq!(desks.view(&screens).members[&3], "1");
    }

    #[test]
    fn a_new_excluded_window_joins_its_display_and_takes_focus() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks
            .switch("desk-switch", Some("7"), false, &[], None, &screens)
            .unwrap();
        desks
            .switch("desk-switch", Some("1"), false, &[], None, &screens)
            .unwrap();

        let windows = [window(9, "OpenWhispr", 1100)];
        let config = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "exclude":[{"appName":"OpenWhispr"}]
        })))
        .unwrap();
        desks.update_exclusions(&windows, &config);
        desks.observe_with_mode(&windows, Some(9), &screens, true, &BTreeSet::new());
        assert_eq!(desks.view(&screens).members[&9], "7");
        assert_eq!(desks.focus(), ("7", Some(9)));
        assert_eq!(desks.snapshot(&screens)[6]["lastFocusedWindow"], 9);

        let switched = desks
            .switch("desk-switch", Some("1"), false, &windows, Some(9), &screens)
            .unwrap()
            .unwrap();
        assert!(switched.moves.is_empty());
        let switched = desks
            .switch("desk-switch", Some("7"), false, &windows, None, &screens)
            .unwrap()
            .unwrap();
        assert_eq!(switched.focus, Some(9));
    }

    #[test]
    fn an_overlay_chosen_by_its_program_joins_no_workspace() {
        let mut overlay = window(3, "Whispr", 80);
        overlay.app_ids.push(crate::runtime::action::AppId::Exe {
            path: "C:\\Program Files\\Whispr\\whispr.exe".into(),
        });
        let windows = [window(1, "Editor", 10), window(2, "Mail", 20), overlay];
        let mut desks = Desks {
            config: Config {
                overlay: "c:/program files/whispr/Whispr.exe".into(),
                ..Config::legacy()
            },
            ..Desks::default()
        };
        desks.observe(&windows, Some(2), &screens());
        assert!(desks.members.contains_key(&2));
        assert!(!desks.members.contains_key(&3));
    }

    #[test]
    fn transfer_follows_the_focused_window_and_the_overlay_stays_floating() {
        let windows = [
            window(1, "Editor", 10),
            window(2, "Editor", 20),
            window(3, "OpenWhispr", 80),
        ];
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(2), &screens);
        let sent = desks
            .switch(
                "desk-send-and-follow",
                Some("7"),
                false,
                &windows,
                Some(2),
                &screens,
            )
            .unwrap()
            .unwrap();
        assert_eq!(sent.focus, Some(2));
        assert_eq!(sent.moves.len(), 2);
        assert_eq!((sent.moves[0].id, sent.moves[0].frame.x), (2, 1020));
        assert_eq!((sent.moves[1].id, sent.moves[1].frame.x), (3, 1080));
        assert_eq!(desks.members.get(&1).unwrap(), "1");
        assert!(!desks.members.contains_key(&3));
        let back = desks
            .switch("desk-back", None, false, &windows, Some(2), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(back.focus, Some(1));
        let all = desks
            .switch(
                "desk-move-all-then-switch",
                Some("7"),
                false,
                &windows,
                Some(1),
                &screens,
            )
            .unwrap()
            .unwrap();
        assert_eq!(all.focus, Some(1));
        assert_eq!(desks.members.get(&1).unwrap(), "7");
        assert_eq!(desks.members.get(&2).unwrap(), "7");
        assert!(
            desks
                .switch("desk-switch", Some("1"), false, &windows, None, &screens)
                .unwrap()
                .unwrap()
                .focus
                .is_none()
        );
        assert_eq!(desks.snapshot(&screens).as_array().unwrap().len(), 7);
    }

    #[test]
    fn a_scrolling_side_window_past_the_edge_keeps_its_workspace() {
        let mut screens = screens();
        screens.swap_remove(0);
        screens[0].primary = true;
        let mut aside = window(2, "Editor", 1750);
        aside.frame.width = 700;
        let windows = [window(1, "Editor", 1100), aside];
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(1), &screens);
        assert_eq!(desks.members[&2], desks.members[&1]);
        desks.set_laid_out([1, 2].into());
        for _ in 0..3 {
            assert!(desks.follow(&screens, &windows).is_empty());
        }
    }

    #[test]
    fn a_floating_window_sent_on_the_same_display_comes_fully_into_view() {
        let screens = screens();
        let mut config = Config::legacy();
        config.named[0].displays = screens[0].id.as_str().into();
        config.named[1].displays = screens[0].id.as_str().into();
        let (first, second) = (config.named[0].name.clone(), config.named[1].name.clone());
        let area = screens[0].work_area;
        let mut floating = window(1, "Editor", area.x - 400);
        floating.frame.width = 600;
        let windows = [floating];
        for in_strip in [false, true] {
            let mut desks = Desks {
                config: config.clone(),
                ..Desks::default()
            };
            desks.observe(&windows, Some(1), &screens);
            desks.members.insert(1, first.clone());
            if in_strip {
                desks.set_laid_out([1].into());
            }
            let switch = desks
                .switch(
                    "desk-send",
                    Some(&second),
                    false,
                    &windows,
                    Some(1),
                    &screens,
                )
                .unwrap()
                .unwrap();
            let moved = switch.moves.iter().find(|m| m.id == 1);
            assert_eq!(moved.is_none(), in_strip);
            assert!(moved.is_none_or(|m| m.frame.x >= area.x));
        }
    }

    fn at_two_desks(named: serde_json::Value, waiting: &[&str]) -> Desks {
        let saved = json!({
            "deskDisplays": {"Top": "Retina", "Side": "Retina"},
            "workspacesOnlyWhenConnected": waiting,
        });
        let config = Config::parse(Some(&json!({ "named": named })))
            .unwrap()
            .with_saved(&crate::runtime::known_displays::SavedDisplays::of(Some(
                &saved,
            )));
        Desks {
            config,
            ..Desks::default()
        }
    }

    fn mail_top_code(waiting: &[&str]) -> Desks {
        at_two_desks(
            json!([{"name": "Mail"}, {"name": "Top", "label": "t"}, {"name": "Code"}]),
            waiting,
        )
    }

    fn listed(desks: &Desks, screens: &[Screen]) -> Vec<String> {
        desks
            .bar_rows(screens)
            .into_iter()
            .map(|row| row.label)
            .collect()
    }

    fn go(
        desks: &mut Desks,
        command: &str,
        target: Option<&str>,
        windows: &[Observed],
        to: &[Screen],
    ) {
        desks
            .switch(command, target, false, windows, None, to)
            .unwrap();
    }

    #[test]
    fn unplugging_keeps_a_workspace_with_windows_until_it_is_empty_and_left() {
        let screens = screens();
        let remaining = &screens[..1];
        let mut desks = mail_top_code(&["top"]);
        let windows = [window(1, "Editor", 23), window(2, "Chat", 1090)];
        desks.observe(&windows, None, &screens);
        assert_eq!(desks.member(2), Some("Top"));
        assert!(desks.follow(&screens, &windows).is_empty());

        desks.reconcile_selection(remaining);
        let moved = desks.follow(remaining, &windows);
        assert_eq!(moved.iter().map(|m| m.id).collect::<Vec<_>>(), [2]);
        assert_eq!(listed(&desks, remaining), ["1", "T", "3"]);

        go(&mut desks, "desk-switch", Some("Top"), &windows, remaining);
        desks.prune(Some(BTreeSet::from([1])));
        desks.observe(&windows[..1], None, remaining);
        assert_eq!(desks.current(), "Top");
        assert_eq!(listed(&desks, remaining), ["1", "T", "3"]);

        go(&mut desks, "desk-next", None, &windows[..1], remaining);
        assert_eq!(desks.current(), "Code");
        assert_eq!(listed(&desks, remaining), ["1", "3"]);
        assert_eq!(desks.snapshot(remaining)[1]["hidden"], true);
        go(&mut desks, "desk-previous", None, &windows[..1], remaining);
        assert_eq!(desks.current(), "Mail");
        go(&mut desks, "desk-next", None, &windows[..1], remaining);
        assert_eq!(desks.current(), "Code");
        for (command, target) in [
            ("desk-switch", Some("Top")),
            ("desk-send", Some("Top")),
            ("desk-send-and-follow", Some("Top")),
            ("desk-move-all-then-switch", Some("Top")),
        ] {
            assert_eq!(
                desks.hidden_target(command, target, remaining),
                Some(("T".to_owned(), "Retina"))
            );
        }
        assert_eq!(
            desks.hidden_target("desk-switch", Some("Code"), remaining),
            None
        );

        desks.reconcile_selection(&screens);
        assert_eq!(listed(&desks, &screens), ["1", "T", "3"]);
        assert_eq!(desks.active_on("int", &screens), Some("Top"));
        assert_eq!(
            desks.hidden_target("desk-switch", Some("Top"), &screens),
            None
        );
    }

    fn visited_while_unplugged(waiting: &[&str]) -> Desks {
        let screens = screens();
        let remaining = &screens[..1];
        let mut desks = mail_top_code(waiting);
        let windows = [window(1, "Editor", 23), window(2, "Chat", 1090)];
        desks.observe(&windows, None, &screens);
        desks.follow(&screens, &windows);
        go(&mut desks, "desk-switch", Some("Mail"), &windows, &screens);
        desks.reconcile_selection(remaining);
        desks.follow(remaining, &windows);
        go(&mut desks, "desk-switch", Some("Top"), &windows, remaining);
        desks.reconcile_selection(&screens);
        desks.follow(&screens, &windows);
        desks
    }

    #[test]
    fn a_workspace_visited_while_unplugged_hides_at_the_next_unplug_once_empty_and_left() {
        let screens = screens();
        let remaining = &screens[..1];
        for switched_on_later in [false, true] {
            let waiting: &[&str] = if switched_on_later { &[] } else { &["top"] };
            let mut desks = visited_while_unplugged(waiting);
            if switched_on_later {
                desks.replace_config(mail_top_code(&["top"]).config, &screens);
            }
            desks.prune(Some(BTreeSet::from([1])));
            let side = Screen {
                id: "side".into(),
                name: "Side".into(),
                primary: false,
                ..screens[1].clone()
            };
            desks.config.named[2].displays = "Side".into();
            let docked = [screens[1].clone(), side];
            go(&mut desks, "desk-switch", Some("Code"), &[], &docked);
            desks.observe(&[], None, &docked);

            desks.reconcile_selection(remaining);
            assert_ne!(desks.current(), "Top");
            assert_eq!(listed(&desks, remaining), ["1", "3"]);
        }
    }

    #[test]
    fn a_workspace_moved_off_the_main_display_does_not_come_back_empty_at_the_next_unplug() {
        let mut screens = screens();
        screens.push(Screen {
            id: "side".into(),
            name: "Side".into(),
            primary: false,
            ..screens[1].clone()
        });
        let on = |display: &str| {
            let mut config = mail_top_code(&["top"]).config;
            config.named[1].displays = display.into();
            config.named[2].displays = "Side".into();
            config
        };
        let mut desks = Desks {
            config: on("main"),
            ..Desks::default()
        };
        desks.observe(&[], None, &screens);
        go(&mut desks, "desk-switch", Some("Top"), &[], &screens);
        assert_eq!(desks.active_on("ext", &screens), Some("Top"));

        desks.replace_config(on("Retina"), &screens);
        go(&mut desks, "desk-switch", Some("Code"), &[], &screens);
        let remaining = &screens[..1];
        desks.reconcile_selection(remaining);
        assert_ne!(desks.current(), "Top");
        assert_eq!(listed(&desks, remaining), ["1", "3"]);
    }

    #[test]
    fn unplugging_stays_on_the_current_workspace_until_you_leave_it() {
        let screens = screens();
        let remaining = &screens[..1];
        let mut desks = visited_while_unplugged(&["top"]);
        desks.prune(Some(BTreeSet::from([1])));
        assert_eq!(desks.current(), "Top");
        desks.reconcile_selection(remaining);
        assert_eq!(desks.current(), "Top");
        assert_eq!(listed(&desks, remaining), ["1", "T", "3"]);

        desks.reconcile_selection(remaining);
        go(&mut desks, "desk-switch", Some("Mail"), &[], remaining);
        desks.reconcile_selection(remaining);
        assert_eq!(desks.current(), "Mail");
        assert_eq!(listed(&desks, remaining), ["1", "3"]);
    }

    #[test]
    fn a_window_sent_to_a_hidden_workspace_shows_it_and_reconnecting_takes_it_back() {
        let screens = screens();
        let remaining = &screens[..1];
        let mut desks = mail_top_code(&["top"]);
        let mut windows = [window(1, "Editor", 23), window(2, "Chat", 40)];
        desks.observe(&windows, None, remaining);
        desks.follow(remaining, &windows);
        assert_eq!(listed(&desks, remaining), ["1", "3"]);
        desks.assign(2, "Top");
        assert_eq!(listed(&desks, remaining), ["1", "T", "3"]);
        assert_eq!(desks.view(remaining).displays["Top"], "ext");

        desks.reconcile_selection(&screens);
        let moved = desks.follow(&screens, &windows);
        assert_eq!(moved.len(), 1);
        windows[1].frame = moved[0].frame;
        assert_eq!(screen_for(&screens, windows[1].frame).id, "int");
        assert!(desks.is_selected("Top", &screens));
    }

    #[test]
    fn the_first_workspace_stays_when_every_one_would_hide() {
        let screens = screens();
        let mut desks = at_two_desks(json!([{"name": "Top"}, {"name": "Side"}]), &["top", "side"]);
        desks.observe(&[], None, &screens[..1]);
        assert_eq!(listed(&desks, &screens[..1]), ["1"]);
        assert_eq!(desks.current(), "Top");
        assert_eq!(listed(&desks, &screens), ["1", "2"]);
    }

    #[test]
    fn a_hidden_first_workspace_is_never_the_current_one() {
        let screens = screens();
        let mut desks = at_two_desks(json!([{"name": "Top"}, {"name": "Mail"}]), &["top"]);
        desks.observe(&[], None, &screens[..1]);
        assert_eq!(desks.current(), "Mail");
        assert_eq!(listed(&desks, &screens[..1]), ["2"]);

        let mut restarted = at_two_desks(json!([{"name": "Mail"}, {"name": "Top"}]), &["top"]);
        let selected = BTreeMap::from([
            ("ext".to_owned(), "Mail".to_owned()),
            ("int".to_owned(), "Top".to_owned()),
        ]);
        restarted.restore_selection(&screens[..1], &selected, "Top");
        assert_eq!(restarted.current(), "Mail");
        assert_eq!(listed(&restarted, &screens[..1]), ["1"]);
    }

    #[test]
    fn main_display_no_displays_or_the_switch_off_never_hide_a_workspace() {
        let screens = screens();
        let mut off = mail_top_code(&[]);
        off.observe(&[], None, &screens[..1]);
        assert_eq!(listed(&off, &screens[..1]), ["1", "T", "3"]);
        for displays in [json!(["Retina", "main"]), json!([])] {
            let saved = json!({
                "deskDisplays": {"top": displays},
                "workspacesOnlyWhenConnected": ["top"],
            });
            let mut desks = mail_top_code(&[]);
            desks.config =
                desks
                    .config
                    .with_saved(&crate::runtime::known_displays::SavedDisplays::of(Some(
                        &saved,
                    )));
            desks.observe(&[], None, &screens[..1]);
            assert_eq!(listed(&desks, &screens[..1]), ["1", "T", "3"]);
        }
    }

    #[test]
    fn unplug_keeps_the_surviving_active_desk_and_recovers_visible_frames() {
        let screens = screens();
        let windows = [window(1, "Editor", 23), window(2, "Editor", 1090)];
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(2), &screens);
        desks
            .switch("desk-switch", Some("3"), false, &windows, None, &screens)
            .unwrap();
        desks
            .switch("desk-switch", Some("7"), false, &windows, None, &screens)
            .unwrap();
        assert!(desks.follow(&screens, &windows).is_empty());
        let remaining = &screens[..1];
        desks.reconcile_selection(remaining);
        assert_eq!(desks.current(), "3");
        let moved = desks.follow(remaining, &windows);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].id, 2);
        let (x, y) = moved[0].frame.centre();
        assert!(remaining[0].work_area.contains(x, y));
        let snapshot = desks.snapshot(remaining);
        assert_eq!(snapshot[6]["appKitScreenIndex"], 0);
        desks.reconcile_selection(&screens);
        let snapshot = desks.snapshot(&screens);
        assert_eq!(snapshot[2]["active"], true);
        assert_eq!(snapshot[6]["active"], true);
        assert_eq!(snapshot[6]["appKitScreenIndex"], 1);
    }

    #[test]
    fn hotplug_rehomes_windows_that_reappear_or_refuse_the_first_move() {
        let screens = screens();
        let editor = window(1, "Editor", 23);
        let mut chat = window(2, "Editor", 1090);
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&[editor.clone(), chat.clone()], Some(2), &screens);
        assert!(
            desks
                .follow(&screens, &[editor.clone(), chat.clone()])
                .is_empty()
        );

        let remaining = &screens[..1];
        assert!(
            desks
                .follow(remaining, std::slice::from_ref(&editor))
                .is_empty()
        );
        let first = desks.follow(remaining, &[editor.clone(), chat.clone()]);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].id, 2);
        let retry = desks.follow(remaining, &[editor.clone(), chat.clone()]);
        assert_eq!(retry, first);
        chat.frame = retry[0].frame;
        assert!(
            desks
                .follow(remaining, &[editor.clone(), chat.clone()])
                .is_empty()
        );

        assert!(
            desks
                .follow(&screens, std::slice::from_ref(&editor))
                .is_empty()
        );
        let back = desks.follow(&screens, &[editor.clone(), chat.clone()]);
        assert_eq!(back.len(), 1);
        let (x, y) = back[0].frame.centre();
        assert!(screens[1].work_area.contains(x, y));

        for _ in 1..REHOME_ATTEMPTS {
            assert_eq!(
                desks
                    .follow(&screens, &[editor.clone(), chat.clone()])
                    .len(),
                1
            );
        }
        assert!(
            desks
                .follow(&screens, &[editor.clone(), chat.clone()])
                .is_empty()
        );
        assert!(desks.pending.is_empty());
    }

    #[test]
    fn a_window_left_in_a_hidden_workspace_hands_focus_to_the_one_desk_send_would_pick() {
        let windows = [
            window(1, "Editor", 10),
            window(2, "Editor", 20),
            window(3, "Editor", 30),
            window(4, "Mail", 1100),
        ];
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(1), &screens);
        desks.observe(&windows, Some(3), &screens);
        desks.observe(&windows, Some(2), &screens);
        let mut by_bench = desks.clone();
        by_bench.assign(2, "2");
        let mut by_hand = desks.clone();
        let sent = by_hand
            .switch("desk-send", Some("2"), false, &windows, Some(2), &screens)
            .unwrap()
            .unwrap();

        assert_eq!(
            by_bench.focus_away_from_hidden(2, &windows, &screens),
            sent.focus
        );
        assert_eq!(sent.focus, Some(3));
        assert_eq!(by_bench.current(), "1", "focus never switches Workspaces");
        assert_eq!(by_bench.last["1"].first(), Some(&3));

        assert_eq!(
            by_bench.focus_away_from_hidden(3, &windows, &screens),
            None,
            "a visible window keeps focus"
        );
        assert_eq!(
            by_bench.focus_away_from_hidden(4, &windows, &screens),
            None,
            "a window on another display's selected Workspace is visible"
        );
        assert_eq!(by_bench.focus_away_from_hidden(9, &windows, &screens), None);

        let mut emptied = by_bench.clone();
        emptied.assign(1, "2");
        emptied.assign(3, "3");
        assert_eq!(
            emptied.focus_away_from_hidden(3, &windows, &screens),
            None,
            "an empty visible Workspace leaves focus where it is"
        );
    }

    #[test]
    fn desk_send_moves_the_window_without_following_it() {
        let windows = [
            window(1, "Editor", 10),
            window(2, "Editor", 20),
            window(3, "Editor", 1100),
        ];
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(2), &screens);
        desks.observe(&windows, Some(1), &screens);
        let sent = desks
            .switch("desk-send", Some("7"), false, &windows, Some(1), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(sent.focus, Some(2));
        assert_eq!(sent.moves.len(), 1);
        assert_eq!((sent.moves[0].id, sent.moves[0].frame.x), (1, 1010));
        assert_eq!(desks.members[&1], "7");
        assert_eq!(desks.current(), "1");
        let view = desks.view(&screens);
        assert_eq!(view.selected["ext"], "1");
        assert_eq!(view.displays["7"], "int");
        assert_eq!(view.members[&1], "7");
        assert!(!desks.last.contains_key("7"));
        assert!(sent.raise.is_empty());
        assert!(
            desks
                .switch("desk-send", Some("7"), false, &windows, Some(9), &screens)
                .is_err()
        );
    }

    #[test]
    fn sending_a_window_to_the_workspace_it_is_on_keeps_it_focused() {
        let windows = [window(1, "Editor", 10), window(2, "Editor", 20)];
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(2), &screens);
        desks.observe(&windows, Some(1), &screens);
        let sent = desks
            .switch("desk-send", Some("1"), false, &windows, Some(1), &screens)
            .unwrap();
        assert!(sent.is_none_or(|sent| sent.focus.is_none_or(|id| id == 1)));
        assert_eq!(desks.members[&1], "1");
        assert_eq!(desks.last["1"].first(), Some(&1));
    }

    #[test]
    fn a_renamed_workspace_keeps_its_id_for_event_commands() {
        let screens = screens();
        let config = |name: &str| {
            Config::parse(Some(&json!({"named": [
                {"id": "dev-tools", "name": name, "display": "ext"}
            ]})))
            .unwrap()
        };
        let mut desks = Desks::default();
        desks.replace_config(config("Dev tools"), &screens);
        assert_eq!(super::super::desk_config::live_id("Dev tools"), "dev-tools");

        // The editor renames the running Workspace before it reloads the saved file.
        desks.retarget("Dev tools", Some("Code"), false);
        desks.config.named[0].name = "Code".into();
        desks.replace_config(config("Code"), &screens);

        assert_eq!(super::super::desk_config::live_id("Code"), "dev-tools");
        assert_eq!(super::super::desk_config::live_name("dev-tools"), "Code");
    }

    #[test]
    fn going_back_right_after_a_restart_does_not_jump_to_the_first_workspace() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.restore_selection(&screens, &BTreeMap::new(), "3");
        assert_eq!(desks.current(), "3");

        assert_eq!(
            desks
                .switch("desk-back", None, false, &[], None, &screens)
                .err()
                .as_deref(),
            Some("There is no previous Workspace.")
        );
        assert_eq!(desks.current(), "3");
    }

    #[test]
    fn removing_the_previous_workspace_into_the_current_one_leaves_nothing_to_go_back_to() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks
            .switch("desk-switch", Some("2"), false, &[], None, &screens)
            .unwrap();
        desks
            .switch("desk-switch", Some("3"), false, &[], None, &screens)
            .unwrap();

        desks.retarget("2", Some("3"), true);

        assert_eq!(
            desks
                .switch("desk-back", None, false, &[], None, &screens)
                .err()
                .as_deref(),
            Some("There is no previous Workspace.")
        );
    }

    #[test]
    fn send_and_follow_moves_window_to_second_display_and_shifts_focus() {
        let windows = [
            window(1, "Editor", 10),
            window(2, "Browser", 20),
            window(3, "Notes", 1100),
        ];
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(2), &screens);
        desks.observe(&windows, Some(1), &screens);

        let sent = desks
            .switch(
                "desk-send-and-follow",
                Some("6"),
                false,
                &windows,
                Some(1),
                &screens,
            )
            .unwrap()
            .unwrap();
        assert_eq!(desks.members[&1], "6");
        assert_eq!(desks.current(), "6");
        assert_eq!(sent.focus, Some(1));
        assert_eq!(sent.moves.len(), 1);
        let moved = sent.moves[0];
        assert_eq!(moved.id, 1);
        assert!(screens[1].work_area.contains(moved.frame.x, moved.frame.y));
        let view = desks.view(&screens);
        assert_eq!(view.selected["ext"], "1");
        assert_eq!(view.selected["int"], "6");
        assert_eq!(view.displays["6"], "int");
    }

    #[test]
    fn describe_lists_member_apps_in_tiling_order_and_the_view_carries_layouts() {
        let screens = screens();
        let mut config = Config::legacy();
        config.named[1].layout = Some(crate::tiling::tree::Mode::Accordion);
        let mut desks = Desks {
            config,
            ..Desks::default()
        };
        for (id, desk) in [(1, "1"), (2, "1"), (3, "1"), (4, "2")] {
            desks.assign(id, desk);
        }
        let apps = [
            (3, "Mail".to_owned()),
            (1, "Safari".to_owned()),
            (4, "Notes".to_owned()),
        ];
        let mut row = json!({"name": "1"});
        desks.describe(&mut row, &screens, &apps, Some(1));
        assert_eq!(row["members"], 3);
        assert_eq!(row["apps"], json!(["Mail", "Safari", ""]));
        assert_eq!(row["centredApp"], 1);
        let mut row = json!({"name": "3"});
        desks.describe(&mut row, &screens, &[], None);
        assert_eq!(row["apps"], json!([]));
        assert!(row["centredApp"].is_null());
        let view = desks.view(&screens);
        assert_eq!(
            view.layouts,
            BTreeMap::from([("2".to_owned(), crate::tiling::tree::Mode::Accordion)])
        );
    }

    #[test]
    fn desks_remember_their_focus_order_and_raise_their_windows_under_it() {
        let windows = [
            window(1, "Edge", 10),
            window(2, "A", 20),
            window(3, "B", 30),
            window(4, "C", 1100),
        ];
        let screens = screens();
        let mut desks = Desks {
            config: Config::legacy(),
            ..Desks::default()
        };
        desks.observe(&windows, Some(3), &screens);
        desks.observe(&windows, Some(2), &screens);
        desks.assign(4, "1");
        let sent = desks
            .switch("desk-send", Some("2"), false, &windows, Some(2), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(sent.focus, Some(3));
        assert_eq!(sent.raise, [1]);
        desks.observe(&windows, Some(1), &screens);
        desks.observe(&windows, Some(3), &screens);
        desks
            .switch("desk-switch", Some("3"), false, &windows, Some(3), &screens)
            .unwrap();
        let back = desks
            .switch("desk-switch", Some("1"), false, &windows, None, &screens)
            .unwrap()
            .unwrap();
        assert_eq!(back.raise, [1]);
        assert_eq!(back.focus, Some(3));
        assert_eq!(desks.last["1"], [3, 1]);
    }

    #[test]
    fn desk_displays_match_a_unique_part_of_a_display_name() {
        let screens = crate::tiling::screens(&json!([
            {"id":"a","name":"HISENSE","primary":true,
             "workArea":{"x":0,"y":0,"width":1000,"height":800}},
            {"id":"b","name":"DELL U2720Q","primary":false,
             "workArea":{"x":1000,"y":0,"width":800,"height":500}},
            {"id":"c","name":"DELL P2419H","primary":false,
             "workArea":{"x":1800,"y":0,"width":800,"height":500}},
            {"id":"d","name":"Hisense 55","primary":false,
             "workArea":{"x":2600,"y":0,"width":800,"height":500}}
        ]));
        let display = |name: &str| {
            Named {
                id: String::new(),
                name: "1".into(),
                label: None,
                only_when_connected: false,
                displays: name.into(),
                color: None,
                layout: None,
                zone_layout: None,
                display_layouts: Default::default(),
                enter: Vec::new(),
                leave: Vec::new(),
            }
            .screen(&screens)
            .map(|s| s.id.clone())
        };
        assert_eq!(display("u2720").as_deref(), Some("b"));
        assert_eq!(display("hisense").as_deref(), Some("a"));
        assert_eq!(display("55").as_deref(), Some("d"));
        assert_eq!(display("dell").as_deref(), Some("a"));
        assert_eq!(display("").as_deref(), Some("a"));
    }

    #[test]
    fn workspace_names_follow_the_display_but_do_not_choose_between_duplicate_labels() {
        let displays = |id: &str, twin: bool| {
            let mut entries = vec![
                json!({"id":"main","name":"Laptop","primary":true,
                    "workArea":{"x":0,"y":0,"width":1000,"height":800}}),
                json!({"id":id,"name":"Écran","primary":false,
                    "workArea":{"x":1000,"y":0,"width":800,"height":500}}),
            ];
            if twin {
                entries.push(json!({"id":"twin","name":"éCRAN","primary":false,
                    "workArea":{"x":1800,"y":0,"width":800,"height":500}}));
            }
            crate::tiling::screens(&json!(entries))
        };
        let config = Config::parse(Some(&json!({"named":[
            {"name":"Code","display":"Écran"}, {"name":"Mail","display":"old"}
        ]})))
        .unwrap();
        let screen = |index: usize, screens: &[Screen]| {
            config.named[index].screen(screens).map(|s| s.id.clone())
        };
        assert_eq!(screen(0, &displays("old", false)).as_deref(), Some("old"));
        assert_eq!(screen(0, &displays("new", false)).as_deref(), Some("new"));
        assert_eq!(screen(0, &displays("old", true)).as_deref(), Some("main"));
        assert_eq!(screen(1, &displays("old", true)).as_deref(), Some("old"));
    }

    #[test]
    fn unplug_and_replug_keep_membership_and_the_fallback_display_s_desk() {
        let config = Config::parse(Some(&json!({"named":[
            {"name":"Chat","display":"int"},{"name":"Code","display":"ext"}],"overlay":""})))
        .unwrap();
        let mut desks = Desks {
            config,
            ..Default::default()
        };
        let screens = screens();
        let windows = [window(1, "Editor", 23), window(2, "Editor", 1090)];
        desks.observe(&windows, None, &screens);
        desks.follow(&screens, &windows);
        assert_eq!(desks.view(&screens).selected["ext"], "Code");

        let remaining = &screens[..1];
        desks.reconcile_selection(remaining);
        let view = desks.view(remaining);
        assert_eq!(view.displays["Chat"], "ext");
        assert_eq!(view.selected["ext"], "Code");
        desks.follow(remaining, &windows);

        desks.reconcile_selection(&screens);
        let view = desks.view(&screens);
        assert_eq!(view.selected["ext"], "Code");
        assert_eq!(view.selected["int"], "Chat");
        assert_eq!(view.members[&1], "Code");
        assert_eq!(view.members[&2], "Chat");

        desks.assign(1, "Chat");
        desks.assign(2, "Absent");
        assert_eq!(desks.members[&1], "Chat");
        assert_eq!(desks.members[&2], "Chat");
    }

    #[test]
    fn editing_the_order_or_name_keeps_members_and_selection_on_the_same_screen() {
        let config = Config::parse(Some(&json!({"named":[
            {"name":"Code", "display":"ext"},
            {"name":"Chat", "display":"ext"},
            {"name":"Mail", "display":"int"}
        ]})))
        .unwrap();
        let mut desks = Desks {
            config,
            ..Desks::default()
        };
        let screens = screens();
        desks.assign(54, "Code");
        desks.remember("Code", 54);
        desks.remember_selection(&screens);
        desks.config.named.swap(0, 1);
        assert_eq!(desks.view(&screens).selected["ext"], "Code");
        desks.retarget("Code", Some("Review"), false);
        desks.config.named[1].name = "Review".into();
        assert_eq!(desks.focus().0, "Review");
        assert_eq!(desks.view(&screens).members[&54], "Review");
        assert_eq!(desks.view(&screens).selected["ext"], "Review");
        assert_eq!(desks.last["Review"], [54]);
        desks.retarget("Review", Some("Mail"), true);
        desks.config.named.remove(1);
        assert_eq!(desks.view(&screens).members[&54], "Mail");
        assert!(desks.pending.contains_key(&54));
    }

    #[test]
    fn ordered_named_desks_wrap_and_invalid_settings_are_reported() {
        let mut desks = Desks {config: Config::parse(Some(&json!({"named":[{"name":"Edit","display":"ext"},{"name":"Chat","display":"int"}],"overlay":""}))).unwrap(),..Default::default()};
        for (command, name) in [
            ("desk-previous", "Chat"),
            ("desk-next", "Edit"),
            ("desk-back", "Chat"),
        ] {
            let switched = desks
                .switch(command, None, false, &[], None, &screens())
                .unwrap()
                .unwrap();
            assert_eq!(desks.current(), name);
            assert_eq!(switched.focus, None);
        }
        assert!(
            desks
                .switch(
                    "desk-send-and-follow",
                    Some("Chat"),
                    false,
                    &[],
                    None,
                    &screens()
                )
                .is_err()
        );
        assert!(
            desks
                .switch("desk-switch", Some("Absent"), false, &[], None, &screens())
                .is_err()
        );
        assert!(
            desks
                .switch("desk-back", None, true, &[], None, &screens())
                .is_err()
        );
        for invalid in [
            json!({"named":[{"name":" " }]}),
            json!({"named":[{"name":"Edit"},{"name":"Edit"}]}),
        ] {
            assert!(Config::parse(Some(&invalid)).is_err());
        }
        assert!(Config::parse(Some(&json!({"named":[{"name":"Edit"},{"name":"edit"}]}))).is_ok());
    }

    #[test]
    fn no_wrap_stops_at_ordered_ends_without_touching_history_or_selection() {
        let screens = screens();
        let config = Config::parse(Some(&json!({
            "named": [
                {"name": "Zeta", "display": "ext"},
                {"name": "Alpha", "display": "ext"},
                {"name": "Notes", "display": "int"}
            ],
            "overlay": ""
        })))
        .unwrap();
        let windows = [window(1, "Editor", 10), window(2, "Notes", 1020)];
        let mut desks = Desks {
            config,
            ..Default::default()
        };
        desks.observe(&windows, Some(1), &screens);
        desks
            .switch("desk-next", None, true, &windows, Some(1), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(desks.current(), "Alpha");
        desks
            .switch("desk-previous", None, true, &windows, Some(1), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(desks.current(), "Zeta");
        assert_eq!(desks.previous, "Alpha");
        let before = desks.snapshot(&screens);
        assert!(
            desks
                .switch("desk-previous", None, true, &windows, Some(1), &screens)
                .unwrap()
                .is_none()
        );
        assert_eq!(desks.current(), "Zeta");
        assert_eq!(desks.previous, "Alpha");
        assert_eq!(desks.snapshot(&screens), before);

        desks
            .switch("desk-next", None, true, &windows, Some(1), &screens)
            .unwrap()
            .unwrap();
        desks
            .switch("desk-next", None, true, &windows, Some(1), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(desks.current(), "Notes");
        assert_eq!(desks.previous, "Alpha");
        assert_eq!(desks.view(&screens).selected["ext"], "Alpha");
        assert_eq!(desks.view(&screens).selected["int"], "Notes");
        let at_end = desks.snapshot(&screens);
        assert!(
            desks
                .switch("desk-next", None, true, &windows, Some(2), &screens)
                .unwrap()
                .is_none()
        );
        assert_eq!(desks.current(), "Notes");
        assert_eq!(desks.previous, "Alpha");
        assert_eq!(desks.view(&screens).selected["ext"], "Alpha");
        assert_eq!(desks.view(&screens).selected["int"], "Notes");
        assert_eq!(desks.snapshot(&screens), at_end);

        desks
            .switch("desk-next", None, false, &windows, Some(2), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(desks.current(), "Zeta");
        assert_eq!(desks.previous, "Notes");
        desks
            .switch("desk-previous", None, false, &windows, Some(1), &screens)
            .unwrap()
            .unwrap();
        assert_eq!(desks.current(), "Notes");
        assert_eq!(desks.previous, "Zeta");
    }

    #[test]
    fn no_wrap_handles_single_and_empty_workspaces() {
        let screens = screens();
        let mut single = Desks {
            config: Config::parse(Some(
                &json!({"named": [{"name": "Solo", "display": "ext"}]}),
            ))
            .unwrap(),
            ..Default::default()
        };
        assert!(
            single
                .switch("desk-previous", None, true, &[], None, &screens)
                .unwrap()
                .is_none()
        );
        assert!(
            single
                .switch("desk-next", None, true, &[], None, &screens)
                .unwrap()
                .is_none()
        );
        assert_eq!(single.current(), "Solo");
        assert_eq!(single.previous, "");

        let mut empty = Desks {
            config: Config {
                named: Vec::new(),
                overlay: String::new(),
            },
            ..Default::default()
        };
        empty.observe(&[window(1, "Editor", 10)], Some(1), &screens);
        empty.reconcile_selection(&screens);
        for (command, no_wrap) in [
            ("desk-previous", true),
            ("desk-next", true),
            ("desk-previous", false),
            ("desk-next", false),
        ] {
            assert!(
                empty
                    .switch(command, None, no_wrap, &[], None, &screens)
                    .unwrap()
                    .is_none(),
                "{command} {no_wrap}"
            );
        }
        assert_eq!(empty.current(), "");
    }

    #[test]
    fn sending_to_the_next_workspace_follows_and_stops_at_the_last_one() {
        let screens = screens();
        let mut desks = Desks {
            config: Config::parse(Some(&json!({"named": [{"name": "1"}, {"name": "2"}]}))).unwrap(),
            ..Default::default()
        };
        let windows = [window(1, "Editor", 10)];
        desks.observe_with_mode(&windows, Some(1), &screens, true, &BTreeSet::new());
        desks
            .switch(
                "desk-send-and-follow",
                Some("1"),
                false,
                &windows,
                Some(1),
                &screens,
            )
            .unwrap();
        desks
            .switch("desk-send-next", None, true, &windows, Some(1), &screens)
            .unwrap();
        assert_eq!(desks.focus().0, "2");
        assert_eq!(desks.view(&screens).members[&1], "2");
        desks
            .switch("desk-send-next", None, true, &windows, Some(1), &screens)
            .unwrap();
        assert_eq!(desks.focus().0, "2");
        desks
            .switch(
                "desk-send-previous",
                None,
                true,
                &windows,
                Some(1),
                &screens,
            )
            .unwrap();
        assert_eq!(desks.view(&screens).members[&1], "1");
    }
}
