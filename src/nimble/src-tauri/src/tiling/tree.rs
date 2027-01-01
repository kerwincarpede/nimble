use serde::{Deserialize, Serialize};

pub type WindowId = u64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn near(self, other: Self, tolerance: i32) -> bool {
        (self.x - other.x).abs() <= tolerance
            && (self.y - other.y).abs() <= tolerance
            && (self.width - other.width).abs() <= tolerance
            && (self.height - other.height).abs() <= tolerance
    }

    pub fn shared(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Self {
            x,
            y,
            width: ((self.x + self.width).min(other.x + other.width) - x).max(0),
            height: ((self.y + self.height).min(other.y + other.height) - y).max(0),
        }
    }

    pub fn overlap(self, other: Self) -> i64 {
        let shared = self.shared(other);
        i64::from(shared.width) * i64::from(shared.height)
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    pub const fn right(self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub fn centre(self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InnerGaps {
    pub horizontal: i32,
    pub vertical: i32,
}

impl InnerGaps {
    pub const fn all(gap: i32) -> Self {
        Self {
            horizontal: gap,
            vertical: gap,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

impl Orientation {
    pub fn automatic(area: Rect) -> Self {
        if area.width >= area.height {
            Self::Horizontal
        } else {
            Self::Vertical
        }
    }

    pub(super) fn opposite(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Tiles,
    /// Each new window halves the focused tile.
    Split,
    /// Large main windows beside a stack of the rest.
    #[serde(rename = "main-and-stack")]
    MainAndStack,
    Accordion,
    Scrolling,
    Zones,
    /// Nimble leaves the windows where they are, like floating windows.
    Float,
}

impl Mode {
    /// The layouts a new setup cycles through.
    pub const CYCLE: [Self; 4] = [Self::Tiles, Self::Accordion, Self::Scrolling, Self::Zones];
    /// Every layout, in cycle order.
    pub const ALL: [Self; 7] = [
        Self::Tiles,
        Self::Split,
        Self::MainAndStack,
        Self::Accordion,
        Self::Scrolling,
        Self::Zones,
        Self::Float,
    ];

    pub(super) fn arranges_groups(self) -> bool {
        matches!(self, Self::Split | Self::MainAndStack)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Window(WindowId),
    Container(Container),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Child {
    pub node: Node,
    pub weight: f64,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Container {
    pub orientation: Option<Orientation>,
    pub mode: Mode,
    pub children: Vec<Child>,
}

impl Container {
    pub fn windows(&self) -> Vec<WindowId> {
        let mut out = Vec::with_capacity(self.children.len());
        collect(self, &mut out);
        out
    }

    pub fn window_count(&self) -> usize {
        self.children
            .iter()
            .map(|child| match &child.node {
                Node::Window(_) => 1,
                Node::Container(inner) => inner.window_count(),
            })
            .sum()
    }

    pub(super) fn reorder_windows<K: Ord>(&mut self, rank: impl Fn(WindowId) -> Option<K>) {
        let mut ordered: Vec<_> = self
            .windows()
            .into_iter()
            .filter_map(|id| Some((rank(id)?, id)))
            .collect();
        ordered.sort_by(|(a, _), (b, _)| a.cmp(b));
        let mut ordered = ordered.into_iter().map(|(_, id)| id);
        self.visit_windows_mut(&mut |id| {
            if rank(*id).is_some()
                && let Some(next) = ordered.next()
            {
                *id = next;
            }
        });
    }

    pub fn visit_windows(&self, visit: &mut impl FnMut(WindowId)) {
        for child in &self.children {
            match &child.node {
                Node::Window(id) => visit(*id),
                Node::Container(inner) => inner.visit_windows(visit),
            }
        }
    }

    pub fn step_window(&self, id: WindowId, forward: bool) -> Option<WindowId> {
        let mut first = None;
        let mut prev = None;
        let mut found = false;
        let mut found_prev = None;
        let mut take_next = false;
        let mut next = None;
        self.visit_windows(&mut |window| {
            if first.is_none() {
                first = Some(window);
            }
            if take_next {
                next = Some(window);
                take_next = false;
            }
            if window == id {
                found = true;
                found_prev = prev;
                take_next = true;
            }
            prev = Some(window);
        });
        if !found {
            return None;
        }
        if forward {
            next.or(first)
        } else {
            found_prev.or(prev)
        }
    }

    fn visit_windows_mut(&mut self, visit: &mut impl FnMut(&mut WindowId)) {
        for child in &mut self.children {
            match &mut child.node {
                Node::Window(id) => visit(id),
                Node::Container(inner) => inner.visit_windows_mut(visit),
            }
        }
    }

    pub fn insert(&mut self, id: WindowId) {
        let weight = if self.children.is_empty() {
            1.0
        } else {
            self.children.iter().map(|c| c.weight).sum::<f64>() / self.children.len() as f64
        };
        self.children.push(Child {
            node: Node::Window(id),
            weight,
        });
    }

    pub fn insert_all(&mut self, ids: &[WindowId]) {
        let weight = if self.children.is_empty() {
            1.0
        } else {
            self.children.iter().map(|c| c.weight).sum::<f64>() / self.children.len() as f64
        };
        self.children.extend(ids.iter().map(|&id| Child {
            node: Node::Window(id),
            weight,
        }));
    }

    pub(super) fn arrange_again(&mut self, ids: &[WindowId]) {
        self.children.clear();
        self.orientation = None;
        self.insert_all(ids);
    }

    pub fn insert_beside(&mut self, anchor: WindowId, id: WindowId, after: bool) -> bool {
        if let Some(index) = self
            .children
            .iter()
            .position(|c| c.node == Node::Window(anchor))
        {
            let weight =
                self.children.iter().map(|c| c.weight).sum::<f64>() / self.children.len() as f64;
            self.children.insert(
                index + usize::from(after),
                Child {
                    node: Node::Window(id),
                    weight,
                },
            );
            return true;
        }
        self.children.iter_mut().any(|child| match &mut child.node {
            Node::Container(inner) => inner.insert_beside(anchor, id, after),
            Node::Window(_) => false,
        })
    }

    pub fn remove(&mut self, id: WindowId, orientation: Orientation) -> bool {
        let removed = remove_from(self, id);
        if removed {
            self.normalise(orientation);
        }
        removed
    }

    pub(super) fn remove_keeping_groups(&mut self, id: WindowId, orientation: Orientation) {
        if remove_from(self, id) {
            self.tidy(orientation, false);
        }
    }

    pub fn normalise(&mut self, area_orientation: Orientation) {
        self.tidy(area_orientation, true);
    }

    fn tidy(&mut self, area_orientation: Orientation, merge: bool) {
        let own = self.orientation.unwrap_or(area_orientation);
        let children = std::mem::take(&mut self.children);
        for mut child in children {
            if let Node::Container(inner) = &mut child.node {
                let inner_orientation = inner.orientation.unwrap_or(own.opposite());
                inner.orientation = Some(inner_orientation);
                inner.tidy(inner_orientation, merge);
                match inner.children.len() {
                    0 => continue,
                    1 => {
                        let only = inner.children.pop().unwrap();
                        child.node = only.node;
                    }
                    _ if merge
                        && inner_orientation == own
                        && inner.mode == Mode::Tiles
                        && self.mode == Mode::Tiles =>
                    {
                        let total: f64 = inner.children.iter().map(|c| c.weight).sum();
                        for grandchild in std::mem::take(&mut inner.children) {
                            self.children.push(Child {
                                weight: child.weight * grandchild.weight / total,
                                node: grandchild.node,
                            });
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            self.children.push(child);
        }
    }

    pub fn frames(
        &self,
        area: Rect,
        inner: InnerGaps,
        padding: i32,
        focus: Option<WindowId>,
    ) -> Vec<(WindowId, Rect)> {
        let mut out = Vec::with_capacity(self.children.len());
        let orientation = self
            .orientation
            .unwrap_or_else(|| Orientation::automatic(area));
        lay_out(self, orientation, area, inner, padding, focus, &mut out);
        out
    }

    pub fn holds(&self, id: WindowId) -> bool {
        self.children.iter().any(|child| match &child.node {
            Node::Window(window) => *window == id,
            Node::Container(inner) => inner.holds(id),
        })
    }

    pub(super) fn same_groups(&self, other: &Self, inherited: Orientation) -> bool {
        let own = self.orientation.unwrap_or(inherited);
        self.mode == other.mode
            && own == other.orientation.unwrap_or(inherited)
            && self.children.len() == other.children.len()
            && self
                .children
                .iter()
                .zip(&other.children)
                .all(|(child, twin)| match (&child.node, &twin.node) {
                    (Node::Window(id), Node::Window(other)) => id == other,
                    (Node::Container(group), Node::Container(other)) => {
                        group.same_groups(other, own.opposite())
                    }
                    _ => false,
                })
    }

    pub(super) fn same_shares(&self, other: &Self, inherited: Orientation) -> bool {
        let total = |tree: &Self| tree.children.iter().map(|child| child.weight).sum::<f64>();
        let (own, others) = (total(self), total(other));
        self.same_groups(other, inherited)
            && self
                .children
                .iter()
                .zip(&other.children)
                .all(|(child, twin)| {
                    (child.weight / own - twin.weight / others).abs() < SAME_SHARE
                        && match (&child.node, &twin.node) {
                            (Node::Container(group), Node::Container(twin)) => {
                                let inherited = self.orientation.unwrap_or(inherited).opposite();
                                group.same_shares(twin, inherited)
                            }
                            _ => true,
                        }
                })
    }

    pub(super) fn accordion_entered(&self, from: WindowId, to: WindowId) -> Option<Vec<WindowId>> {
        self.children.iter().find_map(|child| match &child.node {
            Node::Container(inner) if inner.holds(to) => {
                if inner.mode == Mode::Accordion && !inner.holds(from) {
                    Some(inner.windows())
                } else {
                    inner.accordion_entered(from, to)
                }
            }
            _ => None,
        })
    }

    pub fn follows_focus(&self) -> bool {
        self.mode == Mode::Scrolling || self.has_accordion()
    }

    pub fn has_accordion(&self) -> bool {
        self.mode == Mode::Accordion
            || self.children.iter().any(|child| match &child.node {
                Node::Container(inner) => inner.has_accordion(),
                Node::Window(_) => false,
            })
    }
}

/// Where a window sat among its siblings, so it can tile back into the same place after floating.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    root: Orientation,
    branch: Vec<WindowId>,
    orientation: Orientation,
    mode: Mode,
    after: bool,
    nested: bool,
    at_root: bool,
    share: f64,
}

fn branch_windows(node: &Node) -> Vec<WindowId> {
    match node {
        Node::Window(id) => vec![*id],
        Node::Container(group) => group.windows(),
    }
}

impl Container {
    pub fn slot_of(&self, id: WindowId, root: Orientation) -> Option<Slot> {
        self.slot_in(id, root, root, None)
    }

    fn slot_in(
        &self,
        id: WindowId,
        root: Orientation,
        inherited: Orientation,
        parent: Option<Orientation>,
    ) -> Option<Slot> {
        let own = self.orientation.unwrap_or(inherited);
        if let Some(index) = self
            .children
            .iter()
            .position(|c| c.node == Node::Window(id))
        {
            let (sibling, after) = match index {
                0 => (self.children.get(1)?, false),
                _ => (&self.children[index - 1], true),
            };
            let others =
                self.children.iter().map(|c| c.weight).sum::<f64>() - self.children[index].weight;
            let average = others / (self.children.len() - 1) as f64;
            return Some(Slot {
                share: self.children[index].weight / average,
                root,
                branch: branch_windows(&sibling.node),
                orientation: own,
                mode: self.mode,
                after,
                nested: self.children.len() == 2 && parent == Some(own),
                at_root: parent.is_none(),
            });
        }
        self.children.iter().find_map(|child| match &child.node {
            Node::Container(inner) => inner.slot_in(id, root, own.opposite(), Some(own)),
            Node::Window(_) => None,
        })
    }

    /// Puts `id` back beside the windows it sat next to, splitting them the way its group did.
    pub fn put_back(&mut self, slot: &Slot, id: WindowId) -> bool {
        let own = self.orientation.unwrap_or(slot.root);
        if slot.at_root
            && own == slot.orientation
            && let Some(index) = self.children.iter().position(|child| {
                let held = branch_windows(&child.node);
                slot.branch.iter().all(|window| held.contains(window))
            })
        {
            self.insert_share(index + usize::from(slot.after), id, slot.share);
            return true;
        }
        self.put_back_in(slot, id, slot.root)
    }

    fn insert_share(&mut self, index: usize, id: WindowId, share: f64) {
        let average =
            self.children.iter().map(|c| c.weight).sum::<f64>() / self.children.len() as f64;
        self.children.insert(
            index,
            Child {
                node: Node::Window(id),
                weight: share * average,
            },
        );
    }

    fn put_back_in(&mut self, slot: &Slot, id: WindowId, inherited: Orientation) -> bool {
        let own = self.orientation.unwrap_or(inherited);
        if let Some(index) = self
            .children
            .iter()
            .position(|child| branch_windows(&child.node) == slot.branch)
        {
            if own == slot.orientation && !slot.nested {
                self.insert_share(index + usize::from(slot.after), id, slot.share);
            } else {
                let child = &mut self.children[index];
                let sibling = std::mem::replace(&mut child.node, Node::Window(id));
                let mut pair = vec![
                    Child {
                        node: sibling,
                        weight: 1.0,
                    },
                    Child {
                        node: Node::Window(id),
                        weight: slot.share,
                    },
                ];
                if !slot.after {
                    pair.reverse();
                }
                child.node = Node::Container(Container {
                    orientation: Some(slot.orientation),
                    mode: slot.mode,
                    children: pair,
                });
            }
            return true;
        }
        self.children.iter_mut().any(|child| match &mut child.node {
            Node::Container(inner) => inner.put_back_in(slot, id, own.opposite()),
            Node::Window(_) => false,
        })
    }
}

const SAME_SHARE: f64 = 1e-6;

pub(super) const MIN_TILE: i32 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Edges {
    pub fn between(from: Rect, to: Rect) -> Self {
        Self {
            left: to.x - from.x,
            top: to.y - from.y,
            right: (to.x + to.width) - (from.x + from.width),
            bottom: (to.y + to.height) - (from.y + from.height),
        }
    }
}

pub struct Resize<'a> {
    pub area: Rect,
    pub inner: InnerGaps,
    pub padding: i32,
    pub id: WindowId,
    pub from: Rect,
    pub to: Rect,
    pub minimum: &'a dyn Fn(WindowId) -> (i32, i32),
}

impl Container {
    pub fn resize(&mut self, request: &Resize) -> bool {
        let orientation = self
            .orientation
            .unwrap_or_else(|| Orientation::automatic(request.area));
        let mut changed = false;
        resize_in(
            self,
            orientation,
            request.area,
            request,
            Edges::between(request.from, request.to),
            &mut changed,
        );
        changed
    }
}

impl Container {
    pub fn make_room(
        &mut self,
        area: Rect,
        inner: InnerGaps,
        padding: i32,
        minimum: &dyn Fn(WindowId) -> (i32, i32),
    ) {
        let orientation = self
            .orientation
            .unwrap_or_else(|| Orientation::automatic(area));
        make_room_in(self, orientation, area, inner, padding, minimum);
    }
}

fn along(orientation: Orientation, width: i32, height: i32) -> i32 {
    match orientation {
        Orientation::Horizontal => width,
        Orientation::Vertical => height,
    }
}

fn least_length(
    node: &Node,
    parent: Orientation,
    axis: Orientation,
    inner: InnerGaps,
    minimum: &dyn Fn(WindowId) -> (i32, i32),
) -> i32 {
    match node {
        Node::Window(window) => {
            let (width, height) = minimum(*window);
            along(axis, width, height)
        }
        Node::Container(group) => {
            let orientation = group.orientation.unwrap_or(parent.opposite());
            let lengths = group
                .children
                .iter()
                .map(|child| least_length(&child.node, orientation, axis, inner, minimum));
            if orientation == axis && group.mode != Mode::Accordion {
                let gaps = group.children.len().saturating_sub(1) as i32;
                lengths.sum::<i32>() + gaps * along(axis, inner.horizontal, inner.vertical)
            } else {
                lengths.max().unwrap_or_default()
            }
        }
    }
}

fn make_room_in(
    container: &mut Container,
    orientation: Orientation,
    area: Rect,
    inner: InnerGaps,
    padding: i32,
    minimum: &dyn Fn(WindowId) -> (i32, i32),
) {
    let mut parts = child_areas(container, orientation, area, inner, padding, None);
    if container.mode != Mode::Accordion {
        let rooms: Vec<(i32, i32, i32)> = container
            .children
            .iter()
            .zip(&parts)
            .map(|(child, part)| {
                let length = along(orientation, part.width, part.height);
                let least = least_length(&child.node, orientation, orientation, inner, minimum);
                (
                    length,
                    (least - length).max(0),
                    (length - least.max(MIN_TILE)).max(0),
                )
            })
            .collect();
        let total: i32 = rooms.iter().map(|(length, _, _)| length).sum();
        let needed: i32 = rooms.iter().map(|(_, need, _)| need).sum();
        let spare: i32 = rooms.iter().map(|(_, _, spare)| spare).sum();
        let given = f64::from(needed.min(spare));
        if given > 0.0 {
            let weight: f64 = container
                .children
                .iter()
                .map(|child| child.weight.max(f64::EPSILON))
                .sum();
            for (child, (length, need, extra)) in container.children.iter_mut().zip(rooms) {
                let length = f64::from(length) + f64::from(need) * given / f64::from(needed)
                    - f64::from(extra) * given / f64::from(spare);
                child.weight = length * weight / f64::from(total);
            }
            parts = child_areas(container, orientation, area, inner, padding, None);
        }
    }
    for (child, part) in container.children.iter_mut().zip(parts) {
        if let Node::Container(group) = &mut child.node {
            let next = group.orientation.unwrap_or(orientation.opposite());
            make_room_in(group, next, part, inner, padding, minimum);
        }
    }
}

fn resize_in(
    container: &mut Container,
    orientation: Orientation,
    area: Rect,
    request: &Resize,
    mut edges: Edges,
    changed: &mut bool,
) -> Edges {
    let id = request.id;
    let Some(index) = container
        .children
        .iter()
        .position(|child| match &child.node {
            Node::Window(window) => *window == id,
            Node::Container(group) => group.holds(id),
        })
    else {
        return edges;
    };
    let parts = child_areas(
        container,
        orientation,
        area,
        request.inner,
        request.padding,
        None,
    );
    if let Node::Container(group) = &mut container.children[index].node {
        let next = group.orientation.unwrap_or(orientation.opposite());
        edges = resize_in(group, next, parts[index], request, edges, changed);
    }
    if container.mode == Mode::Accordion {
        return Edges::default();
    }
    let (lo, hi) = match orientation {
        Orientation::Horizontal => (&mut edges.left, &mut edges.right),
        Orientation::Vertical => (&mut edges.top, &mut edges.bottom),
    };
    if *lo != 0 && index > 0 {
        shift(
            container,
            orientation,
            &parts,
            index - 1,
            *lo,
            request,
            changed,
        );
        *lo = 0;
    }
    if *hi != 0 && index + 1 < container.children.len() {
        shift(container, orientation, &parts, index, *hi, request, changed);
        *hi = 0;
    }
    edges
}

fn shift(
    container: &mut Container,
    orientation: Orientation,
    parts: &[Rect],
    first: usize,
    delta: i32,
    request: &Resize,
    changed: &mut bool,
) {
    let minimum = request.minimum;
    let length = |rect: Rect| match orientation {
        Orientation::Horizontal => rect.width,
        Orientation::Vertical => rect.height,
    };
    let floor = |node: &Node| {
        let mut least = MIN_TILE;
        let windows = match node {
            Node::Window(window) => vec![*window],
            Node::Container(group) => group.windows(),
        };
        for window in windows {
            let (width, height) = minimum(window);
            least = least.max(match orientation {
                Orientation::Horizontal => width,
                Orientation::Vertical => height,
            });
        }
        least
    };
    let (before, after) = (length(parts[first]), length(parts[first + 1]));
    let most_before = (after - floor(&container.children[first + 1].node)).max(0);
    let most_after = (before - floor(&container.children[first].node)).max(0);
    let delta = delta.clamp(-most_after, most_before);
    let total_length: i32 = parts.iter().map(|part| length(*part)).sum();
    if delta == 0 || total_length <= 0 {
        return;
    }
    let total_weight: f64 = container
        .children
        .iter()
        .map(|child| child.weight.max(f64::EPSILON))
        .sum();
    let moved = f64::from(delta) * total_weight / f64::from(total_length);
    container.children[first].weight += moved;
    container.children[first + 1].weight -= moved;
    *changed = true;
}

fn collect(container: &Container, out: &mut Vec<WindowId>) {
    for child in &container.children {
        match &child.node {
            Node::Window(id) => out.push(*id),
            Node::Container(inner) => collect(inner, out),
        }
    }
}

fn remove_from(container: &mut Container, id: WindowId) -> bool {
    if let Some(index) = container
        .children
        .iter()
        .position(|c| c.node == Node::Window(id))
    {
        container.children.remove(index);
        return true;
    }
    container
        .children
        .iter_mut()
        .any(|child| match &mut child.node {
            Node::Container(inner) => remove_from(inner, id),
            Node::Window(_) => false,
        })
}

pub fn split(length: i32, gap: i32, weights: &[f64]) -> Vec<(i32, i32)> {
    let mut out = Vec::with_capacity(weights.len());
    split_each(length, gap, weights.iter().copied(), |offset, size| {
        out.push((offset, size));
    });
    out
}

fn split_each(
    length: i32,
    gap: i32,
    weights: impl ExactSizeIterator<Item = f64> + Clone,
    mut part: impl FnMut(i32, i32),
) {
    let len = weights.len();
    if len == 0 {
        return;
    }
    let count = len as i32;
    let gap = gap.max(0).min((length / count).max(0));
    let available = (length - gap * (count - 1)).max(0);
    let total: f64 = weights.clone().map(|w| w.max(f64::EPSILON)).sum();
    let mut cumulative = 0.0;
    let mut previous = 0;
    for (index, weight) in weights.enumerate() {
        cumulative += weight.max(f64::EPSILON);
        let boundary = if index + 1 == len {
            available
        } else {
            (f64::from(available) * cumulative / total).round() as i32
        };
        part(previous + gap * index as i32, boundary - previous);
        previous = boundary;
    }
}

fn each_child_area(
    container: &Container,
    orientation: Orientation,
    area: Rect,
    inner: InnerGaps,
    padding: i32,
    focus: Option<WindowId>,
    mut visit: impl FnMut(&Child, Rect),
) {
    match container.mode {
        Mode::Tiles | Mode::Split | Mode::MainAndStack | Mode::Zones | Mode::Float => {
            let (length, gap) = match orientation {
                Orientation::Horizontal => (area.width, inner.horizontal),
                Orientation::Vertical => (area.height, inner.vertical),
            };
            let mut children = container.children.iter();
            split_each(
                length,
                gap,
                container.children.iter().map(|c| c.weight),
                |offset, size| {
                    let Some(child) = children.next() else {
                        return;
                    };
                    visit(
                        child,
                        match orientation {
                            Orientation::Horizontal => Rect {
                                x: area.x + offset,
                                width: size,
                                ..area
                            },
                            Orientation::Vertical => Rect {
                                y: area.y + offset,
                                height: size,
                                ..area
                            },
                        },
                    );
                },
            );
        }
        Mode::Accordion => {
            let focused = focus.and_then(|focus| {
                container
                    .children
                    .iter()
                    .position(|child| match &child.node {
                        Node::Window(id) => *id == focus,
                        Node::Container(inner) => inner.holds(focus),
                    })
            });
            let parts = accordion_areas(
                container.children.len(),
                focused,
                orientation,
                area,
                padding,
            );
            for (child, part) in container.children.iter().zip(parts) {
                visit(child, part);
            }
        }
        Mode::Scrolling => {
            for child in &container.children {
                visit(child, area);
            }
        }
    }
}

fn child_areas(
    container: &Container,
    orientation: Orientation,
    area: Rect,
    inner: InnerGaps,
    padding: i32,
    focus: Option<WindowId>,
) -> Vec<Rect> {
    let mut out = Vec::with_capacity(container.children.len());
    each_child_area(
        container,
        orientation,
        area,
        inner,
        padding,
        focus,
        |_, part| out.push(part),
    );
    out
}

fn accordion_areas(
    count: usize,
    focused: Option<usize>,
    orientation: Orientation,
    area: Rect,
    padding: i32,
) -> impl Iterator<Item = Rect> {
    (0..count).map(move |index| {
        let length = match orientation {
            Orientation::Horizontal => area.width,
            Orientation::Vertical => area.height,
        };
        let padding = padding.clamp(0, length / 4);
        let (before, after) = match index {
            _ if count == 1 => (0, 0),
            0 => (0, padding),
            _ if index + 1 == count => (padding, 0),
            _ if Some(index + 1) == focused => (0, 2 * padding),
            _ if Some(index - 1) == focused => (2 * padding, 0),
            _ => (padding, padding),
        };
        match orientation {
            Orientation::Horizontal => Rect {
                x: area.x + before,
                width: area.width - before - after,
                ..area
            },
            Orientation::Vertical => Rect {
                y: area.y + before,
                height: area.height - before - after,
                ..area
            },
        }
    })
}

fn lay_out(
    container: &Container,
    orientation: Orientation,
    area: Rect,
    inner: InnerGaps,
    padding: i32,
    focus: Option<WindowId>,
    out: &mut Vec<(WindowId, Rect)>,
) {
    each_child_area(
        container,
        orientation,
        area,
        inner,
        padding,
        focus,
        |child, part| match &child.node {
            Node::Window(id) => out.push((*id, part)),
            Node::Container(inner_container) => {
                let next = inner_container
                    .orientation
                    .unwrap_or(orientation.opposite());
                lay_out(inner_container, next, part, inner, padding, focus, out);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(width: i32, height: i32) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    fn window(id: WindowId, weight: f64) -> Child {
        Child {
            node: Node::Window(id),
            weight,
        }
    }

    #[test]
    fn reordering_windows_keeps_split_geometry_and_the_order_within_a_rank() {
        let mut tree = Container {
            children: vec![
                window(1, 2.0),
                Child {
                    node: Node::Container(Container {
                        children: vec![window(2, 1.0), window(3, 2.0), window(4, 1.0)],
                        ..Container::default()
                    }),
                    weight: 1.0,
                },
                window(5, 1.0),
            ],
            ..Container::default()
        };
        let frames = |tree: &Container| tree.frames(area(1200, 800), InnerGaps::all(0), 0, None);
        let before = frames(&tree);
        tree.reorder_windows(|id| match id {
            2 | 4 => Some(0),
            5 => Some(1),
            1 => Some(2),
            _ => None,
        });
        let expected: Vec<_> = [2, 4, 3, 5, 1]
            .into_iter()
            .zip(before.into_iter().map(|(_, frame)| frame))
            .collect();
        assert_eq!(frames(&tree), expected);
    }

    #[test]
    fn windows_inside_nested_splits_are_all_counted() {
        let tree = Container {
            children: vec![
                window(1, 2.0),
                Child {
                    node: Node::Container(Container {
                        children: vec![window(2, 1.0), window(3, 2.0)],
                        ..Container::default()
                    }),
                    weight: 1.0,
                },
                window(5, 1.0),
            ],
            ..Container::default()
        };
        assert_eq!(tree.window_count(), 4);
        assert_eq!(tree.window_count(), tree.windows().len());
        assert_eq!(Container::default().window_count(), 0);
    }

    #[test]
    fn weighted_splits_fill_the_length_exactly_and_repeatably() {
        let parts = split(1001, 8, &[1.0, 1.0, 1.0]);
        assert_eq!(parts, vec![(0, 328), (336, 329), (673, 328)]);
        assert_eq!(parts, split(1001, 8, &[1.0, 1.0, 1.0]));
        assert_eq!(split(100, 0, &[3.0, 1.0]), vec![(0, 75), (75, 25)]);
        assert!(split(100, 8, &[]).is_empty());
        let tiny = split(10, 8, &[1.0, 1.0, 1.0]);
        assert!(tiny.iter().all(|&(_, size)| size >= 0));
        assert!(tiny.last().map(|&(o, s)| o + s).unwrap() <= 10);
    }

    #[test]
    fn the_root_uses_the_gap_for_the_displays_orientation() {
        let mut root = Container::default();
        root.insert(1);
        root.insert(2);
        let gaps = InnerGaps {
            horizontal: 10,
            vertical: 20,
        };
        let wide = root.frames(area(1000, 500), gaps, 0, None);
        assert_eq!(
            wide[0].1,
            Rect {
                x: 0,
                y: 0,
                width: 495,
                height: 500
            }
        );
        assert_eq!(
            wide[1].1,
            Rect {
                x: 505,
                y: 0,
                width: 495,
                height: 500
            }
        );
        let tall = root.frames(area(500, 1000), gaps, 0, None);
        assert_eq!(
            tall[1].1,
            Rect {
                x: 0,
                y: 510,
                width: 500,
                height: 490
            }
        );
    }

    #[test]
    fn a_window_goes_back_beside_its_neighbour_in_its_own_group() {
        let mut root = Container::default();
        root.insert(1);
        root.insert(2);
        let mut group = Container {
            orientation: Some(Orientation::Vertical),
            ..Default::default()
        };
        group.insert(3);
        group.insert(4);
        root.children.push(Child {
            node: Node::Container(group),
            weight: 1.0,
        });
        assert!(root.insert_beside(1, 9, true));
        assert_eq!(root.windows(), [1, 9, 2, 3, 4]);
        assert!(root.insert_beside(4, 8, false));
        assert_eq!(root.windows(), [1, 9, 2, 3, 8, 4]);
        let Node::Container(group) = &root.children[3].node else {
            panic!("the group stays a group");
        };
        assert_eq!(group.children.len(), 3);
        assert!(!root.insert_beside(7, 6, true));
        assert_eq!(root.windows().len(), 6);
    }

    #[test]
    fn an_accordion_lays_out_around_the_focused_window() {
        let root = Container {
            mode: Mode::Accordion,
            children: (1..=5).map(|id| window(id, 1.0)).collect(),
            ..Default::default()
        };
        let spans = |focus| {
            root.frames(area(1000, 500), InnerGaps::all(0), 30, focus)
                .into_iter()
                .map(|(_, r)| (r.x, r.x + r.width))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            spans(Some(3)),
            [(0, 970), (0, 940), (30, 970), (60, 1000), (30, 1000)]
        );
        assert_eq!(
            spans(None),
            [(0, 970), (30, 970), (30, 970), (30, 970), (30, 1000)]
        );
    }

    #[test]
    fn accordions_offset_each_window_by_the_padding() {
        let root = Container {
            mode: Mode::Accordion,
            children: vec![window(1, 1.0), window(2, 1.0), window(3, 1.0)],
            ..Default::default()
        };
        let gaps = InnerGaps {
            horizontal: 8,
            vertical: 12,
        };
        let frames = root.frames(area(1000, 500), gaps, 30, None);
        assert_eq!(
            frames[0].1,
            Rect {
                x: 0,
                y: 0,
                width: 970,
                height: 500
            }
        );
        assert_eq!(
            frames[1].1,
            Rect {
                x: 30,
                y: 0,
                width: 940,
                height: 500
            }
        );
        assert_eq!(
            frames[2].1,
            Rect {
                x: 30,
                y: 0,
                width: 970,
                height: 500
            }
        );
    }

    #[test]
    fn tiles_inside_an_accordion_use_the_gap_for_their_own_axis() {
        let root = Container {
            mode: Mode::Accordion,
            children: vec![
                window(1, 1.0),
                Child {
                    node: Node::Container(Container {
                        children: vec![window(2, 1.0), window(3, 1.0)],
                        ..Default::default()
                    }),
                    weight: 1.0,
                },
            ],
            ..Default::default()
        };
        let gaps = InnerGaps {
            horizontal: 8,
            vertical: 12,
        };

        let wide = root.frames(area(1000, 500), gaps, 30, None);
        assert_eq!(wide[1].1.x, 30);
        assert_eq!(wide[2].1.x, 30);
        assert_eq!(wide[2].1.y - wide[1].1.height, 12);

        let tall = root.frames(area(500, 1000), gaps, 30, None);
        assert_eq!(tall[1].1.y, 30);
        assert_eq!(tall[2].1.y, 30);
        assert_eq!(tall[2].1.x - tall[1].1.width, 8);
    }

    #[test]
    fn normalising_flattens_single_children_and_merges_same_direction_groups() {
        let mut root = Container {
            children: vec![
                window(1, 2.0),
                Child {
                    node: Node::Container(Container {
                        orientation: Some(Orientation::Horizontal),
                        mode: Mode::Tiles,
                        children: vec![window(2, 1.0), window(3, 3.0)],
                    }),
                    weight: 2.0,
                },
                Child {
                    node: Node::Container(Container {
                        orientation: Some(Orientation::Vertical),
                        mode: Mode::Tiles,
                        children: vec![window(4, 1.0)],
                    }),
                    weight: 1.0,
                },
                Child {
                    node: Node::Container(Container::default()),
                    weight: 1.0,
                },
            ],
            ..Default::default()
        };
        root.normalise(Orientation::Horizontal);
        assert_eq!(
            root.children,
            vec![
                window(1, 2.0),
                window(2, 0.5),
                window(3, 1.5),
                window(4, 1.0)
            ]
        );
    }

    #[test]
    fn nested_groups_split_the_other_way_and_removal_collapses_them() {
        let mut root = Container {
            children: vec![
                window(1, 1.0),
                Child {
                    node: Node::Container(Container {
                        orientation: None,
                        mode: Mode::Tiles,
                        children: vec![window(2, 1.0), window(3, 1.0)],
                    }),
                    weight: 1.0,
                },
            ],
            ..Default::default()
        };
        let frames = root.frames(area(1000, 600), InnerGaps::all(0), 0, None);
        assert_eq!(
            frames[1].1,
            Rect {
                x: 500,
                y: 0,
                width: 500,
                height: 300
            }
        );
        assert_eq!(
            frames[2].1,
            Rect {
                x: 500,
                y: 300,
                width: 500,
                height: 300
            }
        );
        assert!(root.remove(3, Orientation::Horizontal));
        assert!(!root.remove(3, Orientation::Horizontal));
        assert_eq!(root.children, vec![window(1, 1.0), window(2, 1.0)]);
        assert_eq!(root.windows(), vec![1, 2]);
    }

    fn nested() -> Container {
        Container {
            orientation: Some(Orientation::Horizontal),
            mode: Mode::Tiles,
            children: vec![
                window(1, 1.0),
                Child {
                    node: Node::Container(Container {
                        orientation: Some(Orientation::Vertical),
                        mode: Mode::Tiles,
                        children: vec![window(2, 1.0), window(3, 1.0)],
                    }),
                    weight: 1.0,
                },
            ],
        }
    }

    fn frames_of(tree: &Container) -> Vec<(WindowId, Rect)> {
        tree.frames(area(1000, 600), InnerGaps::all(0), 0, None)
    }

    fn none(_: WindowId) -> (i32, i32) {
        (0, 0)
    }

    fn resize(
        tree: &mut Container,
        padding: i32,
        id: WindowId,
        from: Rect,
        to: Rect,
        minimum: &dyn Fn(WindowId) -> (i32, i32),
    ) -> bool {
        tree.resize(&Resize {
            area: area(1000, 600),
            inner: InnerGaps::all(0),
            padding,
            id,
            from,
            to,
            minimum,
        })
    }

    #[test]
    fn a_shared_edge_moves_the_weights_of_the_group_owning_it() {
        let mut tree = nested();
        let from = Rect {
            x: 500,
            y: 0,
            width: 500,
            height: 300,
        };
        let to = Rect {
            height: 400,
            ..from
        };
        assert!(resize(&mut tree, 0, 2, from, to, &none));
        let frames = frames_of(&tree);
        assert_eq!(frames[1].1.height, 400);
        assert_eq!(
            frames[2].1,
            Rect {
                x: 500,
                y: 400,
                width: 500,
                height: 200
            }
        );
        assert_eq!(frames[0].1.width, 500);

        let mut tree = nested();
        let to = Rect {
            x: 400,
            width: 600,
            ..from
        };
        assert!(resize(&mut tree, 0, 2, from, to, &none));
        let frames = frames_of(&tree);
        assert_eq!(frames[0].1.width, 400);
        assert_eq!(frames[1].1.x, 400);
        assert_eq!(frames[2].1.x, 400);
    }

    #[test]
    fn a_corner_moves_both_of_its_edges() {
        let mut tree = nested();
        let from = Rect {
            x: 500,
            y: 0,
            width: 500,
            height: 300,
        };
        let to = Rect {
            x: 400,
            y: 0,
            width: 600,
            height: 400,
        };
        assert!(resize(&mut tree, 0, 2, from, to, &none));
        let frames = frames_of(&tree);
        assert_eq!(frames[0].1.width, 400);
        assert_eq!(frames[1].1.height, 400);
    }

    #[test]
    fn outer_edges_and_accordions_change_nothing() {
        let mut tree = nested();
        let from = Rect {
            x: 500,
            y: 0,
            width: 500,
            height: 300,
        };
        let to = Rect {
            x: 500,
            y: 0,
            width: 700,
            height: 300,
        };
        assert!(!resize(&mut tree, 0, 2, from, to, &none));
        assert_eq!(tree, nested());

        let mut accordion = Container {
            orientation: Some(Orientation::Horizontal),
            mode: Mode::Accordion,
            children: vec![window(1, 1.0), window(2, 1.0)],
        };
        let from = Rect {
            x: 0,
            y: 0,
            width: 900,
            height: 600,
        };
        let to = Rect { width: 700, ..from };
        assert!(!resize(&mut accordion, 30, 1, from, to, &none));
    }

    #[test]
    fn a_neighbour_keeps_the_size_its_app_needs() {
        let mut tree = nested();
        let from = Rect {
            x: 500,
            y: 0,
            width: 500,
            height: 300,
        };
        let to = Rect {
            x: 400,
            width: 600,
            ..from
        };
        let minimum = |id: WindowId| if id == 1 { (450, 0) } else { (0, 0) };
        assert!(resize(&mut tree, 0, 2, from, to, &minimum));
        assert_eq!(frames_of(&tree)[0].1.width, 450);
        let mut tree = nested();
        let tight = |id: WindowId| if id == 1 { (500, 0) } else { (0, 0) };
        assert!(!resize(&mut tree, 0, 2, from, to, &tight));
    }

    #[test]
    fn every_edge_of_an_accordion_member_tiles_back() {
        let mut tree = Container {
            orientation: Some(Orientation::Horizontal),
            mode: Mode::Tiles,
            children: vec![
                window(1, 1.0),
                Child {
                    node: Node::Container(Container {
                        orientation: Some(Orientation::Vertical),
                        mode: Mode::Accordion,
                        children: vec![window(2, 1.0), window(3, 1.0)],
                    }),
                    weight: 1.0,
                },
            ],
        };
        let before = tree.clone();
        let from = Rect {
            x: 500,
            y: 0,
            width: 500,
            height: 570,
        };
        let to = Rect {
            x: 400,
            width: 600,
            ..from
        };
        assert!(!resize(&mut tree, 30, 2, from, to, &none));
        assert_eq!(tree, before);
    }
}
