use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use super::actions::{Action, Direction};
use super::main_stack::{self, MainArea};
use super::scrolling::Peek;
use super::tree::{Container, Mode, Orientation, Rect, WindowId};
use super::zones::Assignments;
use super::{Engine, FloatSlot, Move, Screen, Tiler, TilingConfig};

pub(crate) const STEPS: usize = 50;
const JOIN_WITHIN: Duration = Duration::from_secs(1);
pub(crate) const NOTHING_TO_UNDO: &str = "Nothing to undo on this Workspace.";
pub(crate) const NOTHING_TO_REDO: &str = "Nothing to redo on this Workspace.";
pub(crate) const RESIZE_BY_HAND: &str = "Resize by hand";

#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    tree: Option<Container>,
    mode: Option<Mode>,
    layout: Option<Mode>,
    main_area: Option<MainArea>,
    main_shape: Option<main_stack::Shape>,
    zones: Option<Assignments>,
    fullscreen: Option<WindowId>,
    floats: BTreeMap<WindowId, bool>,
    floating_frames: BTreeMap<WindowId, Rect>,
    peek: Option<Peek>,
}

impl Snapshot {
    fn same_layout(&self, other: &Self) -> bool {
        self.tree == other.tree
            && self.mode == other.mode
            && self.main_area == other.main_area
            && self.zones == other.zones
            && self.fullscreen == other.fullscreen
            && self.floats == other.floats
            && self.peek == other.peek
    }

    fn holds(&self, id: WindowId) -> bool {
        self.floating_frames.contains_key(&id)
            || self.tree.as_ref().is_some_and(|tree| tree.holds(id))
    }

