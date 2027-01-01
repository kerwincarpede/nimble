use std::collections::{BTreeMap, BTreeSet};

use super::actions::Action;
use super::scrolling::{self, Edit, MainZones, Peek, Strip};
use super::tree::{Container, InnerGaps, Mode, Orientation, Rect, WindowId};
use super::zones::LeftZone;
use super::{
    Engine, FloatSlot, Move, Observed, Screen, Tiler, TilingConfig, fit_frame, least_size,
    main_stack, rename_key, rename_values,
};

#[derive(Debug, Default)]
pub(super) struct Strips {
    displays: Vec<Rect>,
    pub(super) peeks: BTreeMap<String, Peek>,
    ungrouped: BTreeMap<String, Container>,
    centred: BTreeMap<String, Vec<WindowId>>,
    raise: Vec<WindowId>,
    followed_focus: Vec<WindowId>,
    raised: BTreeSet<String>,
    pub(super) moved: BTreeSet<WindowId>,
    joined: BTreeMap<String, WindowId>,
    waits: bool,
    pub(super) trials: BTreeSet<WindowId>,
    pub(super) left: BTreeMap<WindowId, String>,
}

impl Strips {
    pub(super) fn start_step(&mut self) {
        self.moved.clear();
        self.raise.clear();
        self.followed_focus.clear();
        self.joined.clear();
        self.waits = false;
    }

    pub(super) fn hide(&mut self, key: &str) {
        self.centred.remove(key);
        self.raised.remove(key);
    }

    pub(super) fn rename(&mut self, old: &str, new: &str) {
        rename_key(&mut self.peeks, old, new);
        rename_key(&mut self.ungrouped, old, new);
        rename_key(&mut self.centred, old, new);
        rename_key(&mut self.joined, old, new);
        if self.raised.remove(old) {
            self.raised.insert(new.into());
        }
    }

