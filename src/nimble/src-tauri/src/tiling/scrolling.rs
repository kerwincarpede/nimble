use serde::{Deserialize, Serialize};

use super::TOLERANCE;
use super::actions::{
    Action, Column, Direction, LEAVES_SCROLLING, NOTHING_THERE, RESIZE_STEP, neighbour,
};
use super::animation::{AnimationConfig, Easing};
use super::dropzone;
use super::tree::{
    Child, Container, InnerGaps, Mode, Node, Orientation, Rect, Resize, WindowId, split,
};

pub const MOST_SHOWN: i32 = 40;
const DEFAULT_SHOWN: i32 = 12;
const LEAST_SHOWN: i32 = 8;
const LEAST_MAIN: i32 = 60;
const DEFAULT_DURATION_MS: u32 = 220;
const MAIN_SHARE: f64 = 0.64;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peek {
    pub left: f64,
    pub right: f64,
}

impl Peek {
    const fn all(percent: f64) -> Self {
        Self {
            left: percent,
            right: percent,
        }
    }

    fn within_limits(self) -> Self {
        Self {
            left: self.left.clamp(0.0, f64::from(MOST_SHOWN)),
            right: self.right.clamp(0.0, f64::from(MOST_SHOWN)),
        }
    }

    pub(super) fn changed_by(self, percent: f64) -> Self {
        Self {
            left: self.left + percent,
            right: self.right + percent,
        }
        .within_limits()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "`peek` must be a whole number, or whole numbers for `left` and `right`"
)]
pub enum PeekInput {
    All(#[schemars(range(min = 0, max = 40))] i32),
    Sides {
        #[schemars(range(min = 0, max = 40))]
        #[serde(skip_serializing_if = "Option::is_none")]
        left: Option<i32>,
        #[schemars(range(min = 0, max = 40))]
        #[serde(skip_serializing_if = "Option::is_none")]
        right: Option<i32>,
    },
}

impl PeekInput {
    pub(super) fn resolve(self, fallback: Peek) -> Peek {
        match self {
            Self::All(percent) => Peek::all(f64::from(percent)),
            Self::Sides { left, right } => Peek {
                left: left.map_or(fallback.left, f64::from),
                right: right.map_or(fallback.right, f64::from),
            },
        }
        .within_limits()
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Sides {
    #[default]
    Leading,
    Edge,
    Fit,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Shared {
    #[default]
    Narrow,
    Tuck,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum MainZones {
    #[default]
    Whole,
    TopAndBottom,
    Halves,
    MainAndTwo,
}

impl MainZones {
    fn capacity(self) -> usize {
        match self {
            Self::Whole => 1,
            Self::TopAndBottom | Self::Halves => 2,
            Self::MainAndTwo => 3,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Ends {
    #[default]
    Space,
    Wrap,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Single {
    #[default]
    Centre,
    Fill,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ScrollingConfig {
    pub peek: PeekInput,
    pub sides: Sides,
    pub shared: Shared,
    pub zones: MainZones,
    pub ends: Ends,
    pub single: Single,
    pub animate: bool,
    #[schemars(range(min = 0, max = 500))]
    pub duration: u32,
}

impl Default for ScrollingConfig {
    fn default() -> Self {
        Self {
            peek: PeekInput::All(DEFAULT_SHOWN),
            sides: Sides::default(),
            shared: Shared::default(),
            zones: MainZones::default(),
            ends: Ends::default(),
            single: Single::default(),
            animate: true,
            duration: DEFAULT_DURATION_MS,
        }
    }
}

impl ScrollingConfig {
    pub fn animation(&self, easing: Easing) -> AnimationConfig {
        AnimationConfig {
            retile: self.animate,
            duration: self.duration,
            easing,
        }
    }

    pub fn peek_for(&self, display: Option<PeekInput>) -> Peek {
        let everywhere = self.peek.resolve(Peek::all(f64::from(DEFAULT_SHOWN)));
        display.map_or(everywhere, |own| own.resolve(everywhere))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct DisplayScrolling {
    pub peek: Option<PeekInput>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: WindowId,
    pub frame: Rect,
    pub waiting: bool,
    pub trial: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Focus(WindowId),
    Changed,
    Balanced,
    Show(Peek),
    SettingsWidth,
}

pub struct Strip<'a> {
    pub axis: Orientation,
    pub work: Rect,
    pub area: Rect,
    pub inner: InnerGaps,
    pub padding: i32,
    pub others: Vec<Rect>,
    pub peek: Peek,
    pub settings: Peek,
    pub full: Option<WindowId>,
    pub config: &'a ScrollingConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    start: i32,
    end: i32,
}

impl Span {
    fn of(rect: Rect, axis: Orientation) -> Self {
        match axis {
            Orientation::Horizontal => Self {
                start: rect.x,
                end: rect.x + rect.width,
            },
            Orientation::Vertical => Self {
                start: rect.y,
                end: rect.y + rect.height,
            },
        }
    }

    fn length(self) -> i32 {
        self.end - self.start
    }

    fn on(self, rect: Rect, axis: Orientation) -> Rect {
        match axis {
            Orientation::Horizontal => Rect {
                x: self.start,
                width: self.length(),
                ..rect
            },
            Orientation::Vertical => Rect {
                y: self.start,
                height: self.length(),
                ..rect
            },
        }
    }
}

fn along(axis: Orientation, (width, height): (i32, i32)) -> i32 {
    match axis {
        Orientation::Horizontal => width,
        Orientation::Vertical => height,
    }
}

fn inside(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn windows_of(node: &Node) -> Vec<WindowId> {
    match node {
        Node::Window(id) => vec![*id],
        Node::Container(group) => group.windows(),
    }
}

fn holds(node: &Node, id: WindowId) -> bool {
    match node {
        Node::Window(window) => *window == id,
        Node::Container(group) => group.holds(id),
    }
}

pub fn group_of(tree: &Container, id: WindowId) -> Option<usize> {
    tree.children
        .iter()
        .position(|child| holds(&child.node, id))
}

pub fn group_windows(tree: &Container, index: usize) -> Vec<WindowId> {
    tree.children
        .get(index)
        .map(|child| windows_of(&child.node))
        .unwrap_or_default()
}

impl Strip<'_> {
    fn gap(&self) -> i32 {
        along(self.axis, (self.inner.horizontal, self.inner.vertical))
    }

    fn fills(&self, groups: usize) -> bool {
        groups <= 1 && self.config.single == Single::Fill
    }

    fn parts(&self, groups: usize) -> Parts {
        self.parts_with(self.peek, groups)
    }

    fn parts_with(&self, peek: Peek, groups: usize) -> Parts {
        let (work, area) = (
            Span::of(self.work, self.axis),
            Span::of(self.area, self.axis),
        );
        let whole = Parts {
            main: area,
            before: false,
            after: false,
        };
        if self.fills(groups) {
            return whole;
        }
        let points = |percent: f64| (f64::from(work.length()) * percent / 100.0).round() as i32;
        let (left, right) = (points(peek.left), points(peek.right));
        let before = left > area.start - work.start + LEAST_SHOWN;
        let after = right > work.end - area.end + LEAST_SHOWN;
        let main = Span {
            start: if before {
                work.start + left + self.gap()
            } else {
                area.start
            },
            end: if after {
                work.end - right - self.gap()
            } else {
                area.end
            },
        };
        if main.length() < LEAST_MAIN {
            return whole;
        }
        Parts {
            main,
            before,
            after,
        }
    }

    pub fn main_area(&self, groups: usize) -> Rect {
        self.parts(groups).main.on(self.area, self.axis)
    }

    fn group_frames(
        &self,
        node: &Node,
        area: Rect,
        focus: Option<WindowId>,
    ) -> Vec<(WindowId, Rect)> {
        match node {
            Node::Window(id) => vec![(*id, area)],
            Node::Container(group) => group.frames(area, self.inner, self.padding, focus),
        }
    }

    fn stacked_frames(&self, node: &Node, area: Rect) -> Vec<(WindowId, Rect)> {
        let windows = windows_of(node);
        let across = self.axis.opposite();
        let whole = Span::of(area, across);
        let gap = along(across, (self.inner.horizontal, self.inner.vertical));
        split(whole.length(), gap, &vec![1.0; windows.len()])
            .into_iter()
            .zip(windows)
            .map(|((offset, length), id)| {
                let start = whole.start + offset;
                let part = Span {
                    start,
                    end: start + length,
                };
                (id, part.on(area, across))
            })
            .collect()
    }

    fn beside(&self, groups: usize, centre: usize, after: bool) -> Option<usize> {
        if self.config.ends == Ends::Wrap && groups > 2 {
            return Some(if after {
                (centre + 1) % groups
            } else {
                (centre + groups - 1) % groups
            });
        }
        if after {
            (centre + 1 < groups).then_some(centre + 1)
        } else {
            centre.checked_sub(1)
        }
    }

    fn next_group(&self, groups: usize, centre: usize, after: bool) -> Option<usize> {
        if self.config.ends == Ends::Wrap && groups > 1 {
            return Some(if after {
                (centre + 1) % groups
            } else {
                (centre + groups - 1) % groups
            });
        }
        self.beside(groups, centre, after)
    }

    fn clear(&self, frame: Rect) -> bool {
        self.others.iter().all(|other| frame.overlap(*other) == 0)
    }

    pub fn frames(
        &self,
        tree: &Container,
        focus: Option<WindowId>,
        least: &dyn Fn(WindowId) -> (i32, i32),
        reach: &dyn Fn(WindowId) -> (i32, i32),
    ) -> Vec<Place> {
        let groups = tree.children.len();
        if groups == 0 {
            return Vec::new();
        }
        let centre = focus.and_then(|id| group_of(tree, id)).unwrap_or(0);
        let parts = self.parts(groups);
        let main = parts.main.on(self.area, self.axis);
        let mut full = false;
        let covers: Vec<(WindowId, Rect)> = self
            .group_frames(&tree.children[centre].node, main, focus)
            .into_iter()
            .map(|(id, frame)| {
                if self.full == Some(id) {
                    full = true;
                    return (id, self.area);
                }
                (id, super::zones::fit_minimum(frame, self.area, least(id)))
            })
            .collect();
        let scene = Scene {
            strip: self,
            main,
            covers: covers.iter().map(|(_, frame)| *frame).collect(),
            least,
            reach,
        };
        let mut places: Vec<Place> = covers
            .into_iter()
            .map(|(id, frame)| Place {
                id,
                frame,
                waiting: false,
                trial: false,
            })
            .collect();
        let before = self
            .beside(groups, centre, false)
            .filter(|_| parts.before && !full);
        let after = self
            .beside(groups, centre, true)
            .filter(|_| parts.after && !full);
        for (index, child) in tree.children.iter().enumerate() {
            if index == centre {
                continue;
            }
            if Some(index) == after {
                scene.place_after(&child.node, &mut places);
            } else if Some(index) == before {
                scene.place_before(&child.node, &mut places);
            } else {
                scene.place_waiting(&child.node, &mut places);
            }
        }
        for place in &mut places {
            scene.keep_in_reach(place);
        }
        places
    }

    pub fn make_room(&self, tree: &mut Container, least: &dyn Fn(WindowId) -> (i32, i32)) {
        let main = self.main_area(tree.children.len());
        for child in &mut tree.children {
            if let Node::Container(group) = &mut child.node {
                group.make_room(main, self.inner, self.padding, least);
            }
        }
    }

    fn neighbour_in_group(
        &self,
        tree: &Container,
        group: usize,
        id: WindowId,
        direction: Direction,
    ) -> Option<WindowId> {
        let main = self.main_area(tree.children.len());
        let frames = self.group_frames(&tree.children[group].node, main, Some(id));
        neighbour(&frames, id, direction)
    }

    fn neighbour_in_strip(
        &self,
        tree: &Container,
        group: usize,
        id: WindowId,
        direction: Direction,
    ) -> Option<(usize, WindowId)> {
        let axis = self.axis;
        let after = match (axis, direction) {
            (Orientation::Horizontal, Direction::Right)
            | (Orientation::Vertical, Direction::Down) => true,
            (Orientation::Horizontal, Direction::Left) | (Orientation::Vertical, Direction::Up) => {
                false
            }
            _ => return None,
        };
        let groups = tree.children.len();
        let next = self.next_group(groups, group, after)?;
        let main = self.main_area(groups);
        let span = Span::of(main, axis);
        let distance = (span.length() + self.gap()) * if after { 1 } else { -1 };
        let there = Span {
            start: span.start + distance,
            end: span.end + distance,
        };
        let mut frames = self.group_frames(&tree.children[next].node, there.on(main, axis), None);
        let first = frames.first()?.0;
        let own = self
            .group_frames(&tree.children[group].node, main, Some(id))
            .into_iter()
            .find(|(window, _)| *window == id)?;
        frames.push(own);
        Some((next, neighbour(&frames, id, direction).unwrap_or(first)))
    }

    pub fn edit(&self, tree: &mut Container, action: Action, id: WindowId) -> Result<Edit, String> {
        let group = group_of(tree, id).ok_or("Focus a tiled window first.")?;
        let nothing_there = || NOTHING_THERE.to_owned();
        Ok(match action {
            Action::Next | Action::Previous => {
                let ids = tree.windows();
                let index = ids.iter().position(|window| *window == id).unwrap_or(0);
                let step = if action == Action::Next {
                    1
                } else {
                    ids.len() - 1
                };
                Edit::Focus(ids[(index + step) % ids.len()])
            }
            Action::Focus(direction) => Edit::Focus(
                self.neighbour_in_group(tree, group, id, direction)
                    .or_else(|| {
                        self.neighbour_in_strip(tree, group, id, direction)
                            .map(|(_, window)| window)
                    })
                    .ok_or_else(nothing_there)?,
            ),
            Action::Move(direction) => {
                if let Some(other) = self.neighbour_in_group(tree, group, id, direction) {
                    dropzone::swap(tree, None, id, other);
                } else {
                    let (next, _) = self
                        .neighbour_in_strip(tree, group, id, direction)
                        .filter(|(next, _)| *next != group)
                        .ok_or_else(nothing_there)?;
                    tree.children.swap(group, next);
                }
                Edit::Changed
            }
            Action::Join(direction) => {
                let other = self
                    .neighbour_in_group(tree, group, id, direction)
                    .or_else(|| {
                        self.neighbour_in_strip(tree, group, id, direction)
                            .map(|(_, window)| window)
                    })
                    .filter(|other| *other != id)
                    .ok_or_else(nothing_there)?;
                tree.join(id, other, self.axis);
                Edit::Changed
            }
            Action::Balance => {
                tree.balance();
                if self.config.zones == MainZones::MainAndTwo {
                    for child in &mut tree.children {
                        restore_main_share(&mut child.node);
                    }
                }
                Edit::Balanced
            }
            Action::Flatten => {
                regroup(tree, self.config.zones);
                Edit::Changed
            }
            Action::Grow | Action::Shrink if self.fills(tree.children.len()) => {
                return Err("The window already fills the display.".into());
            }
            Action::Grow => Edit::Show(self.shown_less(RESIZE_STEP, tree.children.len())?),
            Action::Shrink => Edit::Show(self.shown_less(-RESIZE_STEP, tree.children.len())?),
            Action::Column(column) => self.edit_column(tree, column, group, id)?,
            Action::Layout => return Err(LEAVES_SCROLLING.into()),
            _ => return Err("This command does not edit the layout.".into()),
        })
    }

    fn edit_column(
        &self,
        tree: &mut Container,
        column: Column,
        group: usize,
        id: WindowId,
    ) -> Result<Edit, String> {
        let groups = tree.children.len();
        let sized = || {
            if self.fills(groups) {
                Err("The window already fills the display.".to_owned())
            } else {
                Ok(())
            }
        };
        Ok(match column {
            Column::TakeIn => {
                let next = self
                    .beside(groups, group, true)
                    .or_else(|| self.beside(groups, group, false))
                    .ok_or("There is no other column to take a window from.")?;
                let (Some(&other), Some(&anchor)) = (
                    group_windows(tree, next).first(),
                    group_windows(tree, group).last(),
                ) else {
                    return Err("There is no other column to take a window from.".into());
                };
                tree.remove(other, self.axis);
                insert_in_group(tree, anchor, other, true, self.axis.opposite());
                Edit::Changed
            }
            Column::TakeOut => {
                let mate = group_windows(tree, group)
                    .into_iter()
                    .find(|window| *window != id)
                    .ok_or("This window already has its own column.")?;
                tree.remove(id, self.axis);
                insert_group(tree, mate, id, true);
                Edit::Changed
            }
            Column::CycleWidth => {
                sized()?;
                const NARROWEST: f64 = 25.0;
                const TWO_THIRDS: f64 = 100.0 / 6.0;
                let near = |one: f64, other: f64| (one - other).abs() <= 0.5;
                let shown = self.peek.left.max(self.peek.right);
                let settings = self.settings.left.max(self.settings.right);
                let next = if self.peek == self.settings || shown < TWO_THIRDS - 0.5 {
                    if near(settings, NARROWEST) {
                        TWO_THIRDS
                    } else {
                        NARROWEST
                    }
                } else if near(shown, TWO_THIRDS) {
                    settings
                } else {
                    TWO_THIRDS
                };
                if near(next, settings) {
                    Edit::SettingsWidth
                } else {
                    Edit::Show(Peek::all(next))
                }
            }
            Column::Maximise => {
                sized()?;
                if self.peek == Peek::all(0.0) {
                    Edit::SettingsWidth
                } else {
                    Edit::Show(Peek::all(0.0))
                }
            }
            Column::Centre if self.peek.left != self.peek.right => {
                Edit::Show(Peek::all((self.peek.left + self.peek.right) / 2.0))
            }
            Column::Centre => Edit::Focus(id),
        })
    }

    fn shown_less(&self, points: f64, groups: usize) -> Result<Peek, String> {
        let length = f64::from(Span::of(self.work, self.axis).length().max(1));
        let main = self.parts(groups).main;
        let mut peek = self.peek;
        loop {
            let next = peek.changed_by(-points / 2.0 * 100.0 / length);
            if next == peek {
                break;
            }
            peek = next;
            if self.parts_with(peek, groups).main != main {
                return Ok(peek);
            }
        }
        if points > 0.0 {
            Err("The main window can’t grow any more.".into())
        } else {
            Err("The side windows already show as much as they can.".into())
        }
    }

    pub fn resize(
        &self,
        tree: &mut Container,
        id: WindowId,
        from: Rect,
        to: Rect,
        minimum: &dyn Fn(WindowId) -> (i32, i32),
    ) -> Option<Peek> {
        let main = self.main_area(tree.children.len());
        let group = group_of(tree, id)?;
        if let Node::Container(group) = &mut tree.children[group].node {
            group.resize(&Resize {
                area: main,
                inner: self.inner,
                padding: self.padding,
                id,
                from,
                to,
                minimum,
            });
        }
        if self.fills(tree.children.len()) {
            return None;
        }
        let axis = self.axis;
        let (span, work) = (Span::of(main, axis), Span::of(self.work, axis));
        let (old, new) = (Span::of(from, axis), Span::of(to, axis));
        let moved = |edge: i32, before: i32, after: i32| {
            (before - edge).abs() <= TOLERANCE && (after - before).abs() > TOLERANCE
        };
        let percent = |points: i32| f64::from(points) * 100.0 / f64::from(work.length().max(1));
        let left = moved(span.start, old.start, new.start)
            .then(|| percent(new.start - self.gap() - work.start));
        let right =
            moved(span.end, old.end, new.end).then(|| percent(work.end - self.gap() - new.end));
        let linked = self.peek.left == self.peek.right;
        let peek = match (left, right) {
            (None, None) => return None,
            (Some(left), Some(right)) => Peek { left, right },
            (Some(one), None) | (None, Some(one)) if linked => Peek::all(one),
            (left, right) => Peek {
                left: left.unwrap_or(self.peek.left),
                right: right.unwrap_or(self.peek.right),
            },
        };
        Some(peek.within_limits())
    }
}

#[derive(Clone, Copy)]
struct Parts {
    main: Span,
    before: bool,
    after: bool,
}

struct Scene<'a> {
    strip: &'a Strip<'a>,
    main: Rect,
    covers: Vec<Rect>,
    least: &'a dyn Fn(WindowId) -> (i32, i32),
    reach: &'a dyn Fn(WindowId) -> (i32, i32),
}

impl Scene<'_> {
    fn place_waiting(&self, node: &Node, places: &mut Vec<Place>) {
        for (id, frame) in self.strip.group_frames(node, self.main, None) {
            places.push(self.behind(id, frame));
        }
    }

    fn behind(&self, id: WindowId, own: Rect) -> Place {
        let least = (self.least)(id);
        let wanted = Rect {
            width: own.width.max(least.0),
            height: own.height.max(least.1),
            ..own
        };
        let frame = if self.covers.iter().any(|cover| inside(*cover, wanted)) {
            wanted
        } else {
            let cover = self
                .covers
                .iter()
                .copied()
                .max_by_key(|cover| i64::from(cover.width) * i64::from(cover.height))
                .unwrap_or(self.main);
            self.within_area(Rect {
                x: cover.x,
                y: cover.y,
                width: own.width.min(cover.width).max(least.0),
                height: own.height.min(cover.height).max(least.1),
            })
        };
        Place {
            id,
            frame,
            waiting: true,
            trial: false,
        }
    }

    fn keep_in_reach(&self, place: &mut Place) {
        let reach = (self.reach)(place.id);
        let frame = place.frame;
        if reach.0 <= frame.width + TOLERANCE && reach.1 <= frame.height + TOLERANCE {
            return;
        }
        let furthest = Rect {
            width: frame.width.max(reach.0),
            height: frame.height.max(reach.1),
            ..frame
        };
        if self.strip.clear(furthest) || !self.strip.clear(frame) {
            return;
        }
        let safe = self.within_area(furthest);
        place.frame = Rect {
            x: safe.x.min(frame.x),
            y: safe.y.min(frame.y),
            ..frame
        };
        place.trial = true;
    }

    fn within_area(&self, frame: Rect) -> Rect {
        let area = self.strip.area;
        Rect {
            x: frame.x.min(area.x + area.width - frame.width).max(area.x),
            y: frame.y.min(area.y + area.height - frame.height).max(area.y),
            ..frame
        }
    }

    fn place_before(&self, node: &Node, places: &mut Vec<Place>) {
        let strip = self.strip;
        let axis = strip.axis;
        let (main, area) = (Span::of(self.main, axis), Span::of(strip.area, axis));
        let natural = Span {
            start: main.start - strip.gap() - main.length(),
            end: main.start - strip.gap(),
        };
        match strip.config.sides {
            Sides::Fit => {
                let room = Span {
                    start: area.start,
                    end: main.start - strip.gap(),
                };
                for (id, frame) in strip.stacked_frames(node, room.on(strip.area, axis)) {
                    let least = (self.least)(id);
                    let part = Span::of(frame, axis);
                    let length = part.length().max(along(axis, least));
                    let frame = Span {
                        start: part.start,
                        end: part.start + length,
                    }
                    .on(frame, axis);
                    places.push(self.shown(id, frame));
                }
            }
            Sides::Edge
                if axis == Orientation::Horizontal && strip.clear(natural.on(strip.area, axis)) =>
            {
                self.place_off_edge(node, natural, false, places);
            }
            Sides::Edge | Sides::Leading => {
                let start = natural.start.max(area.start);
                self.place_tucked(
                    node,
                    Span {
                        start,
                        end: start + main.length(),
                    },
                    false,
                    places,
                );
            }
        }
    }

    fn place_after(&self, node: &Node, places: &mut Vec<Place>) {
        let strip = self.strip;
        let axis = strip.axis;
        let (main, area) = (Span::of(self.main, axis), Span::of(strip.area, axis));
        let natural = Span {
            start: main.end + strip.gap(),
            end: main.end + strip.gap() + main.length(),
        };
        let reach = windows_of(node)
            .into_iter()
            .map(|id| along(axis, (self.least)(id)))
            .max()
            .unwrap_or_default();
        let clear = strip.clear(
            Span {
                start: natural.start,
                end: natural.end.max(area.end) + reach,
            }
            .on(strip.area, axis),
        );
        let room = area.end - natural.start;
        match (strip.config.sides, strip.config.shared) {
            (Sides::Fit, _) => self.place_narrowed(node, room, clear, places),
            _ if clear => self.place_off_edge(node, natural, true, places),
            (_, Shared::Narrow) => {
                self.place_narrowed(node, room.min(main.length()), false, places);
            }
            (_, Shared::Tuck) => {
                let end = natural.end.min(area.end);
                self.place_tucked(
                    node,
                    Span {
                        start: end - main.length(),
                        end,
                    },
                    true,
                    places,
                );
            }
        }
    }

    fn place_off_edge(&self, node: &Node, span: Span, after: bool, places: &mut Vec<Place>) {
        let strip = self.strip;
        let axis = strip.axis;
        let work = Span::of(strip.work, axis);
        let there = strip.group_frames(node, span.on(strip.area, axis), None);
        let home = strip.group_frames(node, self.main, None);
        for ((id, frame), (_, own)) in there.into_iter().zip(home) {
            let part = Span::of(frame, axis);
            let in_view = if after {
                part.start + LEAST_SHOWN <= work.end
            } else {
                part.end - LEAST_SHOWN >= work.start
            };
            places.push(if in_view {
                let length = part.length().max(along(axis, (self.least)(id)));
                let whole = Span {
                    start: part.start,
                    end: part.start + length,
                };
                self.shown(id, whole.on(frame, axis))
            } else {
                self.behind(id, own)
            });
        }
    }

    fn place_tucked(&self, node: &Node, span: Span, after: bool, places: &mut Vec<Place>) {
        let strip = self.strip;
        let axis = strip.axis;
        let main = Span::of(self.main, axis);
        let there = strip.group_frames(node, span.on(strip.area, axis), None);
        let home = strip.group_frames(node, self.main, None);
        for ((id, frame), (_, own)) in there.into_iter().zip(home) {
            let part = Span::of(frame, axis);
            let in_view = if after {
                part.end - LEAST_SHOWN >= main.end + strip.gap()
            } else {
                part.start + LEAST_SHOWN <= main.start - strip.gap()
            };
            places.push(if in_view {
                let least = along(axis, (self.least)(id));
                self.shown(id, self.within_area(self.trimmed(frame, after, least)))
            } else {
                self.behind(id, own)
            });
        }
    }

    fn trimmed(&self, frame: Rect, after: bool, least: i32) -> Rect {
        let axis = self.strip.axis;
        let (part, main) = (Span::of(frame, axis), Span::of(self.main, axis));
        let mut edges: Vec<i32> = self
            .covers
            .iter()
            .map(|cover| {
                let cover = Span::of(*cover, axis);
                if after { cover.start } else { cover.end }
            })
            .collect();
        if after {
            edges.retain(|edge| *edge > part.start && *edge < main.end);
            edges.push(part.start);
            edges.sort_unstable();
            edges.push(main.end);
        } else {
            edges.retain(|edge| *edge < part.end && *edge > main.start);
            edges.push(part.end);
            edges.sort_unstable_by_key(|edge| std::cmp::Reverse(*edge));
            edges.push(main.start);
        }
        let cut = |edge: i32| {
            if after {
                Span {
                    start: edge.min(part.end - least),
                    end: part.end,
                }
            } else {
                Span {
                    start: part.start,
                    end: edge.max(part.start + least),
                }
            }
            .on(frame, axis)
        };
        edges
            .into_iter()
            .map(cut)
            .find(|frame| self.covered(*frame))
            .unwrap_or_else(|| cut(if after { main.end } else { main.start }))
    }

    fn covered(&self, frame: Rect) -> bool {
        let under = frame.overlap(self.main);
        let hidden: i64 = self
            .covers
            .iter()
            .map(|cover| frame.overlap(cover.shared(self.main)))
            .sum();
        hidden >= under
    }

    fn place_narrowed(&self, node: &Node, room: i32, clear: bool, places: &mut Vec<Place>) {
        let strip = self.strip;
        let axis = strip.axis;
        let (main, area) = (Span::of(self.main, axis), Span::of(strip.area, axis));
        let beside = Span {
            start: main.end + strip.gap(),
            end: main.end + strip.gap() + room,
        };
        for (id, frame) in strip.stacked_frames(node, beside.on(strip.area, axis)) {
            let length = room.max(along(axis, (self.least)(id)));
            if !clear && along(axis, (self.reach)(id)) > length + TOLERANCE {
                let trial = Span {
                    start: main.start,
                    end: main.start + room,
                };
                places.push(Place {
                    id,
                    frame: trial.on(frame, axis),
                    waiting: true,
                    trial: true,
                });
                continue;
            }
            let start = beside.start.min(area.end - length);
            let frame = Span {
                start,
                end: start + length,
            }
            .on(frame, axis);
            places.push(self.shown(id, frame));
        }
    }

    fn shown(&self, id: WindowId, frame: Rect) -> Place {
        let axis = self.strip.axis.opposite();
        let (part, area) = (Span::of(frame, axis), Span::of(self.strip.area, axis));
        let least = along(axis, (self.least)(id));
        let frame = if least > part.length() {
            let start = (part.start + part.length() / 2 - least / 2)
                .min(area.end - least)
                .max(area.start);
            Span {
                start,
                end: start + least,
            }
            .on(frame, axis)
        } else {
            frame
        };
        Place {
            id,
            frame,
            waiting: false,
            trial: false,
        }
    }
}

fn child(node: Node, weight: f64) -> Child {
    Child { node, weight }
}

fn row(ids: &[WindowId], orientation: Orientation) -> Container {
    Container {
        orientation: Some(orientation),
        mode: Mode::Tiles,
        children: ids.iter().map(|&id| child(Node::Window(id), 1.0)).collect(),
    }
}

fn arranged(ids: &[WindowId], zones: MainZones) -> Node {
    if let [only] = ids {
        return Node::Window(*only);
    }
    Node::Container(match zones {
        MainZones::Whole | MainZones::TopAndBottom => row(ids, Orientation::Vertical),
        MainZones::Halves => row(ids, Orientation::Horizontal),
        MainZones::MainAndTwo => Container {
            orientation: Some(Orientation::Horizontal),
            mode: Mode::Tiles,
            children: vec![
                child(Node::Window(ids[0]), MAIN_SHARE),
                child(
                    match &ids[1..] {
                        [only] => Node::Window(*only),
                        rest => Node::Container(row(rest, Orientation::Vertical)),
                    },
                    1.0 - MAIN_SHARE,
                ),
            ],
        },
    })
}

fn restore_main_share(node: &mut Node) {
    if let Node::Container(group) = node
        && group.orientation == Some(Orientation::Horizontal)
        && let [main, rest] = group.children.as_mut_slice()
        && matches!(main.node, Node::Window(_))
    {
        main.weight = MAIN_SHARE;
        rest.weight = 1.0 - MAIN_SHARE;
    }
}

pub fn regroup(tree: &mut Container, zones: MainZones) {
    tree.children = tree
        .windows()
        .chunks(zones.capacity())
        .map(|ids| child(arranged(ids, zones), 1.0))
        .collect();
}

pub fn admit(tree: &mut Container, ids: &[WindowId], beside: Option<WindowId>, zones: MainZones) {
    let mut group = beside.and_then(|id| group_of(tree, id));
    for &id in ids {
        if let Some(index) = group {
            let mut windows = group_windows(tree, index);
            if windows.len() < zones.capacity() {
                windows.push(id);
                tree.children[index].node = arranged(&windows, zones);
                continue;
            }
        }
        let index = group.map_or(tree.children.len(), |index| index + 1);
        tree.children.insert(index, child(Node::Window(id), 1.0));
        group = Some(index);
    }
}

pub fn successor(tree: &Container, id: WindowId) -> Option<WindowId> {
    let group = group_of(tree, id)?;
    let mates = group_windows(tree, group);
    if mates.len() > 1 {
        let index = mates.iter().position(|window| *window == id)?;
        return mates
            .get(index + 1)
            .or_else(|| mates.get(index.checked_sub(1)?))
            .copied();
    }
    let next = if group + 1 < tree.children.len() {
        group + 1
    } else {
        group.checked_sub(1)?
    };
    group_windows(tree, next).first().copied()
}

pub fn group_orientation(tree: &Container, index: usize) -> Option<Orientation> {
    match &tree.children.get(index)?.node {
        Node::Window(_) => None,
        Node::Container(group) => group.orientation,
    }
}

pub fn insert_group(tree: &mut Container, anchor: WindowId, id: WindowId, after: bool) -> bool {
    let Some(index) = group_of(tree, anchor) else {
        return false;
    };
    tree.children
        .insert(index + usize::from(after), child(Node::Window(id), 1.0));
    true
}

pub fn insert_in_group(
    tree: &mut Container,
    anchor: WindowId,
    id: WindowId,
    after: bool,
    orientation: Orientation,
) -> bool {
    let Some(index) = group_of(tree, anchor) else {
        return false;
    };
    if matches!(tree.children[index].node, Node::Container(_)) {
        return tree.insert_beside(anchor, id, after);
    }
    let pair = if after { [anchor, id] } else { [id, anchor] };
    tree.children[index].node = Node::Container(row(&pair, orientation));
    true
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const WORK: Rect = Rect {
        x: 0,
        y: 38,
        width: 1000,
        height: 600,
    };

    fn row_of(count: WindowId) -> Container {
        let mut tree = Container {
            mode: Mode::Scrolling,
            ..Container::default()
        };
        tree.insert_all(&(1..=count).collect::<Vec<_>>());
        tree
    }

    fn strip<'a>(config: &'a ScrollingConfig, others: &[Rect]) -> Strip<'a> {
        Strip {
            axis: Orientation::automatic(WORK),
            work: WORK,
            area: Rect {
                x: 10,
                y: 48,
                width: 980,
                height: 580,
            },
            inner: InnerGaps::all(8),
            padding: 30,
            others: others.to_vec(),
            peek: config.peek_for(None),
            settings: config.peek_for(None),
            full: None,
            config,
        }
    }

    fn place(strip: &Strip, tree: &Container, focus: WindowId, id: WindowId) -> Place {
        strip
            .frames(tree, Some(focus), &|_| (0, 0), &|_| (0, 0))
            .into_iter()
            .find(|place| place.id == id)
            .unwrap()
    }

    fn across(strip: &Strip, tree: &Container, focus: WindowId, id: WindowId) -> (i32, i32) {
        let frame = place(strip, tree, focus, id).frame;
        (frame.x, frame.x + frame.width)
    }

    const ON_THE_RIGHT: Rect = Rect {
        x: 1000,
        y: 0,
        width: 1000,
        height: 800,
    };

    fn edit(strip: &Strip, tree: &mut Container, column: Column, id: WindowId) -> Edit {
        strip
            .edit(tree, Action::Column(column), id)
            .expect("the column changes")
    }

    #[test]
    fn a_column_takes_in_the_next_window_and_gives_it_its_own_column_again() {
        let config = ScrollingConfig::default();
        let strip = strip(&config, &[]);
        let mut tree = row_of(3);
        assert!(matches!(
            edit(&strip, &mut tree, Column::TakeIn, 1),
            Edit::Changed
        ));
        assert_eq!(tree.children.len(), 2);
        assert_eq!(group_windows(&tree, 0), vec![1, 2]);
        edit(&strip, &mut tree, Column::TakeOut, 2);
        assert_eq!(tree.children.len(), 3);
        assert_eq!(tree.windows(), vec![1, 2, 3]);
        assert!(
            strip
                .edit(&mut tree, Action::Column(Column::TakeOut), 2)
                .is_err()
        );
    }

    #[test]
    fn a_column_steps_through_widths_and_back_from_the_full_display() {
        let config = ScrollingConfig::default();
        let mut strip = strip(&config, &[]);
        let mut tree = row_of(3);
        let mut seen = Vec::new();
        for _ in 0..3 {
            match edit(&strip, &mut tree, Column::CycleWidth, 2) {
                Edit::Show(peek) => {
                    seen.push(peek.left.round() as i32);
                    strip.peek = peek;
                }
                Edit::SettingsWidth => {
                    seen.push(-1);
                    strip.peek = config.peek_for(None);
                }
                _ => panic!("the width changes"),
            }
        }
        assert_eq!(seen, [25, 17, -1]);
        assert!(matches!(
            edit(&strip, &mut tree, Column::Maximise, 2),
            Edit::Show(peek) if peek == Peek::all(0.0)
        ));
        strip.peek = Peek::all(0.0);
        assert!(matches!(
            edit(&strip, &mut tree, Column::Maximise, 2),
            Edit::SettingsWidth
        ));
    }

    #[test]
    fn centring_a_column_evens_out_its_sides_and_brings_it_back() {
        let config = ScrollingConfig::default();
        let mut strip = strip(&config, &[]);
        let mut tree = row_of(3);
        strip.peek = Peek {
            left: 20.0,
            right: 4.0,
        };
        assert!(matches!(
            edit(&strip, &mut tree, Column::Centre, 2),
            Edit::Show(peek) if peek == Peek::all(12.0)
        ));
        strip.peek = Peek::all(12.0);
        assert!(matches!(
            edit(&strip, &mut tree, Column::Centre, 2),
            Edit::Focus(2)
        ));
        assert_eq!(tree.windows(), vec![1, 2, 3]);
    }

    #[test]
    fn both_side_windows_show_their_left_side_and_the_rest_wait_behind() {
        let config = ScrollingConfig::default();
        let (strip, tree) = (strip(&config, &[]), row_of(5));
        assert_eq!(across(&strip, &tree, 3, 3), (128, 872));
        assert_eq!(across(&strip, &tree, 3, 2), (10, 754));
        assert_eq!(across(&strip, &tree, 3, 4), (880, 1624));
        for id in [1, 5] {
            let place = place(&strip, &tree, 3, id);
            assert!(place.waiting);
            assert_eq!((place.frame.x, place.frame.width), (128, 744));
        }
    }

    #[test]
    fn a_display_on_the_right_narrows_or_tucks_the_next_window() {
        let narrow = ScrollingConfig::default();
        let tuck = ScrollingConfig {
            shared: Shared::Tuck,
            ..ScrollingConfig::default()
        };
        let tree = row_of(3);
        assert_eq!(
            across(&strip(&narrow, &[ON_THE_RIGHT]), &tree, 2, 3),
            (880, 990)
        );
        assert_eq!(
            across(&strip(&tuck, &[ON_THE_RIGHT]), &tree, 2, 3),
            (246, 990)
        );
        let strip = strip(&narrow, &[ON_THE_RIGHT]);
        let stubborn = strip.frames(&tree, Some(2), &|_| (400, 0), &|_| (0, 0));
        let right = stubborn.iter().find(|place| place.id == 3).unwrap().frame;
        assert_eq!((right.x, right.x + right.width), (590, 990));
    }

    #[test]
    fn an_untried_width_is_tried_behind_the_main_window_first() {
        let config = ScrollingConfig::default();
        let (strip, tree) = (strip(&config, &[ON_THE_RIGHT]), row_of(3));
        let places = strip.frames(&tree, Some(2), &|_| (0, 0), &|_| (744, 580));
        let right = places.iter().find(|place| place.id == 3).unwrap();
        assert!(right.waiting && right.trial);
        assert_eq!((right.frame.x, right.frame.width), (128, 110));
    }

    #[test]
    fn the_other_side_choices_run_off_or_fit() {
        let edge = ScrollingConfig {
            sides: Sides::Edge,
            ..ScrollingConfig::default()
        };
        let fit = ScrollingConfig {
            sides: Sides::Fit,
            ..ScrollingConfig::default()
        };
        let tree = row_of(3);
        let alone = strip(&edge, &[]);
        assert_eq!(across(&alone, &tree, 2, 1), (-624, 120));
        assert_eq!(across(&alone, &tree, 2, 3), (880, 1624));
        let on_the_left = Rect {
            x: -1000,
            ..ON_THE_RIGHT
        };
        assert_eq!(
            across(&strip(&edge, &[on_the_left]), &tree, 2, 1),
            (10, 754)
        );
        let fitted = strip(&fit, &[]);
        assert_eq!(across(&fitted, &tree, 2, 1), (10, 120));
        assert_eq!(across(&fitted, &tree, 2, 3), (880, 990));
    }

    #[test]
    fn a_portrait_display_scrolls_up_and_down_with_the_window_above_tucked() {
        let config = ScrollingConfig {
            sides: Sides::Edge,
            ..ScrollingConfig::default()
        };
        let strip = Strip {
            axis: Orientation::Vertical,
            work: Rect {
                x: 0,
                y: 0,
                width: 600,
                height: 1000,
            },
            area: Rect {
                x: 10,
                y: 10,
                width: 580,
                height: 980,
            },
            ..strip(&config, &[])
        };
        let tree = row_of(3);
        let span = |id| {
            let frame = place(&strip, &tree, 2, id).frame;
            assert_eq!((frame.x, frame.width), (10, 580));
            (frame.y, frame.y + frame.height)
        };
        assert_eq!(span(2), (128, 872));
        assert_eq!(span(1), (10, 754));
        assert_eq!(span(3), (880, 1624));
    }

    #[test]
    fn the_ends_leave_space_or_wrap() {
        let space = ScrollingConfig::default();
        let wrap = ScrollingConfig {
            ends: Ends::Wrap,
            ..ScrollingConfig::default()
        };
        let mut tree = row_of(4);
        let left = Action::Focus(Direction::Left);
        assert!(place(&strip(&space, &[]), &tree, 1, 4).waiting);
        assert!(strip(&space, &[]).edit(&mut tree, left, 1).is_err());
        let wrapped = strip(&wrap, &[]);
        assert_eq!(across(&wrapped, &tree, 1, 4), (10, 754));
        assert_eq!(wrapped.edit(&mut tree, left, 1), Ok(Edit::Focus(4)));
        wrapped
            .edit(&mut tree, Action::Move(Direction::Left), 1)
            .unwrap();
        assert_eq!(tree.windows(), [4, 2, 3, 1]);
    }

    #[test]
    fn one_window_stays_centred_or_fills_the_display() {
        let centre = ScrollingConfig::default();
        let fill = ScrollingConfig {
            single: Single::Fill,
            ..ScrollingConfig::default()
        };
        let tree = row_of(1);
        assert_eq!(across(&strip(&centre, &[]), &tree, 1, 1), (128, 872));
        assert_eq!(across(&strip(&fill, &[]), &tree, 1, 1), (10, 990));
    }

    #[test]
    fn new_windows_fill_free_zones_then_line_up_beside_them() {
        let mut tree = row_of(0);
        admit(&mut tree, &[1, 2, 3], None, MainZones::MainAndTwo);
        assert_eq!(tree.children.len(), 1);
        admit(&mut tree, &[4], Some(2), MainZones::MainAndTwo);
        assert_eq!(group_windows(&tree, 0), [1, 2, 3]);
        assert_eq!(group_windows(&tree, 1), [4]);
        admit(&mut tree, &[5], Some(4), MainZones::MainAndTwo);
        assert_eq!(group_windows(&tree, 1), [4, 5]);
        admit(&mut tree, &[6], Some(1), MainZones::Whole);
        assert_eq!(tree.windows(), [1, 2, 3, 6, 4, 5]);
    }

    #[test]
    fn focus_visits_the_zones_before_the_next_group() {
        let config = ScrollingConfig {
            zones: MainZones::Halves,
            ..ScrollingConfig::default()
        };
        let strip = strip(&config, &[]);
        let mut tree = row_of(4);
        regroup(&mut tree, MainZones::Halves);
        let right = Action::Focus(Direction::Right);
        assert_eq!(strip.edit(&mut tree, right, 1), Ok(Edit::Focus(2)));
        assert_eq!(strip.edit(&mut tree, right, 2), Ok(Edit::Focus(3)));
        strip
            .edit(&mut tree, Action::Move(Direction::Right), 2)
            .unwrap();
        assert_eq!(tree.windows(), [3, 4, 1, 2]);
    }

    #[test]
    fn join_stacks_a_window_with_its_neighbour_and_flatten_separates_them() {
        let config = ScrollingConfig::default();
        let strip = strip(&config, &[]);
        let mut tree = row_of(3);
        strip
            .edit(&mut tree, Action::Join(Direction::Right), 1)
            .unwrap();
        assert_eq!(group_windows(&tree, 0), [2, 1]);
        assert_eq!(tree.children.len(), 2);
        strip.edit(&mut tree, Action::Flatten, 1).unwrap();
        assert_eq!(tree.children.len(), 3);
        assert_eq!(tree.mode, Mode::Scrolling);
    }

    #[test]
    fn dragging_an_edge_of_the_main_window_changes_the_amount_shown() {
        let config = ScrollingConfig::default();
        let strip = strip(&config, &[]);
        let mut tree = row_of(3);
        let from = place(&strip, &tree, 2, 2).frame;
        let wider = Rect {
            width: from.width + 40,
            ..from
        };
        let peek = strip.resize(&mut tree, 2, from, wider, &|_| (0, 0));
        assert_eq!(
            peek,
            Some(Peek {
                left: 8.0,
                right: 8.0
            })
        );
        let taller = Rect {
            height: from.height - 40,
            ..from
        };
        assert_eq!(strip.resize(&mut tree, 2, from, taller, &|_| (0, 0)), None);
    }

    #[test]
    fn peek_reads_one_amount_or_each_side_and_stays_within_limits() {
        let read = |value: serde_json::Value| -> ScrollingConfig {
            serde_json::from_value(serde_json::json!({ "peek": value })).unwrap()
        };
        assert_eq!(read(serde_json::json!(90)).peek_for(None), Peek::all(40.0));
        let everywhere = read(serde_json::json!({"left": 5}));
        assert_eq!(
            everywhere.peek_for(None),
            Peek {
                left: 5.0,
                right: 12.0
            }
        );
        assert_eq!(
            everywhere.peek_for(Some(PeekInput::Sides {
                left: None,
                right: Some(20)
            })),
            Peek {
                left: 5.0,
                right: 20.0
            }
        );
    }

    #[derive(Clone, Debug)]
    struct Desktop {
        display: Rect,
        work: Rect,
        others: Vec<Rect>,
        gap: i32,
        outer: i32,
        peek: Peek,
        config: ScrollingConfig,
        windows: u64,
        focus: u64,
        joins: Vec<(u64, u64)>,
        minimums: Vec<(i32, i32)>,
    }

    impl Desktop {
        fn strip(&self) -> Strip<'_> {
            Strip {
                axis: Orientation::automatic(self.work),
                work: self.work,
                area: Rect {
                    x: self.work.x + self.outer,
                    y: self.work.y + self.outer,
                    width: self.work.width - 2 * self.outer,
                    height: self.work.height - 2 * self.outer,
                },
                inner: InnerGaps::all(self.gap),
                padding: 30,
                others: self.others.clone(),
                peek: self.peek,
                settings: self.peek,
                full: None,
                config: &self.config,
            }
        }

        fn tree(&self) -> Container {
            let mut tree = row_of(self.windows);
            regroup(&mut tree, self.config.zones);
            for &(a, b) in &self.joins {
                let (a, b) = (a % self.windows + 1, b % self.windows + 1);
                if a != b {
                    tree.join(a, b, self.strip().axis);
                }
            }
            tree
        }

        fn focus(&self) -> WindowId {
            self.focus % self.windows + 1
        }

        fn places(&self, with_minimums: bool) -> Vec<Place> {
            let strip = self.strip();
            let area = strip.area;
            let least = |id: WindowId| {
                let least = self.minimums[id as usize % self.minimums.len()];
                if with_minimums {
                    (least.0.min(area.width), least.1.min(area.height))
                } else {
                    (0, 0)
                }
            };
            strip.frames(&self.tree(), Some(self.focus()), &least, &|_| (0, 0))
        }
    }

    fn settings() -> impl Strategy<Value = ScrollingConfig> {
        (
            prop_oneof![Just(Sides::Leading), Just(Sides::Edge), Just(Sides::Fit)],
            prop_oneof![Just(Shared::Narrow), Just(Shared::Tuck)],
            prop_oneof![
                Just(MainZones::Whole),
                Just(MainZones::TopAndBottom),
                Just(MainZones::Halves),
                Just(MainZones::MainAndTwo)
            ],
            prop_oneof![Just(Ends::Space), Just(Ends::Wrap)],
            prop_oneof![Just(Single::Centre), Just(Single::Fill)],
        )
            .prop_map(|(sides, shared, zones, ends, single)| ScrollingConfig {
                sides,
                shared,
                zones,
                ends,
                single,
                ..ScrollingConfig::default()
            })
    }

    fn desktops() -> impl Strategy<Value = Desktop> {
        let neighbour = (0..4u8, 600..3000i32, 600..2000i32, -900..900i32);
        (
            (700..5200i32, 700..2600i32, 0..40i32, 0..90i32),
            proptest::collection::vec(neighbour, 0..4),
            (0..24i32, 0..30i32),
            (0..=MOST_SHOWN, 0..=MOST_SHOWN),
            settings(),
            (1..10u64, any::<u64>()),
            proptest::collection::vec((any::<u64>(), any::<u64>()), 0..3),
            proptest::collection::vec((0..700i32, 0..500i32), 1..5),
        )
            .prop_map(
                |(
                    (width, height, bar, dock),
                    neighbours,
                    (gap, outer),
                    (left, right),
                    config,
                    (windows, focus),
                    joins,
                    minimums,
                )| {
                    let display = Rect {
                        x: 0,
                        y: 0,
                        width,
                        height,
                    };
                    let others = neighbours
                        .into_iter()
                        .map(|(side, w, h, offset)| {
                            let (x, y) = match side {
                                0 => (-w, offset),
                                1 => (width, offset),
                                2 => (offset, -h),
                                _ => (offset, height),
                            };
                            Rect {
                                x,
                                y,
                                width: w,
                                height: h,
                            }
                        })
                        .collect();
                    Desktop {
                        display,
                        work: Rect {
                            x: 0,
                            y: bar,
                            width: width - dock,
                            height: height - bar,
                        },
                        others,
                        gap,
                        outer,
                        peek: Peek {
                            left: f64::from(left),
                            right: f64::from(right),
                        },
                        config,
                        windows,
                        focus,
                        joins,
                        minimums,
                    }
                },
            )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn no_window_reaches_another_display_or_leaves_its_own(desktop in desktops()) {
            for with_minimums in [false, true] {
                let places = desktop.places(with_minimums);
                prop_assert_eq!(places.len() as u64, desktop.windows);
                for place in places {
                    for other in &desktop.others {
                        prop_assert_eq!(
                            place.frame.overlap(*other), 0,
                            "window {} at {:?} reaches {:?}", place.id, place.frame, other,
                        );
                    }
                    prop_assert!(
                        place.frame.overlap(desktop.display) > 0,
                        "window {} at {:?} left its display", place.id, place.frame,
                    );
                    prop_assert!(
                        place.frame.y >= desktop.work.y,
                        "window {} at {:?} has its title bar above the display",
                        place.id, place.frame,
                    );
                }
            }
        }

        #[test]
        fn hidden_windows_stay_behind_the_main_windows(desktop in desktops()) {
            let strip = desktop.strip();
            let tree = desktop.tree();
            let main = strip.main_area(tree.children.len());
            let centre = group_windows(&tree, group_of(&tree, desktop.focus()).unwrap());
            let places = desktop.places(false);
            let covers: Vec<Rect> = places
                .iter()
                .filter(|place| centre.contains(&place.id))
                .map(|place| place.frame)
                .collect();
            for place in places.iter().filter(|place| !centre.contains(&place.id)) {
                let covered: i64 = covers.iter().map(|cover| place.frame.overlap(*cover)).sum();
                prop_assert_eq!(
                    place.frame.overlap(main), covered,
                    "window {} at {:?} shows through the gaps in {:?}",
                    place.id, place.frame, covers,
                );
                if place.waiting {
                    prop_assert!(inside(main, place.frame));
                }
            }
        }

        #[test]
        fn the_focused_window_is_never_resized_by_a_step_along_the_strip(desktop in desktops()) {
            let strip = desktop.strip();
            let mut tree = row_of(desktop.windows);
            let focus = desktop.focus();
            let main = strip.main_area(tree.children.len());
            prop_assert_eq!(place(&strip, &tree, focus, focus).frame, main);
            if let Ok(Edit::Focus(next)) = strip.edit(&mut tree, Action::Next, focus) {
                prop_assert_eq!(place(&strip, &tree, next, next).frame, main);
            }
        }
    }
}