    fn keep_latest_frames(&mut self, latest: &BTreeMap<WindowId, Rect>) {
        for (id, frame) in &mut self.floating_frames {
            if let Some(latest) = latest.get(id) {
                *frame = *latest;
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Step {
    name: String,
    before: Snapshot,
    after: Snapshot,
    joins: Option<(Action, WindowId)>,
    at: Instant,
    crossing: Option<Crossing>,
}

#[derive(Clone, Debug)]
pub(super) struct Crossing {
    pub(super) window: WindowId,
    pub(super) home: String,
    pub(super) slot: Option<FloatSlot>,
}

enum Return {
    Home(Crossing),
    Hidden,
    Gone,
}

#[derive(Debug, Default)]
struct Steps {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    workspaces: BTreeMap<String, Steps>,
    bench: Option<BenchRun>,
    drag: Option<Drag>,
    /// Every Workspace as it was when the dragged window was picked up.
    pickup: Option<BTreeMap<String, Snapshot>>,
    /// Each Workspace as it was before a tile's edge, dragged by hand,
    /// resized it in this pass.
    resized: BTreeMap<String, Snapshot>,
    floating_again: BTreeMap<WindowId, Rect>,
    crossed: BTreeMap<WindowId, String>,
}

#[derive(Debug)]
struct Drag {
    name: String,
    window: WindowId,
    before: BTreeMap<String, Snapshot>,
}

#[derive(Debug)]
struct BenchRun {
    name: String,
    run: u32,
    before: BTreeMap<String, Snapshot>,
    finished: bool,
}

/// A Workspace's steps by name, the next one to take first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StepNames {
    pub undo_steps: Vec<String>,
    pub redo_steps: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Undo,
    Redo,
}

impl Way {
    fn back(self) -> Self {
        match self {
            Self::Undo => Self::Redo,
            Self::Redo => Self::Undo,
        }
    }
}

impl History {
    pub(crate) fn record(
        &mut self,
        key: &str,
        name: String,
        before: Snapshot,
        after: Snapshot,
        joins: Option<(Action, WindowId)>,
        at: Instant,
    ) {
        if before.same_layout(&after) {
            return;
        }
        let steps = self.workspaces.entry(key.to_owned()).or_default();
        steps.redo.clear();
        if let Some(joins) = joins
            && let Some(last) = steps.undo.back_mut()
            && last.joins == Some(joins)
            && at.saturating_duration_since(last.at) < JOIN_WITHIN
        {
            last.after = after;
            last.at = at;
            return;
        }
        self.keep(
            key,
            Way::Undo,
            Step {
                name,
                before,
                after,
                joins,
                at,
                crossing: None,
            },
        );
    }

    pub(super) fn record_crossing(&mut self, key: &str, name: String, crossing: Crossing) {
        if self.bench.is_some() {
            return;
        }
        for key in [key, &crossing.home] {
            if let Some(steps) = self.workspaces.get_mut(key) {
                steps.redo.clear();
            }
        }
        self.keep(
            key,
            Way::Undo,
            Step {
                name,
                before: Snapshot::default(),
                after: Snapshot::default(),
                joins: None,
                at: Instant::now(),
                crossing: Some(crossing),
            },
        );
    }

    fn keep(&mut self, key: &str, way: Way, step: Step) {
        let steps = self.workspaces.entry(key.to_owned()).or_default();
        match way {
            Way::Undo => {
                if steps.undo.len() == STEPS {
                    steps.undo.pop_front();
                }
                steps.undo.push_back(step);
            }
            Way::Redo => steps.redo.push(step),
        }
    }

    fn clear_redo(&mut self, key: &str) {
        if let Some(steps) = self.workspaces.get_mut(key) {
            steps.redo.clear();
        }
    }

    fn take(&mut self, key: &str, way: Way) -> Option<Step> {
        let steps = self.workspaces.get_mut(key)?;
        match way {
            Way::Undo => steps.undo.pop_back(),
            Way::Redo => steps.redo.pop(),
        }
    }

    fn put_back(&mut self, key: &str, way: Way, mut step: Step, now: Snapshot) {
        step.joins = None;
        match way {
            Way::Undo => step.after = now,
            Way::Redo => step.before = now,
        }
        self.keep(key, way.back(), step);
    }

    /// The Workspace's undo and redo steps by name, the next one to take first.
    pub(crate) fn names(&self, key: &str) -> StepNames {
        self.workspaces
            .get(key)
            .map(|steps| StepNames {
                undo_steps: steps
                    .undo
                    .iter()
                    .rev()
                    .map(|step| step.name.clone())
                    .collect(),
                redo_steps: steps
                    .redo
                    .iter()
                    .rev()
                    .map(|step| step.name.clone())
                    .collect(),
            })
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn dragging(&self) -> bool {
        self.pickup.is_some() || self.drag.is_some()
    }

    #[cfg(test)]
    pub(crate) fn counts(&self, key: &str) -> (usize, usize) {
        self.workspaces
            .get(key)
            .map_or((0, 0), |steps| (steps.undo.len(), steps.redo.len()))
    }

    pub(crate) fn rename(&mut self, old: &str, new: &str) {
        super::rename_key(&mut self.workspaces, old, new);
        super::rename_values(
            self.workspaces
                .values_mut()
                .flat_map(|steps| steps.undo.iter_mut().chain(&mut steps.redo))
                .filter_map(|step| step.crossing.as_mut())
                .map(|crossing| &mut crossing.home),
            old,
            new,
        );
    }

    pub(crate) fn forget(&mut self, key: &str) {
        self.workspaces.remove(key);
    }

    pub(super) fn take_floating_frame(&mut self, id: WindowId) -> Option<Rect> {
        self.floating_again.remove(&id)
    }

    pub(super) fn keep_floating_frames_of(&mut self, parked: &BTreeSet<WindowId>) {
        self.floating_again.retain(|id, _| parked.contains(id));
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.workspaces.keys().map(String::as_str)
    }
}

pub(crate) fn records(action: Action) -> bool {
    !matches!(
        action,
        Action::Focus(_)
            | Action::Next
            | Action::Previous
            | Action::CloseWindow
            | Action::CloseOthers
            | Action::Reload
            | Action::Service
            | Action::BarFocus
            | Action::BarPanel(_)
            | Action::ChooseLayout
            | Action::ToggleDisplayAwake
            | Action::ToggleNimble
            | Action::FocusDisplay(_)
            | Action::ShowKeys
            | Action::TogglePointerFocus(_)
            | Action::RuleFromWindow
            | Action::Undo(_)
            | Action::Redo(_)
            | Action::Snap(_)
    )
}

fn direction(direction: Direction) -> &'static str {
    match direction {
        Direction::Left => "left",
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::Right => "right",
    }
}

pub(crate) fn step_name(action: Action) -> String {
    use super::actions::{Column, Toward};
    let toward = |toward: Toward| match toward {
        Toward::Previous => "previous display",
        Toward::Next => "next display",
        Toward::Left => "display left",
        Toward::Right => "display right",
        Toward::Up => "display up",
        Toward::Down => "display down",
    };
    match action {
        Action::Move(way) => format!("Move {}", direction(way)),
        Action::Join(way) => format!("Join {}", direction(way)),
        Action::Grow => "Grow".into(),
        Action::Shrink => "Shrink".into(),
        Action::Balance => "Even out sizes".into(),
        Action::Flatten => "Flatten the layout".into(),
        Action::RotateSplit => "Rotate split".into(),
        Action::MakeMain => "Make main".into(),
        Action::MoreInMain => "More in main".into(),
        Action::FewerInMain => "Fewer in main".into(),
        Action::Layout => "Tiles or Accordion".into(),
        Action::Float => "Float or tile".into(),
        Action::Fullscreen => "Fill the display".into(),
        Action::CycleLayout => "Cycle Workspace layout".into(),
        Action::SetLayout(mode) => mode_title(mode).into(),
        Action::SendToDisplay(way) => format!("Send to {}", toward(way)),
        Action::Column(Column::TakeIn) => "Take into column".into(),
        Action::Column(Column::TakeOut) => "Take out of column".into(),
        Action::Column(Column::CycleWidth) => "Cycle widths".into(),
        Action::Column(Column::Maximise) => "Maximise column".into(),
        Action::Column(Column::Centre) => "Centre column".into(),
        _ => "Layout change".into(),
    }
}

pub(crate) fn mode_title(mode: Mode) -> &'static str {
    match mode {
        Mode::Tiles => "Tiles",
        Mode::Split => "Split",
        Mode::MainAndStack => "Main and stack",
        Mode::Accordion => "Accordion",
        Mode::Scrolling => "Scrolling",
        Mode::Zones => "Zones",
        Mode::Float => "Float",
    }
}

pub(super) fn drop_name(
    gesture: &super::placement::Gesture,
    hit: Option<super::dropzone::Hit>,
) -> Option<&'static str> {
    Some(match (gesture, hit) {
        (super::placement::Gesture::Cancel, _) => return None,
        (super::placement::Gesture::Place(_), _) => "Drop in zone",
        (_, Some(hit)) if hit.zone == super::dropzone::Zone::Swap => "Swap windows",
        (_, _) => "Insert window",
    })
}

pub(crate) fn joins(action: Action) -> bool {
    matches!(action, Action::Grow | Action::Shrink)
}

impl Engine {
    pub(crate) fn snapshot(&self, key: &str, screens: &[Screen]) -> Snapshot {
        let floats = self
            .float_overrides
            .iter()
            .filter(|(id, _)| self.history_key(**id, screens).as_deref() == Some(key))
            .map(|(id, floats)| (*id, *floats))
            .collect();
        let floating_frames = self
            .windows
            .iter()
            .filter_map(|(&id, tracked)| {
                let returning = self.history.floating_again.get(&id);
                let frame = returning.or_else(|| {
                    tracked
                        .tree
                        .is_none()
                        .then(|| self.floating_frames.get(&id))
                        .flatten()
                })?;
                (self.history_key(id, screens).as_deref() == Some(key)).then_some((id, *frame))
            })
            .collect();
        Snapshot {
            tree: self
                .trees
                .get(key)
                .filter(|tree| tree.mode != Mode::Float)
                .cloned(),
            mode: self.workspace_modes.get(key).copied(),
            layout: self.tree_layouts.get(key).copied(),
            main_area: self.main_areas.get(key).copied(),
            main_shape: self.main_shapes.get(key).cloned(),
            zones: self.zone_assignments.get(key).cloned(),
            fullscreen: self.fullscreen.get(key).copied(),
            floats,
            floating_frames,
            peek: self.strips.peeks.get(key).copied(),
        }
    }