    #[cfg(test)]
    pub(super) fn holding(key: &str, id: WindowId, tree: Container) -> Self {
        Self {
            peeks: [(
                key.into(),
                Peek {
                    left: 0.1,
                    right: 0.1,
                },
            )]
            .into(),
            ungrouped: [(key.into(), tree)].into(),
            centred: [(key.into(), vec![id])].into(),
            raised: [key.into()].into(),
            joined: [(key.into(), id)].into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Return {
    Beside,
    Alone,
    Group(Orientation),
}

#[derive(Debug, Default)]
pub(super) struct Minimised {
    pub(super) slots: BTreeMap<WindowId, String>,
    pub(super) before: BTreeMap<String, Container>,
    /// The order each Main and stack tree read in after a window last left it
    /// or came back. Its stacks read in another order once one is shorter.
    pub(super) stacked: BTreeMap<String, Vec<WindowId>>,
}

impl Minimised {
    pub(super) fn rename(&mut self, old: &str, new: &str) {
        rename_values(self.slots.values_mut(), old, new);
        rename_key(&mut self.before, old, new);
        rename_key(&mut self.stacked, old, new);
    }

    pub(super) fn layouts_mut(&mut self) -> impl Iterator<Item = (&String, &mut Container)> {
        self.before.iter_mut()
    }

    #[cfg(test)]
    pub(super) fn holding(key: &str, id: WindowId, tree: Container) -> Self {
        Self {
            slots: [(id, key.into())].into(),
            stacked: [(key.into(), tree.windows())].into(),
            before: [(key.into(), tree)].into(),
        }
    }
}

impl FloatSlot {
    pub(super) fn put_back(
        &self,
        tree: &mut Container,
        id: WindowId,
        shape: Option<&main_stack::Shape>,
    ) -> bool {
        if tree.mode == Mode::MainAndStack {
            if !self.order.is_empty() {
                tree.arrange_again(&self.order);
                return true;
            }
            let mut order = main_stack::order(tree, shape);
            let Some(anchor) = order.iter().position(|window| *window == self.anchor) else {
                return false;
            };
            order.insert(anchor + usize::from(self.after), id);
            tree.arrange_again(&order);
            return true;
        }
        match self.group {
            Return::Alone if tree.mode == Mode::Scrolling => {
                scrolling::insert_group(tree, self.anchor, id, self.after)
            }
            Return::Group(orientation) if tree.mode == Mode::Scrolling => {
                scrolling::insert_in_group(tree, self.anchor, id, self.after, orientation)
            }
            _ => {
                self.tiles
                    .as_ref()
                    .is_some_and(|slot| tree.put_back(slot, id))
                    || tree.insert_beside(self.anchor, id, self.after)
            }
        }
    }
}

impl Engine {
    pub(super) fn scrolls(&self, key: &str) -> bool {
        self.trees
            .get(key)
            .is_some_and(|tree| tree.mode == Mode::Scrolling)
    }

    fn strip<'a>(
        &self,
        key: &str,
        screen: &Screen,
        area: Rect,
        inner: InnerGaps,
        config: &'a TilingConfig,
    ) -> Strip<'a> {
        let own = screen.bounds();
        let settings = self
            .rule_column_peek(key)
            .unwrap_or_else(|| config.peek_for(&screen.id, &screen.name));
        Strip {
            axis: Orientation::automatic(screen.work_area),
            work: crate::bar::available_area(&screen.id, screen.work_area),
            area,
            inner,
            padding: config.accordion_padding,
            others: self
                .strips
                .displays
                .iter()
                .copied()
                .filter(|bounds| *bounds != own)
                .collect(),
            peek: self.strips.peeks.get(key).copied().unwrap_or(settings),
            settings,
            full: self.fullscreen.get(key).copied(),
            config: &config.scrolling,
        }
    }

    /// What each side shows while the focused column's window has a rule
    /// `width`: the rest of the display, split evenly.
    fn rule_column_peek(&self, key: &str) -> Option<Peek> {
        let share = self.rule_columns.get(self.tree_focus.get(key)?)?;
        let side = ((1.0 - share) * 50.0).clamp(0.0, f64::from(scrolling::MOST_SHOWN));
        Some(Peek {
            left: side,
            right: side,
        })
    }

    fn shown_strip<'a>(
        &self,
        key: &str,
        screens: &[Screen],
        config: &'a TilingConfig,
    ) -> Option<Strip<'a>> {
        let display = self.desks.display(key);
        let screen = screens.iter().find(|screen| screen.id == display)?;
        let &(_, area, inner) = self.areas.get(key)?;
        Some(self.strip(key, screen, area, inner, config))
    }

    pub(super) fn change_scrolling(
        &mut self,
        screens: &[Screen],
        previous: &TilingConfig,
        config: &TilingConfig,
    ) {
        self.strips.peeks.retain(|key, _| {
            let display = self.desks.display(key);
            let name = screens
                .iter()
                .find(|screen| screen.id == display)
                .map_or("", |screen| &screen.name);
            previous.peek_for(display, name) == config.peek_for(display, name)
        });
        let zones = config.scrolling.zones;
        if previous.scrolling.zones != zones {
            self.strips.ungrouped.clear();
            for tree in self.trees.values_mut() {
                if tree.mode == Mode::Scrolling {
                    scrolling::regroup(tree, zones);
                }
            }
        }
        if previous.scrolling != config.scrolling
            || !previous.display_peeks().eq(config.display_peeks())
        {
            self.areas.clear();
        }
    }

    pub(super) fn notice_displays(&mut self, screens: &[Screen]) {
        if self
            .strips
            .displays
            .iter()
            .copied()
            .eq(screens.iter().map(Screen::bounds))
        {
            return;
        }
        self.strips.displays = screens.iter().map(Screen::bounds).collect();
        let trees = &self.trees;
        self.areas.retain(|key, _| {
            trees
                .get(key)
                .is_none_or(|tree| tree.mode != Mode::Scrolling)
        });
    }

    pub(super) fn regroup_strip(&mut self, key: &str, mode: Mode) {
        let zones = self
            .config
            .as_ref()
            .map_or(MainZones::Whole, |config| config.scrolling.zones);
        let Some(tree) = self.trees.get_mut(key) else {
            return;
        };
        if zones == MainZones::Whole || tree.mode == mode {
            return;
        }
        if mode == Mode::Scrolling {
            self.strips.ungrouped.insert(key.to_owned(), tree.clone());
            scrolling::regroup(tree, zones);
        } else if tree.mode == Mode::Scrolling {
            match self
                .strips
                .ungrouped
                .remove(key)
                .filter(|before| before.windows() == tree.windows())
            {
                Some(before) => tree.children = before.children,
                None => scrolling::regroup(tree, MainZones::Whole),
            }
        }
    }

    pub(super) fn join_strip(&mut self, key: &str, ids: &[WindowId]) -> bool {
        if !self.scrolls(key) {
            return false;
        }
        let zones = self
            .config
            .as_ref()
            .map_or(MainZones::Whole, |config| config.scrolling.zones);
        let beside = self
            .strips
            .joined
            .get(key)
            .or_else(|| self.tree_focus.get(key))
            .copied();
        if let Some(tree) = self.trees.get_mut(key) {
            scrolling::admit(tree, ids, beside, zones);
        }
        if let Some(last) = ids.last() {
            self.strips.joined.insert(key.to_owned(), *last);
        }
        true
    }

    pub(super) fn pass_centre_on(&mut self, id: WindowId, key: &str) {
        if self.tree_focus.get(key) != Some(&id) {
            return;
        }
        if let Some(next) = self
            .trees
            .get(key)
            .filter(|tree| tree.mode == Mode::Scrolling)
            .and_then(|tree| scrolling::successor(tree, id))
        {
            self.tree_focus.insert(key.to_owned(), next);
        }
    }

    pub(super) fn centre_waits_for_release(&mut self, key: &str, focus: WindowId) -> bool {
        let dropping = self
            .dropped
            .as_ref()
            .is_some_and(|drop| drop.id == focus && drop.is_fresh());
        if !(self.button || self.awaiting_drop() || dropping) || !self.scrolls(key) {
            return false;
        }
        self.strips.waits |= self.tree_focus.get(key) != Some(&focus);
        true
    }

    pub(super) fn centre_moves(&self, key: &str, id: WindowId) -> bool {
        let before = self.tree_focus.get(key).copied();
        self.trees.get(key).is_some_and(|tree| {
            tree.has_accordion()
                || before.and_then(|before| scrolling::group_of(tree, before))
                    != scrolling::group_of(tree, id)
        })
    }

    pub(super) fn centre(&mut self, key: &str, id: WindowId) -> bool {
        let moves = self.centre_moves(key, id);
        self.tree_focus.insert(key.to_owned(), id);
        if moves {
            self.areas.remove(key);
        }
        moves
    }

    pub(super) fn strip_displays_match(&self, screens: &[Screen]) -> bool {
        self.strips
            .displays
            .iter()
            .copied()
            .eq(screens.iter().map(Screen::bounds))
    }

    pub(super) fn lay_out_strip(
        &mut self,
        key: &str,
        screens: &[Screen],
        config: &TilingConfig,
        moves: &mut Vec<Move>,
    ) {
        let Some(strip) = self.shown_strip(key, screens, config) else {
            return;
        };
        let area = strip.area;
        let minimums = &self.minimums;
        let rule_minimums = &self.rule_minimums;
        let least = |id: WindowId| {
            let (width, height) = least_size(minimums, Some(rule_minimums), id);
            (width.min(area.width), height.min(area.height))
        };
        if (!minimums.is_empty() || !rule_minimums.is_empty())
            && let Some(tree) = self.trees.get_mut(key)
        {
            strip.make_room(tree, &least);
        }
        let Some(tree) = self.trees.get(key) else {
            return;
        };
        let focus = self
            .tree_focus
            .get(key)
            .copied()
            .filter(|id| tree.holds(*id));
        let windows = &self.windows;
        let reach = |id: WindowId| {
            let (width, height) = least_size(minimums, Some(rule_minimums), id);
            let smallest = windows.get(&id).map_or((0, 0), |tracked| tracked.smallest);
            (
                if width > 0 { width } else { smallest.0 },
                if height > 0 { height } else { smallest.1 },
            )
        };
        let places = strip.frames(tree, focus, &least, &reach);
        let group = focus
            .and_then(|id| scrolling::group_of(tree, id))
            .unwrap_or(0);
        let centred = scrolling::group_windows(tree, group);
        let mut joined = false;
        for place in places {
            if self.parked.contains(&place.id) {
                continue;
            }
            let Some(tracked) = self.windows.get_mut(&place.id) else {
                continue;
            };
            tracked.waiting = place.waiting;
            joined |= tracked.target.is_none() && !centred.contains(&place.id);
            if place.trial {
                self.strips.trials.insert(place.id);
            } else {
                self.strips.trials.remove(&place.id);
            }
            let frame = place.frame;
            if tracked.target == Some(frame) {
                continue;
            }
            tracked.send_to(frame);
            if !self.covering.contains(&place.id) {
                self.placed.insert(place.id);
                self.strips.moved.insert(place.id);
                moves.push(Move {
                    id: place.id,
                    frame,
                });
            }
        }
        let before = self.strips.centred.get(key);
        let moved = before != Some(&centred);
        let focused = self.focus.is_some_and(|focus| centred == [focus]);
        if before.is_none() || joined || (moved && !focused) {
            self.strips.raised.insert(key.to_owned());
            self.strips.raise.extend(&centred);
        } else if moved && self.strips.raised.remove(key) {
            self.strips.raise.extend(&centred);
        } else if moved {
            self.strips.followed_focus.extend(&centred);
        }
        if moved {
            self.strips.centred.insert(key.to_owned(), centred);
        }
    }

    fn in_a_tree(&self, id: WindowId) -> bool {
        let tracked = self.windows.get(&id);
        tracked.is_some_and(|tracked| tracked.tree.is_some()) || self.parked.contains(&id)
    }

    pub(super) fn leave_strip(&mut self, id: WindowId, key: &str) {
        if self.scrolls(key) {
            let display = self.desks.display(key).to_owned();
            self.strips.left.insert(id, display);
        }
    }

    pub(super) fn leave_strip_for(&mut self, id: WindowId, from: Option<&str>, to: &str) {
        if from.is_some_and(|key| self.scrolls(key)) || self.strips.left.contains_key(&id) {
            let display = self.desks.display(to).to_owned();
            self.strips.left.insert(id, display);
        }
    }

    pub(super) fn leave_gone_strip(&mut self, tree: &Container) {
        if tree.mode != Mode::Scrolling {
            return;
        }
        for id in tree.windows() {
            if let Some(desk) = self.desks.members.get(&id) {
                let display = self.desks.display(desk).to_owned();
                self.strips.left.insert(id, display);
            }
        }
    }

    pub(super) fn leave_strips(&mut self, leaves: impl Fn(&str) -> bool) {
        for (key, tree) in &self.trees {
            if tree.mode == Mode::Scrolling && leaves(key) {
                let display = self.desks.display(key);
                let windows = tree.windows().into_iter();
                self.strips
                    .left
                    .extend(windows.map(|id| (id, display.to_owned())));
            }
        }
    }

    pub(super) fn back_on_display(&self, window: &Observed, screens: &[Screen]) -> Option<Rect> {
        let display = self.strips.left.get(&window.id)?;
        let screen = screens.iter().find(|screen| screen.id == *display)?;
        Some(fit_frame(window.frame, screen, screens))
    }

    pub(super) fn bring_back(
        &mut self,
        screens: &[Screen],
        observed: &[Observed],
        excluded: &BTreeSet<WindowId>,
        moves: &mut Vec<Move>,
    ) {
        if self.strips.left.is_empty() {
            return;
        }
        for window in observed {
            if excluded.contains(&window.id)
                && !self.parked.contains(&window.id)
                && let Some(frame) = self.back_on_display(window, screens)
                && frame != window.frame
            {
                moves.push(Move {
                    id: window.id,
                    frame,
                });
            }
        }
        let parked = &self.parked;
        self.strips.left.retain(|id, _| parked.contains(id));
    }

    pub(super) fn edit_strip(
        &mut self,
        action: Action,
        key: &str,
        id: WindowId,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Result<Option<WindowId>, String> {
        let strip = self
            .shown_strip(key, screens, config)
            .ok_or("Focus a tiled window first.")?;
        let tree = self
            .trees
            .get_mut(key)
            .ok_or("No layout on this display.")?;
        match strip.edit(tree, action, id)? {
            Edit::Focus(target) => return Ok(Some(target)),
            Edit::Changed => {}
            Edit::Balanced => {
                for window in tree.windows() {
                    self.minimums.remove(&window);
                }
                self.strips.peeks.remove(key);
            }
            Edit::Show(peek) => {
                self.strips.peeks.insert(key.to_owned(), peek);
            }
            Edit::SettingsWidth => {
                self.strips.peeks.remove(key);
            }
        }
        self.areas.remove(key);
        Ok(None)
    }

    pub(super) fn resize_in_strip(
        &mut self,
        key: &str,
        id: WindowId,
        from: Rect,
        to: Rect,
        screens: &[Screen],
        config: &TilingConfig,
    ) {
        let Some(strip) = self.shown_strip(key, screens, config) else {
            return;
        };
        let centre = self.tree_focus.get(key).copied();
        let (minimums, rule_minimums) = (&self.minimums, &self.rule_minimums);
        let Some(tree) = self.trees.get_mut(key) else {
            return;
        };
        if self.fullscreen.get(key) == Some(&id)
            || centre.map_or(Some(0), |centre| scrolling::group_of(tree, centre))
                != scrolling::group_of(tree, id)
        {
            return;
        }
        let peek = strip.resize(tree, id, from, to, &|window| {
            least_size(minimums, Some(rule_minimums), window)
        });
        if let Some(peek) = peek {
            self.strips.peeks.insert(key.to_owned(), peek);
        }
    }

    pub(super) fn float_slot(&self, key: &str, id: WindowId) -> Option<FloatSlot> {
        self.slot_in(self.trees.get(key)?, key, id)
    }

    pub(super) fn forget_gone(&mut self) {
        let Minimised {
            slots,
            before,
            stacked,
        } = &mut self.minimised;
        slots.retain(|id, _| self.alive.contains(id));
        before.retain(|tree, _| slots.values().any(|key| key == tree));
        stacked.retain(|tree, _| before.contains_key(tree));
        if !self.alive.is_empty() {
            self.away.retain(|_, layouts| {
                layouts.retain(|layout| {
                    layout
                        .tree
                        .windows()
                        .iter()
                        .any(|id| self.alive.contains(id))
                });
                !layouts.is_empty()
            });
        }
        self.filled_before
            .retain(|id, key| self.alive.contains(id) || self.away.contains_key(key));
        self.left_zones
            .retain(|id, _| self.alive.contains(id) || self.windows.contains_key(id));
    }

    pub(super) fn note_minimised(&mut self, key: &str, id: WindowId) {
        let Some(tree) = self.trees.get(key) else {
            return;
        };
        let current = self.in_order(key, tree);
        let followed = self.minimised.before.get(key).is_some_and(|before| {
            if tree.mode == Mode::MainAndStack {
                return self.minimised.stacked.get(key) == Some(&current);
            }
            let before = self.only(key, before, &current);
            if tree.mode == Mode::Scrolling {
                before.same_groups(tree, self.root_orientation(key))
            } else {
                before.same_shares(tree, self.root_orientation(key))
            }
        });
        if !followed {
            let mut before = tree.clone();
            if before.mode == Mode::MainAndStack {
                before.arrange_again(&current);
            }
            self.keep_minimised(key, &mut before);
            self.minimised.before.insert(key.to_owned(), before);
        }
        if let Some(tree) = self
            .trees
            .get(key)
            .filter(|tree| tree.mode == Mode::MainAndStack)
        {
            let mut left = tree.clone();
            left.remove(id, self.root_orientation(key));
            let order = self.in_order(key, &left);
            self.minimised.stacked.insert(key.to_owned(), order);
        }
        self.minimised.slots.insert(id, key.to_owned());
    }

    pub(super) fn keep_minimised(&self, key: &str, tree: &mut Container) {
        let Some(before) = self.minimised.before.get(key) else {
            return;
        };
        for (&id, home) in &self.minimised.slots {
            if home != key || tree.holds(id) {
                continue;
            }
            let mut shown = tree.windows();
            shown.push(id);
            if let Some(slot) = self.slot_in(&self.only(key, before, &shown), key, id) {
                slot.put_back(tree, id, None);
            }
        }
    }

    pub(super) fn minimised_slot(&mut self, key: &str, id: WindowId) -> Option<FloatSlot> {
        self.minimised
            .slots
            .remove(&id)
            .filter(|tree| tree == key)?;
        let tree = self.trees.get(key)?;
        let mut shown = tree.windows();
        shown.push(id);
        let before = self.only(key, self.minimised.before.get(key)?, &shown);
        let mut slot = self.slot_in(&before, key, id)?;
        if tree.mode == Mode::MainAndStack
            && self.minimised.stacked.get(key) == Some(&self.in_order(key, tree))
        {
            slot.order = before.windows();
            self.minimised
                .stacked
                .insert(key.to_owned(), slot.order.clone());
        }
        Some(slot)
    }

    pub(super) fn in_order(&self, key: &str, tree: &Container) -> Vec<WindowId> {
        if tree.mode == Mode::MainAndStack {
            main_stack::order(tree, self.main_shapes.get(key))
        } else {
            tree.windows()
        }
    }

    pub(super) fn leave_zone(&mut self, id: WindowId, key: &str) {
        let Some(assigned) = self.zone_assignments.get_mut(key) else {
            return;
        };
        let Some(zone) = assigned.remove(&id) else {
            return;
        };
        if !self.windows.contains_key(&id) && !self.alive.contains(&id) {
            return;
        }
        let shared = assigned.values().any(|taken| *taken == zone)
            || self
                .left_zones
                .values()
                .any(|left| left.tree == key && left.zone == zone);
        self.left_zones.insert(
            id,
            LeftZone {
                tree: key.to_owned(),
                zone,
                shared,
            },
        );
    }

    pub(super) fn only(&self, key: &str, tree: &Container, ids: &[WindowId]) -> Container {
        let root = self.root_orientation(key);
        let mut tree = tree.clone();
        for id in tree.windows() {
            if ids.contains(&id) {
                continue;
            }
            if tree.mode == Mode::Split {
                tree.remove_keeping_groups(id, root);
            } else {
                tree.remove(id, root);
            }
        }
        tree
    }

    fn root_orientation(&self, key: &str) -> Orientation {
        self.areas
            .get(key)
            .map_or(Orientation::Horizontal, |(_, area, _)| {
                Orientation::automatic(*area)
            })
    }

    fn slot_in(&self, tree: &Container, key: &str, id: WindowId) -> Option<FloatSlot> {
        let mut order = self.in_order(key, tree);
        let mut group = Return::Beside;
        if tree.mode == Mode::Scrolling {
            let index = scrolling::group_of(tree, id)?;
            let mates = scrolling::group_windows(tree, index);
            if mates.len() > 1 {
                group = Return::Group(
                    scrolling::group_orientation(tree, index).unwrap_or(Orientation::Vertical),
                );
                order = mates;
            } else {
                group = Return::Alone;
            }
        }
        let index = order.iter().position(|window| *window == id)?;
        let (anchor, after) = match index {
            0 => (*order.get(1)?, false),
            _ => (order[index - 1], true),
        };
        let tiles = (tree.mode != Mode::Scrolling)
            .then(|| tree.slot_of(id, self.root_orientation(key)))
            .flatten();
        Some(FloatSlot {
            tree: key.to_owned(),
            anchor,
            after,
            group,
            tiles,
            order: Vec::new(),
        })
    }

    pub(super) fn forget_strips(&mut self, screens: &[Screen]) {
        let strips = &mut self.strips;
        strips.peeks.retain(|key, _| {
            self.desks.is_desk(key) || screens.iter().any(|screen| screen.id == *key)
        });
        strips
            .ungrouped
            .retain(|key, _| self.trees.contains_key(key));
        strips.trials.retain(|id| self.windows.contains_key(id));
        strips.centred.retain(|key, _| self.areas.contains_key(key));
        strips.raised.retain(|key| self.areas.contains_key(key));
    }
}