    fn snapshots(&self, screens: &[Screen]) -> BTreeMap<String, Snapshot> {
        self.workspace_keys()
            .into_iter()
            .map(|key| {
                let snapshot = self.snapshot(&key, screens);
                (key, snapshot)
            })
            .collect()
    }

    fn record_all(
        &mut self,
        name: &str,
        mut before: BTreeMap<String, Snapshot>,
        screens: &[Screen],
    ) {
        let now = Instant::now();
        for key in self.workspace_keys() {
            let after = self.snapshot(&key, screens);
            let before = before.remove(&key).unwrap_or_default();
            self.history
                .record(&key, name.to_owned(), before, after, None, now);
        }
    }

    fn workspace_keys(&self) -> BTreeSet<String> {
        self.trees
            .keys()
            .chain(self.workspace_modes.keys())
            .chain(self.desks.displays.keys())
            .cloned()
            .collect()
    }

    pub(crate) fn history_key(&self, id: WindowId, screens: &[Screen]) -> Option<String> {
        let tracked = self.windows.get(&id)?;
        if let Some(tree) = &tracked.tree {
            return Some(tree.to_string());
        }
        let display = super::display_of(screens, tracked.last).map(|screen| screen.id.as_str());
        let here = display.or_else(|| screens.first().map(|screen| screen.id.as_str()))?;
        Some(self.desks.tree_for(tracked.member.as_deref(), here))
    }