impl Tiler {
    pub(super) fn raise_centre(&mut self) {
        let mut raise = std::mem::take(&mut self.engine.strips.raise);
        let followed_focus = std::mem::take(&mut self.engine.strips.followed_focus);
        if self.desktop.raises_arrive_late() {
            raise.extend(followed_focus);
        }
        if raise.is_empty() {
            return;
        }
        let current = self.desktop.focused().ok();
        let focus = self.engine.focus;
        let centred = focus.filter(|focus| raise.contains(focus));
        for &id in raise.iter().filter(|id| Some(**id) != centred) {
            let _ = self.desktop.raise(id);
        }
        if let Some(centred) = centred {
            let _ = self.desktop.raise(centred);
        }
        let in_front = current.filter(|id| Some(*id) != focus || !self.engine.in_a_tree(*id));
        if let Some(in_front) = in_front {
            let _ = self.desktop.raise(in_front);
        }
        if let Some(current) = current
            && let Ok(now) = self.desktop.focused()
            && now != current
            && raise.contains(&now)
        {
            let _ = self.desktop.focus(current);
        }
    }

    pub(super) fn scroll_from_layout(
        &mut self,
        action: Action,
        key: &str,
        id: WindowId,
        screens: &[Screen],
        config: &TilingConfig,
    ) -> Option<Result<(), String>> {
        let target = match self.engine.edit_strip(action, key, id, screens, config) {
            Ok(target) => target?,
            Err(error) => return self.stopped_at_edge(id, error),
        };
        if self.engine.parked.contains(&target)
            || self.desktop.stale().contains(&target)
            || !self.observed.iter().any(|window| window.id == target)
        {
            return None;
        }
        let moves_strip = self.engine.centre_moves(key, target);
        let _focus_change = self.desktop.layout_change();
        self.desktop.focus(target).ok()?;
        self.engine.focus = Some(target);
        if !moves_strip {
            self.engine.tree_focus.insert(key.to_owned(), target);
            return Some(Ok(()));
        }
        self.settled_until = None;
        if self.relayout_focus_key(key, target, screens, config) {
            return Some(Ok(()));
        }
        self.engine.centre(key, target);
        Some(
            self.desktop
                .windows()
                .and_then(|observed| self.logical_windows(observed))
                .map(|observed| self.finish_action(screens, observed, config)),
        )
    }