    fn restore_snapshot(&mut self, key: &str, snapshot: Snapshot, screens: &[Screen]) {
        let live: BTreeSet<WindowId> = self
            .trees
            .get(key)
            .map(Container::windows)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let floating_here: BTreeSet<WindowId> = self
            .windows
            .iter()
            .filter(|(id, tracked)| {
                tracked
                    .tree
                    .as_deref()
                    .is_none_or(|tree| tree == key && !live.contains(id))
            })
            .map(|(id, _)| *id)
            .filter(|id| self.history_key(*id, screens).as_deref() == Some(key))
            .collect();
        let orientation = self
            .trees
            .get(key)
            .and_then(|tree| tree.orientation)
            .unwrap_or(Orientation::Horizontal);
        let ruled: Vec<WindowId> = live
            .iter()
            .copied()
            .filter(|id| {
                self.float_overrides.get(id) == Some(&false)
                    && !snapshot.floats.contains_key(id)
                    && snapshot.holds(*id)
            })
            .collect();
        let mut floats = snapshot.floats;
        floats.retain(|id, _| self.history_key(*id, screens).as_deref() == Some(key));
        for id in &ruled {
            self.float_overrides.remove(id);
            self.recheck_rules = true;
        }
        let mode = snapshot.mode.or_else(|| {
            let config = self.config.as_ref()?;
            Some(self.layout_for(screens, config, key))
        });
        if snapshot.tree.is_none()
            && let (Some(tree), Some(mode)) = (self.trees.get_mut(key), mode)
        {
            tree.mode = mode;
        }
        if let Some(mut tree) = snapshot.tree {
            let kept: Vec<WindowId> = tree.windows();
            for id in &kept {
                let tiled_now = live.contains(id);
                let back_from_float = floating_here.contains(id) && floats.get(id) != Some(&true);
                if !tiled_now && !back_from_float {
                    tree.remove(*id, orientation);
                }
            }
            let mut arrived = Vec::new();
            for id in &live {
                if floats.get(id) == Some(&true) || ruled.contains(id) {
                    if let Some(slot) = self.float_slot(key, *id) {
                        self.float_slots.insert(*id, slot);
                    }
                    tree.remove(*id, orientation);
                } else if !tree.holds(*id) {
                    arrived.push(*id);
                }
            }
            if tree.mode == Mode::MainAndStack && !arrived.is_empty() {
                let mut order = main_stack::order(&tree, snapshot.main_shape.as_ref());
                let count = snapshot.main_area.unwrap_or_default().count;
                let new_window = self
                    .config
                    .as_ref()
                    .map(|config| config.main_and_stack.new_window)
                    .unwrap_or_default();
                main_stack::join(&mut order, &arrived, count, new_window);
                tree = Container {
                    mode: Mode::MainAndStack,
                    ..Container::default()
                };
                tree.insert_all(&order);
            } else {
                for id in arrived {
                    tree.insert(id);
                }
            }
            for id in tree.windows() {
                if floating_here.contains(&id) {
                    self.float_overrides.remove(&id);
                    self.float_slots.remove(&id);
                    self.recheck_rules = true;
                    if let Some(tracked) = self.windows.get_mut(&id) {
                        tracked.tree = Some(key.into());
                    }
                }
            }
            if tree.children.is_empty() && live.is_empty() {
                self.trees.remove(key);
            } else {
                self.trees.insert(key.to_owned(), tree);
                match snapshot.layout {
                    Some(layout) => self.tree_layouts.insert(key.to_owned(), layout),
                    None => self.tree_layouts.remove(key),
                };
            }
        }
        let tiled = self
            .trees
            .get(key)
            .filter(|tree| tree.mode != Mode::Float)
            .map(Container::windows)
            .unwrap_or_default();
        for id in live.into_iter().chain(floating_here) {
            let stays_tiled =
                tiled.contains(&id) && floats.get(&id) != Some(&true) && !ruled.contains(&id);
            if stays_tiled {
                self.history.floating_again.remove(&id);
            } else if self
                .windows
                .get(&id)
                .is_some_and(|tracked| tracked.tree.is_some())
                && let Some(frame) = snapshot.floating_frames.get(&id)
            {
                self.history.floating_again.entry(id).or_insert(*frame);
            }
        }
        for (id, floats) in floats {
            self.float_overrides.insert(id, floats);
        }
        match snapshot.mode {
            Some(mode) => {
                self.workspace_modes.insert(key.to_owned(), mode);
            }
            None => {
                self.workspace_modes.remove(key);
            }
        }
        match snapshot.main_area {
            Some(area) => {
                self.main_areas.insert(key.to_owned(), area);
            }
            None => {
                self.main_areas.remove(key);
            }
        }
        match snapshot.main_shape {
            Some(shape) => {
                self.main_shapes.insert(key.to_owned(), shape);
            }
            None => {
                self.main_shapes.remove(key);
            }
        }
        match snapshot.zones {
            Some(mut zones) => {
                zones.retain(|id, _| self.windows.contains_key(id));
                self.zone_assignments.insert(key.to_owned(), zones);
            }
            None => {
                self.zone_assignments.remove(key);
            }
        }
        match snapshot
            .fullscreen
            .filter(|id| self.trees.get(key).is_some_and(|tree| tree.holds(*id)))
        {
            Some(id) => {
                self.fullscreen.insert(key.to_owned(), id);
            }
            None => {
                self.fullscreen.remove(key);
            }
        }
        match snapshot.peek {
            Some(peek) => {
                self.strips.peeks.insert(key.to_owned(), peek);
            }
            None => {
                self.strips.peeks.remove(key);
            }
        }
        if let Some(tree) = self.trees.get(key) {
            for id in tree.windows() {
                if let Some(tracked) = self.windows.get_mut(&id) {
                    tracked.unsettle();
                }
            }
        }
        self.areas.remove(key);
        self.zone_placement_changed = true;
    }