    pub(crate) fn centred(&self, key: &str) -> Option<WindowId> {
        let tree = self.engine.trees.get(key)?;
        (tree.mode == Mode::Scrolling)
            .then(|| self.engine.tree_focus.get(key).copied())
            .flatten()
            .filter(|id| tree.holds(*id))
    }

    fn waits_for_release(&self) -> bool {
        self.active && self.engine.strips.waits
    }

    pub(crate) fn watches_button(&self) -> bool {
        self.waits_for_release()
            || self.active && self.engine.button && !self.desktop.reports_release()
    }

    pub(crate) fn held_for_release(&self) -> bool {
        self.watches_button() && self.desktop.button_down()
    }

    pub(super) fn finish_glides(&mut self) {
        let moves: Vec<Move> = self
            .desktop
            .gliding()
            .into_iter()
            .filter_map(|id| {
                let frame = self.engine.windows.get(&id)?.target?;
                Some(Move { id, frame })
            })
            .collect();
        if !moves.is_empty() {
            self.desktop.land_glides(&moves);
        }
    }

    pub(crate) fn windows_in_strips(&self) -> BTreeSet<WindowId> {
        self.engine
            .trees
            .iter()
            .filter(|(key, tree)| {
                tree.mode == Mode::Scrolling && self.engine.areas.contains_key(*key)
            })
            .flat_map(|(_, tree)| tree.windows())
            .filter(|id| !self.engine.parked.contains(id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use proptest::prelude::*;
    use serde_json::json;

    use super::super::actions::{Column, Direction, LEAVES_SCROLLING};
    use super::super::isolation::{Identity, IdentityError};
    use super::super::restart::Restart;
    use super::super::tests::{desks, rect, screen, window};
    use super::super::{Command, Desktop};
    use super::*;

    #[derive(Default)]
    struct Display {
        windows: Vec<Observed>,
        minimums: BTreeMap<WindowId, (i32, i32)>,
        focused: WindowId,
        button: bool,
        raised: Vec<WindowId>,
        seen: Vec<(WindowId, Rect)>,
        gliding: BTreeSet<WindowId>,
        step: Option<(i32, i32)>,
        focus_next: Option<WindowId>,
        focus_after_raise: Option<WindowId>,
        raises_late: bool,
    }

    struct StripDesktop(Arc<Mutex<Display>>);

    impl Desktop for StripDesktop {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self.0.lock().unwrap().windows.clone())
        }
        fn focused(&self) -> Result<WindowId, String> {
            Ok(self.0.lock().unwrap().focused)
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            self.0.lock().unwrap().focused = id;
            Ok(())
        }
        fn raise(&self, id: WindowId) -> Result<(), String> {
            let mut display = self.0.lock().unwrap();
            display.raised.push(id);
            if let Some(next) = display.focus_after_raise.take() {
                display.focused = next;
            }
            Ok(())
        }
        fn raises_arrive_late(&self) -> bool {
            self.0.lock().unwrap().raises_late
        }
        fn button_down(&self) -> bool {
            self.0.lock().unwrap().button
        }
        fn gliding(&self) -> BTreeSet<WindowId> {
            self.0.lock().unwrap().gliding.clone()
        }
        fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
            let display = self.0.lock().unwrap();
            let window = display.windows.iter().find(|window| window.id == id);
            window.map(|window| window.frame).ok_or("Gone.".into())
        }
        fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
            Ok(Identity {
                pid: 8,
                started: (100, 0),
                bundle_id: "app".into(),
                identifier: String::new(),
                number: id as u32,
            })
        }
        fn apply(&mut self, moves: &[Move]) {
            let mut display = self.0.lock().unwrap();
            if let Some(next) = display.focus_next.take() {
                display.focused = next;
            }
            for moved in moves {
                let least = display.minimums.get(&moved.id).copied().unwrap_or_default();
                let step = display.step.unwrap_or((1, 1));
                let frame = Rect {
                    width: (moved.frame.width / step.0 * step.0).max(least.0),
                    height: (moved.frame.height / step.1 * step.1).max(least.1),
                    ..moved.frame
                };
                display.gliding.remove(&moved.id);
                display.seen.push((moved.id, frame));
                if let Some(window) = display.windows.iter_mut().find(|w| w.id == moved.id) {
                    window.frame = frame;
                }
            }
        }
    }

    struct Stage {
        display: Arc<Mutex<Display>>,
        tiler: Tiler,
        screens: Vec<Screen>,
        config: TilingConfig,
    }

    impl Stage {
        fn new(screens: Vec<Screen>, windows: WindowId, scrolling: serde_json::Value) -> Self {
            Self::with_minimums(screens, &vec![(0, 0); windows as usize], scrolling)
        }

        fn with_minimums(
            screens: Vec<Screen>,
            minimums: &[(i32, i32)],
            scrolling: serde_json::Value,
        ) -> Self {
            let config = serde_json::from_value(json!({
                "layout": "scrolling", "inner": 8, "outer": 10, "scrolling": scrolling,
            }))
            .unwrap();
            let display = Arc::new(Mutex::new(Display {
                windows: (1..)
                    .zip(minimums)
                    .map(|(id, least)| {
                        let frame = rect(20, 20, 300.max(least.0), 200.max(least.1));
                        window(id, "Editor", frame)
                    })
                    .collect(),
                minimums: (1..).zip(minimums.iter().copied()).collect(),
                focused: 1,
                ..Display::default()
            }));
            let mut stage = Self {
                tiler: Tiler::new(Box::new(StripDesktop(display.clone()))),
                display,
                screens,
                config,
            };
            stage.settle();
            stage
        }

        fn one(windows: WindowId) -> Self {
            Self::new(
                vec![screen("A", "Main", rect(0, 0, 1000, 600), true)],
                windows,
                json!({}),
            )
        }

        fn tick(&mut self) {
            self.tiler
                .run(Command::Tick { active: true }, &self.screens, &self.config)
                .unwrap();
        }

        fn settle(&mut self) {
            for _ in 0..8 {
                self.tick();
            }
        }

        fn act(&mut self, action: Action) -> Result<(), String> {
            let done = self.tiler.action(action, &self.screens, &self.config);
            self.settle();
            done
        }

        fn click(&mut self, id: WindowId) {
            {
                let mut display = self.display.lock().unwrap();
                display.focused = id;
                display.button = true;
            }
            self.settle();
        }

        fn release(&mut self) {
            self.display.lock().unwrap().button = false;
            self.tick();
        }

        fn show_desk(&mut self, name: &str) {
            let members: Vec<_> = self.frames().iter().map(|(id, _)| (*id, name)).collect();
            self.tiler
                .set_desks(desks(&members, &[(name, "A")], &[("A", name)]));
            self.settle();
        }

        fn open(&mut self, id: WindowId) {
            {
                let mut display = self.display.lock().unwrap();
                display
                    .windows
                    .push(window(id, "Editor", rect(200, 100, 300, 200)));
                display.focused = id;
            }
            self.settle();
        }

        fn close(&mut self, id: WindowId, focus: WindowId) {
            {
                let mut display = self.display.lock().unwrap();
                display.windows.retain(|window| window.id != id);
                display.focused = focus;
            }
            self.settle();
        }

        fn frame(&self, id: WindowId) -> Rect {
            let display = self.display.lock().unwrap();
            let window = display.windows.iter().find(|window| window.id == id);
            window.unwrap().frame
        }

        fn across(&self, id: WindowId) -> (i32, i32) {
            let frame = self.frame(id);
            (frame.x, frame.x + frame.width)
        }

        fn frames(&self) -> Vec<(WindowId, Rect)> {
            let display = self.display.lock().unwrap();
            display.windows.iter().map(|w| (w.id, w.frame)).collect()
        }

        fn centred(&self) -> Vec<WindowId> {
            self.display
                .lock()
                .unwrap()
                .windows
                .iter()
                .filter(|window| (window.frame.x, window.frame.width) == (128, 744))
                .map(|window| window.id)
                .collect()
        }
    }

    const CENTRE: (i32, i32) = (128, 872);
    const LEFT: (i32, i32) = (10, 754);
    const RIGHT: (i32, i32) = (880, 1624);

    #[test]
    fn focusing_a_side_window_by_key_scrolls_it_to_the_centre() {
        let mut stage = Stage::one(4);
        assert_eq!(stage.across(1), CENTRE);
        assert_eq!(stage.across(2), RIGHT);
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.display.lock().unwrap().focused, 2);
        assert_eq!(stage.tiler.centred("A"), Some(2));
        assert_eq!(stage.across(1), LEFT);
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.across(3), RIGHT);
        assert_eq!(stage.across(4), CENTRE);
        stage.act(Action::Previous).unwrap();
        assert_eq!(stage.across(1), CENTRE);
        assert!(stage.act(Action::Focus(Direction::Left)).is_err());
    }

    #[test]
    fn a_clicked_side_window_waits_for_the_button_then_takes_the_centre() {
        let mut stage = Stage::one(3);
        stage.click(2);
        assert_eq!(stage.across(2), RIGHT);
        assert!(stage.tiler.waits_for_release() && stage.tiler.held_for_release());
        stage.display.lock().unwrap().button = false;
        assert!(stage.tiler.waits_for_release() && !stage.tiler.held_for_release());
        stage.release();
        assert_eq!(stage.across(2), CENTRE);
        assert!(!stage.tiler.waits_for_release());
    }

    #[test]
    fn clicking_the_main_window_waits_for_nothing() {
        let mut stage = Stage::one(3);
        stage.click(1);
        assert!(!stage.tiler.waits_for_release());
        assert_eq!(stage.across(1), CENTRE);
    }

    #[test]
    fn letting_go_of_the_button_tiles_a_new_window_in_any_layout() {
        use super::super::tree::Mode;

        let mut stage = Stage::one(2);
        stage.config.layout = Mode::Tiles;
        stage.settle();
        assert!(!stage.tiler.watches_button());
        stage.display.lock().unwrap().button = true;
        stage.open(9);
        assert_eq!(stage.frame(9), rect(200, 100, 300, 200));
        assert!(stage.tiler.watches_button() && stage.tiler.held_for_release());
        stage.display.lock().unwrap().button = false;
        assert!(stage.tiler.watches_button() && !stage.tiler.held_for_release());
        stage.tick();
        assert_ne!(stage.frame(9), rect(200, 100, 300, 200));
        assert!(!stage.tiler.watches_button());
    }

    #[test]
    fn a_new_window_takes_the_centre_beside_the_one_you_were_using() {
        let mut stage = Stage::one(3);
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.open(9);
        assert_eq!(stage.across(2), LEFT);
        assert_eq!(stage.across(9), CENTRE);
        assert_eq!(stage.across(3), RIGHT);
    }

    #[test]
    fn closing_the_main_window_brings_the_next_one_in() {
        let mut stage = Stage::one(4);
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.close(2, 0);
        assert_eq!(stage.across(1), LEFT);
        assert_eq!(stage.across(3), CENTRE);
        assert_eq!(stage.across(4), RIGHT);
    }

    #[test]
    fn a_side_window_hanging_off_the_display_keeps_its_workspace() {
        let mut stage = Stage::new(
            vec![
                screen("A", "Main", rect(0, 0, 1000, 600), true),
                screen("B", "Below", rect(0, 600, 1000, 600), false),
            ],
            4,
            json!({"sides": "edge"}),
        );
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.across(1), (-624, 120));
        assert_eq!(stage.across(3), RIGHT);
        let before = stage.frames();
        stage.settle();
        assert_eq!(stage.frames(), before);
        for (_, frame) in before {
            assert_eq!(
                super::super::display_of(&stage.screens, frame).unwrap().id,
                "A"
            );
        }
        assert_eq!(stage.tiler.tiled(), 4);
        assert!(stage.tiler.take_reassigned().is_empty());
    }

    #[test]
    fn connecting_a_display_narrows_the_next_window_and_unplugging_it_undoes_that() {
        let mut stage = Stage::one(3);
        let alone = stage.frames();
        stage
            .screens
            .push(screen("B", "Right", rect(1000, 0, 900, 600), false));
        stage.settle();
        assert_eq!(stage.across(1), CENTRE);
        assert_eq!(stage.across(2), (880, 990));
        stage.screens.pop();
        stage.settle();
        assert_eq!(stage.frames(), alone);
    }

    #[test]
    fn an_app_that_stays_wider_is_tried_behind_the_main_window_not_on_the_next_display() {
        let mut stage = Stage::one(3);
        stage.display.lock().unwrap().minimums.insert(2, (400, 0));
        stage.display.lock().unwrap().seen.clear();
        let beyond = rect(1000, 0, 900, 600);
        stage.screens.push(screen("B", "Right", beyond, false));
        stage.settle();
        assert_eq!(stage.across(2), (590, 990));
        for (id, frame) in &stage.display.lock().unwrap().seen {
            assert_eq!(frame.overlap(beyond), 0, "window {id} at {frame:?}");
        }
    }

    #[test]
    fn an_app_that_sizes_in_steps_still_shows_beside_the_next_display() {
        let mut stage = Stage::new(
            vec![
                screen("A", "Main", rect(0, 0, 1000, 600), true),
                screen("B", "Right", rect(1000, 0, 1000, 600), false),
            ],
            0,
            json!({}),
        );
        stage.display.lock().unwrap().step = Some((9, 18));
        for id in 1..4 {
            stage.open(id);
        }
        stage.act(Action::Focus(Direction::Left)).unwrap();
        assert_eq!(stage.frame(2), rect(128, 10, 738, 576));
        assert_eq!(stage.frame(3), rect(880, 10, 108, 576));
    }

    #[test]
    fn a_workspace_change_finds_every_window_at_the_end_of_its_scroll() {
        let mut stage = Stage::one(3);
        stage.act(Action::Focus(Direction::Right)).unwrap();
        {
            let mut display = stage.display.lock().unwrap();
            display.windows[0].frame.x = 100;
            display.windows[1].frame.x = 700;
            display.gliding = [1, 2].into();
        }
        stage.tiler.sample_every_app().unwrap();
        assert_eq!(stage.across(1), LEFT);
        assert_eq!(stage.across(2), CENTRE);
        assert!(stage.display.lock().unwrap().gliding.is_empty());
    }

    #[test]
    fn switching_workspaces_and_back_keeps_each_window_in_its_place() {
        let mut stage = Stage::one(4);
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.act(Action::Grow).unwrap();
        let before: Vec<_> = (1..=3).map(|id| stage.frame(id)).collect();
        stage.display.lock().unwrap().focused = 4;
        stage.tiler.set_desks(two_desks("Mail"));
        stage.settle();
        assert_eq!(stage.across(4), CENTRE);
        stage.display.lock().unwrap().focused = 2;
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        let after: Vec<_> = (1..=3).map(|id| stage.frame(id)).collect();
        assert_eq!(after, before);
    }

    fn two_desks(selected: &str) -> super::super::DeskView {
        desks(
            &[(1, "Code"), (2, "Code"), (3, "Code"), (4, "Mail")],
            &[("Code", "A"), ("Mail", "A")],
            &[("A", selected)],
        )
    }

    #[test]
    fn switching_back_brings_the_main_window_to_the_front() {
        let mut stage = Stage::one(4);
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.display.lock().unwrap().focused = 4;
        stage.tiler.set_desks(two_desks("Mail"));
        stage.settle();
        {
            let mut display = stage.display.lock().unwrap();
            display.focused = 2;
            display.raised.clear();
        }
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.display.lock().unwrap().raised, [2]);
        stage.act(Action::Focus(Direction::Left)).unwrap();
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.display.lock().unwrap().raised, [2, 1]);
    }

    #[test]
    fn a_switch_keeps_the_focus_that_arrives_while_it_lays_out() {
        let mut stage = Stage::one(4);
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        stage.display.lock().unwrap().focused = 4;
        stage.tiler.set_desks(two_desks("Mail"));
        stage.settle();
        {
            let mut display = stage.display.lock().unwrap();
            display.focused = 3;
            display.focus_next = Some(1);
            display.raised.clear();
        }
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        let display = stage.display.lock().unwrap();
        assert_eq!(display.focused, 1);
        assert_eq!(display.raised, [3, 1, 1]);
        drop(display);
        assert_eq!(stage.across(1), CENTRE);
    }

    #[test]
    fn the_centred_window_is_in_front_when_its_focus_arrives_after_the_switch() {
        let mut stage = Stage::one(4);
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        stage.tiler.set_desks(two_desks("Mail"));
        stage.settle();
        stage.display.lock().unwrap().focused = 3;
        stage.tiler.set_desks(two_desks("Code"));
        stage.tick();
        assert_eq!(stage.display.lock().unwrap().raised.last(), Some(&3));
        stage.display.lock().unwrap().focused = 2;
        stage.settle();
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.display.lock().unwrap().raised.last(), Some(&2));
    }

    #[test]
    fn a_late_raise_of_the_old_centre_cannot_cover_a_window_that_opens_focused() {
        let mut stage = Stage::one(1);
        stage.display.lock().unwrap().raises_late = true;
        stage.open(2);
        assert_eq!(stage.display.lock().unwrap().raised.last(), Some(&2));
        stage.open(3);
        assert_eq!(stage.across(3), CENTRE);
        assert_eq!(stage.display.lock().unwrap().raised.last(), Some(&3));
    }

    #[test]
    fn a_window_that_opens_without_focus_goes_behind_the_main_one() {
        let mut stage = Stage::one(3);
        {
            let mut display = stage.display.lock().unwrap();
            display.raised.clear();
            display
                .windows
                .push(window(4, "Editor", rect(200, 100, 300, 200)));
        }
        stage.settle();
        assert_eq!(stage.across(1), CENTRE);
        assert_eq!(stage.display.lock().unwrap().raised, [1]);
    }

    #[test]
    fn raising_the_main_window_hands_back_only_the_focus_it_took() {
        for (arrives, kept) in [(1, 1), (3, 2)] {
            let mut stage = Stage::one(4);
            stage.tiler.set_desks(two_desks("Code"));
            stage.settle();
            stage.act(Action::Focus(Direction::Right)).unwrap();
            stage.act(Action::Float).unwrap();
            stage.display.lock().unwrap().focused = 4;
            stage.tiler.set_desks(two_desks("Mail"));
            stage.settle();
            {
                let mut display = stage.display.lock().unwrap();
                display.focused = 2;
                display.focus_after_raise = Some(arrives);
            }
            stage.tiler.set_desks(two_desks("Code"));
            stage.settle();
            assert_eq!(stage.display.lock().unwrap().focused, kept);
        }
    }

    #[test]
    fn a_focused_floating_window_stays_above_the_main_one() {
        let mut stage = Stage::one(4);
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.act(Action::Float).unwrap();
        assert_eq!(stage.across(3), CENTRE);
        stage.display.lock().unwrap().focused = 4;
        stage.tiler.set_desks(two_desks("Mail"));
        stage.settle();
        {
            let mut display = stage.display.lock().unwrap();
            display.focused = 2;
            display.raised.clear();
        }
        stage.tiler.set_desks(two_desks("Code"));
        stage.settle();
        assert_eq!(stage.display.lock().unwrap().raised, [3, 2]);
        stage.display.lock().unwrap().raised.clear();
        stage.close(3, 2);
        assert_eq!(stage.across(1), CENTRE);
        assert_eq!(stage.display.lock().unwrap().raised, [1, 2]);
    }

    #[test]
    fn a_held_side_window_is_not_raised_when_the_main_one_changes() {
        let mut stage = Stage::one(3);
        stage.click(2);
        stage.display.lock().unwrap().raised.clear();
        stage.close(1, 3);
        let raised = stage.display.lock().unwrap().raised.clone();
        assert!(!raised.contains(&3), "{raised:?}");
    }

    #[test]
    fn a_window_that_leaves_the_row_comes_back_onto_the_display() {
        for rule in ["exclude", "float"] {
            let mut stage = Stage::one(3);
            stage.display.lock().unwrap().windows[1].bundle_id = Some("com.example.Mail".into());
            stage.settle();
            assert_eq!(stage.across(2), RIGHT);
            let rules = serde_json::from_value(json!([{"bundleId": "com.example.Mail"}])).unwrap();
            match rule {
                "exclude" => stage.config.exclude = rules,
                _ => stage.config.float = rules,
            }
            stage.settle();
            assert_eq!(stage.frame(2), rect(256, 10, 744, 580), "{rule}");
            assert_eq!(stage.across(1), CENTRE);
            assert_eq!(stage.across(3), RIGHT);
            stage.display.lock().unwrap().windows[1].frame.x = 700;
            stage.settle();
            assert_eq!(stage.frame(2).x, 700, "{rule}");
        }
    }

    #[test]
    fn restarting_keeps_the_centre_the_order_and_the_amount_shown() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("layout.json");
        let view = || {
            desks(
                &[(1, "Code"), (2, "Code"), (3, "Code"), (4, "Code")],
                &[("Code", "A")],
                &[("A", "Code")],
            )
        };
        let mut stage = Stage::one(4);
        stage.tiler.set_desks(view());
        stage.tiler.restart = Restart::open(path.clone());
        stage.settle();
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.act(Action::Move(Direction::Right)).unwrap();
        stage.act(Action::Shrink).unwrap();
        let before = stage.frames();
        stage
            .tiler
            .save_restart(&stage.screens, view(), "Code")
            .unwrap();

        stage.tiler = Tiler::new(Box::new(StripDesktop(stage.display.clone())));
        stage.tiler.restart = Restart::open(path);
        stage.tiler.set_desks(view());
        stage.settle();
        assert_eq!(stage.frames(), before);
        stage.act(Action::Focus(Direction::Left)).unwrap();
        assert_eq!(stage.display.lock().unwrap().focused, 3);
    }

    #[test]
    fn grow_and_shrink_change_the_amount_until_it_is_saved_again() {
        let mut stage = Stage::one(3);
        stage.act(Action::Grow).unwrap();
        assert_eq!(stage.across(1), (103, 897));
        stage.act(Action::Shrink).unwrap();
        stage.act(Action::Shrink).unwrap();
        assert_eq!(stage.across(1), (153, 847));
        stage.config.scrolling.peek = serde_json::from_value(json!(20)).unwrap();
        stage.settle();
        assert_eq!(stage.across(1), (208, 792));
        stage.act(Action::Shrink).unwrap();
        stage.act(Action::Balance).unwrap();
        assert_eq!(stage.across(1), (208, 792));
    }

    #[test]
    fn cycle_widths_steps_through_half_two_thirds_and_any_width_in_the_settings() {
        for (peek, widths) in [
            (12, vec![744, 484, 650, 744, 484]),
            (17, vec![644, 484, 644, 484]),
            (18, vec![624, 484, 650, 624, 484]),
            (20, vec![584, 484, 650, 584, 484]),
            (25, vec![484, 650, 484, 650]),
            (30, vec![384, 484, 650, 384, 484]),
        ] {
            let mut stage = Stage::new(
                vec![screen("A", "Main", rect(0, 0, 1000, 600), true)],
                3,
                json!({"peek": peek}),
            );
            let mut seen = vec![stage.frame(1).width];
            while seen.len() < widths.len() {
                stage.act(Action::Column(Column::CycleWidth)).unwrap();
                seen.push(stage.frame(1).width);
            }
            assert_eq!(seen, widths, "{peek}%");
        }
    }

    #[test]
    fn every_grow_and_shrink_changes_what_you_see_until_it_cannot() {
        let mut stage = Stage::one(3);
        stage.config = serde_json::from_value(json!({
            "layout": "scrolling", "inner": 8, "outer": 20,
        }))
        .unwrap();
        stage.settle();
        let mut seen = vec![stage.across(1)];
        while stage.act(Action::Grow).is_ok() {
            assert_ne!(seen.last(), Some(&stage.across(1)), "Grow did nothing");
            seen.push(stage.across(1));
        }
        assert_eq!(stage.across(1), (20, 980));
        stage.act(Action::Shrink).unwrap();
        assert_ne!(stage.across(1), (20, 980), "Shrink did nothing");
    }

    #[test]
    fn a_rule_width_sizes_its_column_while_its_window_has_focus() {
        let mut stage = Stage::one(2);
        stage.config = serde_json::from_value(json!({
            "layout": "scrolling", "inner": 8, "outer": 10,
            "rules": [{"appName": "Browser", "manage": "tile", "width": 60}],
        }))
        .unwrap();
        stage.settle();
        assert_eq!(stage.across(1), (128, 872));
        {
            let mut display = stage.display.lock().unwrap();
            display
                .windows
                .push(window(3, "Browser", rect(200, 100, 300, 200)));
            display.focused = 3;
        }
        stage.settle();
        assert_eq!(stage.across(3), (208, 792));
        stage.display.lock().unwrap().focused = 1;
        stage.settle();
        assert_eq!(stage.across(1), (128, 872));
    }

    #[test]
    fn a_rule_minimum_holds_beside_another_display_and_in_a_column() {
        let mut stage = Stage::new(
            vec![
                screen("A", "Main", rect(0, 0, 1000, 600), true),
                screen("B", "Right", rect(1000, 0, 1000, 600), false),
            ],
            1,
            json!({}),
        );
        stage.config = TilingConfig::from_namespace(Some(&json!({
            "layout": "scrolling", "inner": 8, "outer": 10,
            "rules": [{
                "appName": "Browser", "manage": "tile", "minWidth": 400, "minHeight": 400,
            }],
        })))
        .unwrap();
        stage
            .display
            .lock()
            .unwrap()
            .windows
            .push(window(2, "Browser", rect(200, 100, 300, 200)));
        stage.settle();
        let side = stage.frame(2);
        assert!(side.width >= 400, "{side:?}");
        assert!(side.x + side.width <= 1000, "{side:?}");

        stage.act(Action::Column(Column::TakeIn)).unwrap();
        assert!(stage.frame(2).height >= 400, "{:?}", stage.frame(2));
        assert_eq!(stage.frame(1).height + stage.frame(2).height + 8, 580);

        let from = stage.frame(1);
        let taller = Rect {
            height: from.height + 100,
            ..from
        };
        let (screens, config) = (stage.screens.clone(), stage.config.clone());
        stage
            .tiler
            .engine
            .resize_in_strip("A", 1, from, taller, &screens, &config);
        let height = |tree: &Container| {
            tree.frames(rect(0, 0, 744, 580), InnerGaps::all(8), 0, None)
                .into_iter()
                .find(|(id, _)| *id == 2)
                .unwrap()
                .1
                .height
        };
        assert!(height(&stage.tiler.engine.trees["A"]) >= 399);
    }

    #[test]
    fn a_reopened_window_gets_back_its_closed_window_s_column_width() {
        let mut stage = Stage::one(2);
        stage.tiler.engine.recalling = crate::tiling::tests::remembered(crate::tiling::Shape {
            column: Some(0.6),
            ..Default::default()
        });
        assert_eq!(stage.across(1), (128, 872));
        {
            let mut display = stage.display.lock().unwrap();
            display
                .windows
                .push(window(3, "Mail", rect(200, 100, 300, 200)));
            display.focused = 3;
        }
        stage.settle();
        assert_eq!(stage.across(3), (208, 792));
        stage.display.lock().unwrap().focused = 1;
        stage.settle();
        assert_eq!(stage.across(1), (128, 872));
    }

    #[test]
    fn one_display_can_show_its_own_amount() {
        let mut stage = Stage::one(3);
        stage.config.displays = serde_json::from_value(json!([
            {"id": "A", "scrolling": {"peek": {"left": 5, "right": 20}}}
        ]))
        .unwrap();
        stage.settle();
        assert_eq!(stage.across(1), (58, 792));
    }

    #[test]
    fn saving_one_displays_amount_keeps_the_others_as_you_left_them() {
        let mut stage = Stage::new(
            vec![
                screen("A", "Main", rect(0, 0, 1000, 600), true),
                screen("B", "Below", rect(0, 600, 1000, 600), false),
            ],
            2,
            json!({}),
        );
        stage.act(Action::Grow).unwrap();
        assert_eq!(stage.across(1), (103, 897));
        stage.config.displays = serde_json::from_value(json!([
            {"id": "B", "scrolling": {"peek": 20}}
        ]))
        .unwrap();
        stage.settle();
        assert_eq!(stage.across(1), (103, 897));
        stage.config.displays = serde_json::from_value(json!([
            {"id": "A", "scrolling": {"peek": 20}}
        ]))
        .unwrap();
        stage.settle();
        assert_eq!(stage.across(1), (208, 792));
    }

    #[test]
    fn full_screen_lasts_while_the_window_is_in_the_centre() {
        let mut stage = Stage::one(3);
        stage.act(Action::Fullscreen).unwrap();
        assert_eq!(stage.across(1), (10, 990));
        for (_, frame) in stage.frames() {
            assert!(frame.x >= 10 && frame.x + frame.width <= 990, "{frame:?}");
        }
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.across(1), LEFT);
    }

    #[test]
    fn a_floated_window_returns_to_its_place_in_the_row() {
        let mut stage = Stage::one(3);
        stage.act(Action::Focus(Direction::Right)).unwrap();
        stage.act(Action::Float).unwrap();
        assert_eq!(stage.across(3), CENTRE);
        stage.act(Action::Float).unwrap();
        assert_eq!(stage.across(1), LEFT);
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.across(3), RIGHT);
    }

    #[test]
    fn the_tiles_and_accordion_shortcut_leaves_scrolling_alone() {
        let mut stage = Stage::one(3);
        let before = stage.frames();
        assert_eq!(stage.act(Action::Layout), Err(LEAVES_SCROLLING.into()));
        stage.settle();
        assert_eq!(stage.frames(), before);
    }

    #[test]
    fn dropping_a_side_window_on_the_main_one_swaps_them() {
        let mut stage = Stage::one(3);
        stage.display.lock().unwrap().button = true;
        stage.display.lock().unwrap().focused = 2;
        stage.tick();
        let held = rect(300, 200, 744, 580);
        stage.display.lock().unwrap().windows[1].frame = held;
        stage.tiler.engine.track_drag(2, held);
        stage.settle();
        assert_eq!(stage.frame(2), held);
        stage.tiler.engine.record_drop(2, held, 500, 300);
        stage.display.lock().unwrap().button = false;
        stage.settle();
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.across(1), RIGHT);
    }

    #[test]
    fn a_strip_stays_put_until_the_drop_of_a_released_window_is_recorded() {
        let mut stage = Stage::one(3);
        stage.display.lock().unwrap().button = true;
        stage.display.lock().unwrap().focused = 2;
        stage.tick();
        let held = rect(300, 200, 744, 580);
        stage.display.lock().unwrap().windows[1].frame = held;
        stage.tiler.engine.track_drag(2, held);
        stage.settle();
        stage.display.lock().unwrap().button = false;
        stage.tick();
        stage.tick();
        assert_eq!(stage.frame(2), held);
        assert_eq!(stage.across(1), CENTRE);
        assert!(stage.tiler.watches_button());
        stage.tiler.engine.record_drop(2, held, 500, 300);
        stage.settle();
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.across(1), RIGHT);
        assert!(!stage.tiler.watches_button());
    }

    #[test]
    fn a_strip_stays_put_until_a_recorded_drop_is_made() {
        let mut stage = Stage::one(3);
        stage.display.lock().unwrap().button = true;
        stage.display.lock().unwrap().focused = 2;
        stage.tick();
        let held = rect(300, 200, 744, 580);
        stage.tiler.engine.track_drag(2, held);
        stage.tiler.engine.record_drop(2, held, 500, 300);
        {
            let mut display = stage.display.lock().unwrap();
            display.windows[1].frame = held;
            display.button = false;
        }
        stage.tick();
        assert_eq!(stage.frame(2), held);
        assert_eq!(stage.across(1), CENTRE);
        assert!(stage.tiler.watches_button());
        stage.settle();
        assert_eq!(stage.across(2), CENTRE);
        assert_eq!(stage.across(1), RIGHT);
        assert!(!stage.tiler.watches_button());
    }

    #[test]
    fn dropping_a_window_on_anothers_top_edge_stacks_them_and_they_scroll_together() {
        let mut stage = Stage::one(3);
        stage.display.lock().unwrap().button = true;
        stage.display.lock().unwrap().focused = 2;
        stage.tick();
        let held = rect(300, 20, 744, 580);
        stage.display.lock().unwrap().windows[1].frame = held;
        stage.tiler.engine.track_drag(2, held);
        stage.settle();
        stage.tiler.engine.record_drop(2, held, 500, 30);
        stage.display.lock().unwrap().button = false;
        stage.settle();
        assert_eq!(stage.frame(2), rect(128, 10, 744, 286));
        assert_eq!(stage.frame(1), rect(128, 304, 744, 286));
        assert_eq!(stage.across(3), RIGHT);
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.across(3), CENTRE);
        assert_eq!(stage.across(1), LEFT);
        assert_eq!(stage.across(2), LEFT);
    }

    #[test]
    fn dragging_the_main_windows_edge_changes_how_much_the_sides_show() {
        let mut stage = Stage::one(3);
        stage.display.lock().unwrap().windows[0].frame = rect(128, 10, 704, 580);
        stage.settle();
        assert_eq!(stage.across(1), (168, 832));
    }

    #[test]
    fn resizing_a_window_that_fills_the_display_leaves_the_amount_alone() {
        let mut stage = Stage::new(
            vec![screen("A", "Main", rect(0, 0, 1000, 600), true)],
            1,
            json!({"single": "fill"}),
        );
        assert_eq!(stage.across(1), (10, 990));
        stage.display.lock().unwrap().windows[0].frame = rect(310, 10, 680, 580);
        stage.settle();
        assert_eq!(stage.across(1), (10, 990));
        assert!(stage.act(Action::Grow).is_err());
        assert!(stage.act(Action::Shrink).is_err());
        stage.open(2);
        assert_eq!(stage.across(1), LEFT);
        assert_eq!(stage.across(2), CENTRE);
    }

    #[test]
    fn a_split_main_area_centres_its_windows_together_and_raises_them() {
        let mut stage = Stage::new(
            vec![screen("A", "Main", rect(0, 0, 1000, 600), true)],
            4,
            json!({"zones": "halves"}),
        );
        assert_eq!(stage.across(1), (128, 496));
        assert_eq!(stage.across(2), (504, 872));
        stage.display.lock().unwrap().raised.clear();
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.across(2), (504, 872));
        stage.act(Action::Focus(Direction::Right)).unwrap();
        assert_eq!(stage.across(3), (128, 496));
        assert_eq!(stage.across(4), (504, 872));
        assert_eq!(stage.display.lock().unwrap().raised, [4, 3]);
    }

    #[test]
    fn leaving_scrolling_puts_split_windows_back_as_they_were() {
        use super::super::tree::Mode;
        let mut stage = Stage::new(
            vec![screen("A", "Main", rect(0, 0, 1000, 600), true)],
            3,
            json!({"zones": "top-and-bottom"}),
        );
        stage.show_desk("Code");
        let change = |stage: &mut Stage, mode| {
            stage
                .tiler
                .change_workspace_mode(&stage.screens, &stage.config, "Code", Some(mode))
                .unwrap();
            stage.settle();
        };
        change(&mut stage, Mode::Tiles);
        stage.act(Action::Join(Direction::Right)).unwrap();
        let tiles = stage.frames();
        change(&mut stage, Mode::Scrolling);
        assert_ne!(stage.frames(), tiles);
        change(&mut stage, Mode::Tiles);
        assert_eq!(stage.frames(), tiles);
    }

    #[test]
    fn the_cycle_skips_layouts_left_out_and_continues_from_one_of_them() {
        use super::super::tree::Mode;
        let mut stage = Stage::one(3);
        stage.show_desk("Code");
        stage.config.cycle_layouts = vec![Mode::Accordion, Mode::Tiles];
        for expected in [Mode::Tiles, Mode::Accordion, Mode::Tiles] {
            stage
                .tiler
                .cycle_workspace_mode(&stage.screens, &stage.config, "Code")
                .unwrap();
            assert_eq!(
                stage
                    .tiler
                    .engine
                    .current_mode(&stage.screens, &stage.config, "Code"),
                expected
            );
        }
        assert!(stage.centred().is_empty());
    }

    #[test]
    fn leaving_split_or_main_and_stack_undoes_the_groups_they_made() {
        use super::super::tree::Mode;
        for before in [Mode::Split, Mode::MainAndStack] {
            let mut stage = Stage::new(
                vec![screen("A", "Wide", rect(0, 0, 2000, 600), true)],
                4,
                json!({"zones": "halves"}),
            );
            stage.show_desk("Code");
            let mut change = |mode| {
                stage
                    .tiler
                    .change_workspace_mode(&stage.screens, &stage.config, "Code", Some(mode))
                    .unwrap();
                stage.settle();
                stage.frames()
            };
            let row = change(Mode::Tiles);
            let scrolled = change(Mode::Scrolling);
            for through in [Mode::Scrolling, Mode::Split, Mode::Accordion] {
                assert_ne!(change(before), row);
                let shown = change(through);
                if through == Mode::Scrolling {
                    assert_eq!(shown, scrolled, "after {before:?}");
                }
                for (id, frame) in change(Mode::Accordion) {
                    let place = (frame.y, frame.height);
                    assert_eq!(place, (10, 580), "{id} after {before:?}, {through:?}");
                }
                assert_eq!(change(Mode::Tiles), row, "after {before:?}, {through:?}");
            }
        }
    }

    #[test]
    fn choosing_a_layout_by_name_sets_it_and_stays_when_chosen_again() {
        use super::super::tree::Mode;
        let mut stage = Stage::one(3);
        stage.show_desk("Code");
        for mode in [Mode::Accordion, Mode::Accordion, Mode::Zones, Mode::Tiles] {
            stage
                .tiler
                .choose_workspace_mode(&stage.screens, &stage.config, "Code", mode)
                .unwrap();
            assert_eq!(
                stage
                    .tiler
                    .engine
                    .current_mode(&stage.screens, &stage.config, "Code"),
                mode
            );
        }
    }

    fn steps() -> impl Strategy<Value = Vec<u8>> {
        proptest::collection::vec(0..10u8, 1..14)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn only_a_move_past_the_edge_takes_a_window_to_another_display(
            (count, widths) in (2..7usize, proptest::collection::vec(0..900i32, 6)),
            (left, right, above) in (any::<bool>(), any::<bool>(), any::<bool>()),
            sides in prop_oneof![Just("leading"), Just("edge"), Just("fit")],
            shared in prop_oneof![Just("narrow"), Just("tuck")],
            zones in prop_oneof![
                Just("whole"), Just("top-and-bottom"), Just("halves"), Just("main-and-two")
            ],
            ends in prop_oneof![Just("space"), Just("wrap")],
            steps in steps(),
        ) {
            let main = rect(0, 0, 1000, 600);
            let mut screens = vec![screen("A", "Main", main, true)];
            let mut others = Vec::new();
            for (present, id, area) in [
                (left, "L", rect(-1200, -100, 1200, 900)),
                (right, "R", rect(1000, 50, 1400, 900)),
                (above, "U", rect(-300, -800, 1500, 700)),
            ] {
                if present {
                    others.push(area);
                    screens.push(screen(id, id, area, false));
                }
            }
            let minimums: Vec<_> = widths
                .iter()
                .take(count)
                .map(|width| (*width, width / 3))
                .collect();
            let mut stage = Stage::with_minimums(
                screens,
                &minimums,
                json!({"sides": sides, "shared": shared, "zones": zones, "ends": ends}),
            );
            for step in steps {
                let _ = match step {
                    0 | 1 => stage.act(Action::Focus(Direction::Right)),
                    2 => stage.act(Action::Focus(Direction::Left)),
                    3 => stage.act(Action::Move(Direction::Right)),
                    4 => stage.act(Action::Join(Direction::Right)),
                    5 => stage.act(Action::Shrink),
                    6 => stage.act(Action::Grow),
                    7 => stage.act(Action::Fullscreen),
                    8 => stage.act(Action::Focus(Direction::Down)),
                    _ => stage.act(Action::Next),
                };
            }
            let engine = &stage.tiler.engine;
            let crossed: BTreeSet<WindowId> = engine
                .windows
                .iter()
                .filter(|(_, tracked)| {
                    tracked
                        .tree
                        .as_deref()
                        .is_some_and(|tree| engine.desks.display(tree) != "A")
                })
                .map(|(id, _)| *id)
                .collect();
            let display = stage.display.lock().unwrap();
            for (id, frame) in &display.seen {
                if crossed.contains(id) {
                    continue;
                }
                for other in &others {
                    prop_assert_eq!(
                        frame.overlap(*other), 0,
                        "window {} at {:?} reached {:?}", id, frame, other,
                    );
                }
            }
            prop_assert!(display
                .windows
                .iter()
                .filter(|window| !crossed.contains(&window.id))
                .all(|window| window.frame.overlap(main) > 0));
        }
    }
}