    pub(super) fn floating_place(
        &self,
        frame: Rect,
        member: Option<&str>,
        here: &str,
        screens: &[Screen],
    ) -> Rect {
        let home = self.desks.display(self.desks.tree_key(member, here));
        if super::display_of(screens, frame).is_some_and(|screen| screen.id == home) {
            return frame;
        }
        screens
            .iter()
            .find(|screen| screen.id == home)
            .map_or(frame, |screen| super::fit_frame(frame, screen, screens))
    }

    /// Keeps every Workspace as it is when a window is first picked up, so
    /// the drop's step starts from before the drag.
    pub(super) fn pick_up(&mut self, screens: &[Screen]) {
        if self.history.pickup.is_none() {
            self.history.pickup = Some(self.snapshots(screens));
        }
    }

    pub(super) fn forget_drag(&mut self) {
        self.history.pickup = None;
        self.history.drag = None;
    }

    /// Names the drop's step and keeps every Workspace as it was before the
    /// drag; [`Self::end_drop`] records it once the drop is placed.
    pub(super) fn begin_drop(&mut self, screens: &[Screen]) {
        let pickup = self.history.pickup.take();
        let Some((name, window)) = self
            .dropped
            .as_ref()
            .and_then(|drop| Some((drop_name(&drop.gesture, drop.hit)?, drop.id)))
        else {
            return;
        };
        let before = pickup.unwrap_or_else(|| self.snapshots(screens));
        self.history.drag = Some(Drag {
            name: name.to_owned(),
            window,
            before,
        });
    }

    pub(super) fn end_drop(&mut self, screens: &[Screen]) {
        if self.dropped.is_none()
            && let Some(drag) = self.history.drag.take()
        {
            let home = self.history_key(drag.window, screens);
            let left = drag
                .before
                .iter()
                .find(|(key, before)| before.holds(drag.window) && home.as_ref() != Some(key))
                .map(|(key, _)| key);
            if let Some(left) = left {
                for key in [Some(left), home.as_ref()].into_iter().flatten() {
                    self.history.clear_redo(key);
                }
            } else {
                self.record_all(&drag.name, drag.before, screens);
            }
        }
    }

    /// Takes up to `count` steps and names them for the notice, such as
    /// "Undid Move left" or "Undid 3 steps back to Swap windows".
    pub(crate) fn step_many(
        &mut self,
        key: &str,
        way: Way,
        count: u8,
        screens: &[Screen],
    ) -> Result<String, String> {
        let first = self.step_back(key, way, screens)?;
        let mut taken = 1;
        let mut last = first.clone();
        while taken < count {
            let Ok(name) = self.step_back(key, way, screens) else {
                break;
            };
            last = name;
            taken += 1;
        }
        Ok(match (way, taken) {
            (Way::Undo, 1) => format!("Undid {first}"),
            (Way::Redo, 1) => format!("Redid {first}"),
            (Way::Undo, _) => format!("Undid {taken} steps back to {last}"),
            (Way::Redo, _) => format!("Redid {taken} steps up to {last}"),
        })
    }

    /// Keeps the Workspace as it is before a hand resize changes it, once per
    /// pass.
    pub(super) fn note_hand_resize(&mut self, key: &str, screens: &[Screen]) {
        if !self.history.resized.contains_key(key) {
            let before = self.snapshot(key, screens);
            self.history.resized.insert(key.to_owned(), before);
        }
    }

    pub(super) fn record_hand_resizes(&mut self, screens: &[Screen]) {
        if self.history.resized.is_empty() {
            return;
        }
        let now = Instant::now();
        for (key, before) in std::mem::take(&mut self.history.resized) {
            let after = self.snapshot(&key, screens);
            self.history
                .record(&key, RESIZE_BY_HAND.into(), before, after, None, now);
        }
    }

    pub(crate) fn step_back(
        &mut self,
        key: &str,
        way: Way,
        screens: &[Screen],
    ) -> Result<String, String> {
        let step = loop {
            let mut step = self.history.take(key, way).ok_or(match way {
                Way::Undo => NOTHING_TO_UNDO,
                Way::Redo => NOTHING_TO_REDO,
            })?;
            let Some(crossing) = &step.crossing else {
                break step;
            };
            let home = crossing.home.clone();
            match self.cross_back(key, crossing, screens) {
                Return::Home(back) => {
                    let name = step.name.clone();
                    step.crossing = Some(back);
                    self.history.keep(&home, way.back(), step);
                    return Ok(name);
                }
                Return::Hidden => {
                    self.history.keep(key, way, step);
                    return Err(format!("Show {home} first: the window goes back there."));
                }
                Return::Gone => {}
            }
        };
        let now = self.snapshot(key, screens);
        let target = match way {
            Way::Undo => step.before.clone(),
            Way::Redo => step.after.clone(),
        };
        self.restore_snapshot(key, target, screens);
        let name = step.name.clone();
        self.history.put_back(key, way, step, now);
        Ok(name)
    }

    fn cross_back(&mut self, key: &str, crossing: &Crossing, screens: &[Screen]) -> Return {
        let (id, home) = (crossing.window, crossing.home.as_str());
        let display = self.desks.display(home);
        if self.history_key(id, screens).as_deref() != Some(key)
            || !screens.iter().any(|screen| screen.id == display)
            || (!self.desks.is_desk(home) && self.desks.selected.contains_key(display))
        {
            return Return::Gone;
        }
        if !self.desks.shown(home) {
            return Return::Hidden;
        }
        let Some(config) = self.config.take() else {
            return Return::Gone;
        };
        let back = Crossing {
            window: id,
            home: key.to_owned(),
            slot: self.float_slot(key, id),
        };
        self.leave(screens, id, key);
        let placed = crossing.slot.as_ref().is_some_and(|slot| {
            self.trees
                .get_mut(home)
                .is_some_and(|tree| slot.put_back(tree, id, self.main_shapes.get(home)))
        });
        if !placed {
            self.join_window(screens, &config, home, id);
        }
        self.config = Some(config);
        self.transfer(id, home);
        if self.focus == Some(id) {
            self.tree_focus.insert(home.to_owned(), id);
            if self.scrolls(home) {
                self.centre(home, id);
            }
        }
        self.areas.remove(key);
        self.areas.remove(home);
        self.history.crossed.insert(id, home.to_owned());
        Return::Home(back)
    }
}

impl Tiler {
    pub(crate) fn step_history(
        &mut self,
        way: Way,
        count: u8,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<(), String> {
        if screens.is_empty() {
            return Err("No displays available.".into());
        }
        self.check_returned()?;
        let stepped_onto = self.key_display().map(str::to_owned);
        self.settled_until = None;
        let observed = self.desktop.windows()?;
        let observed = self.logical_windows(observed)?;
        let focused = self.desktop.focused().ok();
        self.engine.focus = focused;
        self.apply_action_layout(screens, &observed, config);
        let key = stepped_onto
            .as_deref()
            .map(|display| self.engine.desks.tree_for(None, display))
            .or_else(|| focused.and_then(|id| self.engine.history_key(id, screens)))
            .or_else(|| {
                let display = self
                    .engine
                    .focus_display
                    .clone()
                    .or_else(|| Some(screens[0].id.clone()))?;
                Some(self.engine.desks.tree_for(None, &display))
            })
            .ok_or("Focus a window first.")?;
        self.step_key(&key, way, count, screens, observed, config)?;
        if let Some(id) = focused.filter(|_| stepped_onto.is_none()) {
            let _ = self.desktop.focus(id);
        }
        Ok(())
    }

    /// The Workspace's undo and redo steps by name, the next one first.
    pub(crate) fn step_names(&self, key: &str) -> StepNames {
        self.engine.history.names(key)
    }

    fn step_key(
        &mut self,
        key: &str,
        way: Way,
        count: u8,
        screens: &[Screen],
        mut observed: Vec<super::Observed>,
        config: &TilingConfig,
    ) -> Result<(), String> {
        let previous = self.engine.current_mode(screens, config, key);
        let step = self.engine.step_many(key, way, count.max(1), screens)?;
        self.engine.relayout(screens, config);
        for (id, home) in std::mem::take(&mut self.engine.history.crossed) {
            let display = self.engine.desks.display(&home);
            if let Some(screen) = screens.iter().find(|screen| screen.id == display)
                && let Some(window) = observed.iter_mut().find(|window| window.id == id)
            {
                window.frame = super::landing_frame(window.frame, screen.work_area);
                if self.engine.current_mode(screens, config, &home) == Mode::Float {
                    self.desktop.apply(&[Move {
                        id,
                        frame: window.frame,
                    }]);
                }
            }
        }
        let layout = self.engine.current_mode(screens, config, key);
        if let Some(mode) = self.engine.workspace_modes.get(key).copied() {
            self.engine.update_tree_mode(key, mode);
        }
        self.engine.layout_change = Some(super::LayoutChange {
            display: self.engine.desks.display(key).to_owned(),
            previous,
            layout,
            zone_layout_name: None,
            cycle: config.cycle_layouts.clone(),
            sent: None,
            step: Some(step),
            refused: None,
        });
        self.finish_action(screens, observed, config);
        Ok(())
    }

    pub(crate) fn recorded_action(
        &mut self,
        action: Action,
        screens: &[Screen],
        run: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        if !records(action) || self.engine.history.bench.is_some() {
            return run(self);
        }
        let focused = self.desktop.focused().ok();
        let key = focused.and_then(|id| self.engine.history_key(id, screens));
        let mut before = key.as_deref().map(|key| self.engine.snapshot(key, screens));
        let result = run(self);
        if let Some(before) = &mut before {
            before.keep_latest_frames(&self.engine.floating_frames);
        }
        if result.is_ok()
            && let (Some(key), Some(before)) = (key, before)
        {
            let after = self.engine.snapshot(&key, screens);
            let joining = joins(action)
                .then_some(())
                .zip(focused)
                .map(|((), id)| (action, id));
            self.engine.history.record(
                &key,
                step_name(action),
                before,
                after,
                joining,
                Instant::now(),
            );
        }
        result
    }

    pub(crate) fn record_named(
        &mut self,
        key: &str,
        name: &str,
        screens: &[Screen],
        run: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = self.engine.snapshot(key, screens);
        let result = run(self);
        if result.is_ok() && self.engine.history.bench.is_none() {
            let after = self.engine.snapshot(key, screens);
            self.engine
                .history
                .record(key, name.to_owned(), before, after, None, Instant::now());
        }
        result
    }

    pub(crate) fn begin_bench(&mut self, name: &str, run: u32, screens: &[Screen]) {
        if let Some(replaced) = self.engine.history.bench.take() {
            self.engine
                .record_all(&replaced.name, replaced.before, screens);
        }
        self.engine.history.bench = Some(BenchRun {
            name: name.to_owned(),
            run,
            before: self.engine.snapshots(screens),
            finished: false,
        });
    }

    pub(crate) fn end_bench(&mut self, run: u32) {
        if let Some(bench) = &mut self.engine.history.bench
            && bench.run == run
        {
            bench.finished = true;
        }
    }

    pub(crate) fn settle_history(&mut self, screens: &[Screen]) {
        if self
            .engine
            .history
            .bench
            .as_ref()
            .is_some_and(|bench| bench.finished)
            && let Some(bench) = self.engine.history.bench.take()
        {
            self.engine.record_all(&bench.name, bench.before, screens);
        }
        self.engine.end_drop(screens);
    }

    pub(crate) fn forget_history_of_gone(&mut self, desks: &super::DeskView) {
        let gone: Vec<String> = self
            .engine
            .history
            .keys()
            .filter(|key| self.engine.desks.is_desk(key) && !desks.is_desk(key))
            .map(str::to_owned)
            .collect();
        for key in gone {
            self.engine.history.forget(&key);
        }
    }
}
