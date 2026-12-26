//! The Main and stack layout: large main windows beside a stack of the rest.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::split::{LEAST_HEIGHT, LEAST_WIDTH};
use super::tree::{Child, Container, InnerGaps, Mode, Node, Orientation, Rect, WindowId};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    /// Centre on a display at least twice as wide as tall, left on other
    /// landscape displays and top on portrait ones.
    #[default]
    Auto,
    Left,
    Right,
    Top,
    Bottom,
    Centre,
}

impl Side {
    /// The side a display of `area`'s shape uses.
    pub fn resolve(self, area: Rect) -> Self {
        match self {
            Self::Auto if area.width >= area.height * 2 => Self::Centre,
            Self::Auto if area.width >= area.height => Self::Left,
            Self::Auto => Self::Top,
            side => side,
        }
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum StackStyle {
    #[default]
    Tiles,
    Accordion,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum NewWindow {
    #[default]
    Stack,
    Main,
}

pub const DEFAULT_SIZE: i32 = 60;
pub const LEAST_SIZE: i32 = 20;
pub const MOST_SIZE: i32 = 80;

/// `[tiling.mainAndStack]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct MainAndStackConfig {
    pub side: Side,
    /// The main area's share of the display, in percent.
    #[schemars(range(min = 20, max = 80))]
    pub size: i32,
    pub stack: StackStyle,
    pub new_window: NewWindow,
}

impl Default for MainAndStackConfig {
    fn default() -> Self {
        Self {
            side: Side::Auto,
            size: DEFAULT_SIZE,
            stack: StackStyle::Tiles,
            new_window: NewWindow::Stack,
        }
    }
}

/// A display entry's own `side` and `size`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayMainAndStack {
    pub side: Option<Side>,
    #[schemars(range(min = 20, max = 80))]
    pub size: Option<i32>,
}

/// A Workspace's main count and main size, changed by its actions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MainArea {
    pub count: usize,
    /// The main size in percent, when Grow, Shrink or a drag changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
}

impl Default for MainArea {
    fn default() -> Self {
        Self {
            count: 1,
            size: None,
        }
    }
}

/// What a Main and stack arrangement needs to know.
pub struct Arrangement {
    pub side: Side,
    pub size: f64,
    pub stack: StackStyle,
    pub count: usize,
}

fn child(node: Node, weight: f64) -> Child {
    Child { node, weight }
}

fn group(ids: &[WindowId], orientation: Orientation, mode: Mode) -> Node {
    match ids {
        [only] => Node::Window(*only),
        _ => {
            let mut group = Container {
                orientation: Some(orientation),
                mode,
                children: Vec::new(),
            };
            group.insert_all(ids);
            Node::Container(group)
        }
    }
}

fn stack_mode(count: usize, length: i32, gap: i32, style: StackStyle, least: i32) -> Mode {
    let count = count.max(1) as i32;
    let each = (length - gap * (count - 1)) / count;
    if style == StackStyle::Accordion || each < least {
        Mode::Accordion
    } else {
        Mode::Tiles
    }
}

fn across_stack(side: Side, area: Rect, gap: InnerGaps) -> (i32, i32, i32) {
    match side {
        Side::Top | Side::Bottom => (area.width, gap.horizontal, LEAST_WIDTH),
        _ => (area.height, gap.vertical, LEAST_HEIGHT),
    }
}

/// Arranges `ids`, main windows first, with `count` of them in the main area.
pub fn arrange(ids: &[WindowId], how: &Arrangement, area: Rect, gap: InnerGaps) -> Container {
    let side = how.side.resolve(area);
    let axis = match side {
        Side::Top | Side::Bottom => Orientation::Vertical,
        _ => Orientation::Horizontal,
    };
    let across = axis.opposite();
    let mut root = Container {
        orientation: Some(axis),
        mode: Mode::MainAndStack,
        children: Vec::new(),
    };
    if ids.len() < 2 {
        root.insert_all(ids);
        return root;
    }
    let count = how.count.clamp(1, ids.len() - 1);
    let (main, stack) = ids.split_at(count);
    let size = how.size.clamp(f64::from(LEAST_SIZE), f64::from(MOST_SIZE)) / 100.0;
    let (length, gap_across, least) = across_stack(side, area, gap);
    let main_node = group(main, across, Mode::Tiles);
    if side == Side::Centre && stack.len() > 1 {
        let left: Vec<_> = stack.iter().copied().step_by(2).collect();
        let right: Vec<_> = stack.iter().copied().skip(1).step_by(2).collect();
        let mode = stack_mode(left.len(), length, gap_across, how.stack, least);
        let side_share = (1.0 - size) / 2.0;
        root.children = vec![
            child(group(&left, across, mode), side_share),
            child(main_node, size),
            child(group(&right, across, mode), side_share),
        ];
        return root;
    }
    let mode = stack_mode(stack.len(), length, gap_across, how.stack, least);
    let stack_node = child(group(stack, across, mode), 1.0 - size);
    let main_node = child(main_node, size);
    root.children = match side {
        Side::Right | Side::Bottom => vec![stack_node, main_node],
        _ => vec![main_node, stack_node],
    };
    root
}

fn branch(node: &Node) -> Vec<WindowId> {
    match node {
        Node::Window(id) => vec![*id],
        Node::Container(group) => group.windows(),
    }
}

/// How a Main and stack tree was last arranged: the area, side and stack
/// style it was arranged for, the main size it was given, its main windows
/// and every window it held.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub area: Rect,
    pub side: Side,
    pub stack: StackStyle,
    pub share: f64,
    pub branches: usize,
    pub room: Vec<Room>,
    pub main: Vec<WindowId>,
    pub windows: Vec<WindowId>,
}

impl Shape {
    pub fn swap_in(&mut self, leaves: WindowId, arrives: WindowId) {
        for id in self.main.iter_mut().chain(&mut self.windows) {
            if *id == leaves {
                *id = arrives;
            }
        }
    }

    pub fn renumber(&mut self, ids: &BTreeMap<WindowId, WindowId>) {
        for list in [&mut self.main, &mut self.windows] {
            *list = list.iter().filter_map(|id| ids.get(id).copied()).collect();
        }
    }
}

fn sorted(mut ids: Vec<WindowId>) -> Vec<WindowId> {
    ids.sort_unstable();
    ids
}

/// Where the main area sits among the root's children of a tree arranged
/// with `side` (already resolved).
fn main_slot(side: Side, children: usize) -> Option<usize> {
    match (side, children) {
        (Side::Centre, 3) | (Side::Right | Side::Bottom, 2) => Some(1),
        (_, 2) => Some(0),
        _ => None,
    }
}

/// The main area's index and windows when the tree still has the shape it
/// was arranged with: the same main windows, or the same windows with Move
/// or a drag having swapped some between the main area and the stack. A
/// window that joined, left or moved without a swap changes the shape.
pub fn main_area(tree: &Container, shape: &Shape) -> Option<(usize, Vec<WindowId>)> {
    tree.orientation?;
    if tree.children.len() != shape.branches {
        return None;
    }
    let index = main_slot(shape.side, shape.branches)?;
    let main = branch(&tree.children[index].node);
    let same = sorted(main.clone()) == sorted(shape.main.clone());
    let swapped =
        main.len() == shape.main.len() && sorted(tree.windows()) == sorted(shape.windows.clone());
    (same || swapped).then_some((index, main))
}

/// The main area's index when the tree still has the shape it was arranged
/// with.
pub fn main_index(tree: &Container, shape: &Shape) -> Option<usize> {
    main_area(tree, shape).map(|(index, _)| index)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Room {
    Enough,
    Short { made_accordion: bool },
}

fn crowded(count: usize, side: Side, area: Rect, gap: InnerGaps) -> bool {
    let (length, gap, least) = across_stack(side, area, gap);
    stack_mode(count, length, gap, StackStyle::Tiles, least) == Mode::Accordion
}

pub fn fit_stacks(
    tree: &mut Container,
    main: usize,
    shape: &Shape,
    area: Rect,
    gap: InnerGaps,
) -> Vec<Room> {
    let stacks = tree.children.iter_mut().zip(&shape.room).enumerate();
    stacks
        .map(|(index, (child, before))| {
            let Node::Container(stack) = &mut child.node else {
                return Room::Enough;
            };
            if index == main {
                return Room::Enough;
            }
            let short = crowded(stack.children.len(), shape.side, area, gap);
            match (*before, short) {
                (Room::Enough, true) => {
                    let made_accordion = stack.mode != Mode::Accordion;
                    stack.mode = Mode::Accordion;
                    Room::Short { made_accordion }
                }
                (Room::Short { made_accordion }, true) => Room::Short {
                    made_accordion: made_accordion && stack.mode == Mode::Accordion,
                },
                (Room::Short { made_accordion }, false) => {
                    if made_accordion {
                        stack.mode = Mode::Tiles;
                    }
                    Room::Enough
                }
                (Room::Enough, false) => Room::Enough,
            }
        })
        .collect()
}

/// The shape a tree arranged with `side` (already resolved) and `stack`
/// shows, also for a tree restored after a restart.
pub fn infer(
    tree: &Container,
    side: Side,
    stack: StackStyle,
    area: Rect,
    gap: InnerGaps,
) -> Option<Shape> {
    tree.orientation?;
    let index = main_slot(side, tree.children.len())?;
    let room = tree
        .children
        .iter()
        .enumerate()
        .map(|(at, child)| match &child.node {
            Node::Container(group)
                if at != index && crowded(group.children.len(), side, area, gap) =>
            {
                Room::Short {
                    made_accordion: stack == StackStyle::Tiles && group.mode == Mode::Accordion,
                }
            }
            _ => Room::Enough,
        })
        .collect();
    Some(Shape {
        area,
        side,
        stack,
        share: share(tree, index),
        branches: tree.children.len(),
        room,
        main: branch(&tree.children[index].node),
        windows: tree.windows(),
    })
}

/// The main area's share of the tree, in percent.
pub fn share(tree: &Container, index: usize) -> f64 {
    let total: f64 = tree
        .children
        .iter()
        .map(|c| c.weight.max(f64::EPSILON))
        .sum();
    tree.children[index].weight.max(f64::EPSILON) / total * 100.0
}

/// Gives the main area `size` percent and shares the rest evenly between
/// the stacks, keeping everything inside them.
pub fn set_share(tree: &mut Container, index: usize, size: f64) {
    let size = size.clamp(f64::from(LEAST_SIZE), f64::from(MOST_SIZE)) / 100.0;
    let others = tree.children.len().saturating_sub(1).max(1) as f64;
    for (at, child) in tree.children.iter_mut().enumerate() {
        child.weight = if at == index {
            size
        } else {
            (1.0 - size) / others
        };
    }
}

/// The windows of a tree, main windows first and the stack from its top. A
/// tree that is not arranged yet keeps its own order. Windows that left the
/// main area are dropped from it, and stacks that lost a branch still read
/// back in turn.
pub fn order(tree: &Container, shape: Option<&Shape>) -> Vec<WindowId> {
    let Some(shape) = shape.filter(|_| tree.orientation.is_some()) else {
        return tree.windows();
    };
    let all = tree.windows();
    let mut out: Vec<WindowId> = match main_area(tree, shape) {
        Some((_, main)) => main,
        None => shape
            .main
            .iter()
            .copied()
            .filter(|id| all.contains(id))
            .collect(),
    };
    let stacks: Vec<Vec<WindowId>> = tree
        .children
        .iter()
        .map(|c| {
            branch(&c.node)
                .into_iter()
                .filter(|id| !out.contains(id))
                .collect::<Vec<_>>()
        })
        .filter(|ids| !ids.is_empty())
        .collect();
    match (shape.side, stacks.as_slice()) {
        (Side::Centre, [left, right]) => {
            for index in 0..left.len().max(right.len()) {
                out.extend(left.get(index));
                out.extend(right.get(index));
            }
        }
        _ => out.extend(stacks.into_iter().flatten()),
    }
    out
}

/// Evens out the sizes inside each stack, leaving the main size to the
/// next layout pass.
pub fn balance_stacks(tree: &mut Container) {
    for child in &mut tree.children {
        if let Node::Container(inner) = &mut child.node {
            inner.balance();
        }
    }
}

/// Where a new window joins `order`: the top of the stack or the main area.
pub fn join(order: &mut Vec<WindowId>, ids: &[WindowId], count: usize, new_window: NewWindow) {
    let at = match new_window {
        NewWindow::Main => 0,
        NewWindow::Stack => count.min(order.len()),
    };
    for (offset, id) in ids.iter().enumerate() {
        order.insert(at + offset, *id);
    }
}

/// Make main: swaps `id` with the first main window, or a main window with
/// the top of the stack.
pub fn make_main(order: &mut [WindowId], id: WindowId, count: usize) -> Result<(), String> {
    let index = order
        .iter()
        .position(|w| *w == id)
        .ok_or("Focus a tiled window first.")?;
    if order.len() < 2 {
        return Err("Make main needs a window in the stack.".into());
    }
    let count = count.clamp(1, order.len() - 1);
    let other = if index < count { count } else { 0 };
    order.swap(index, other);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_GAPS: InnerGaps = InnerGaps::all(0);

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn how(side: Side, count: usize) -> Arrangement {
        Arrangement {
            side,
            size: 60.0,
            stack: StackStyle::Tiles,
            count,
        }
    }

    fn frames(tree: &Container, area: Rect) -> Vec<(WindowId, Rect)> {
        let mut frames = tree.frames(area, NO_GAPS, 0, None);
        frames.sort_by_key(|(id, _)| *id);
        frames
    }

    const LAPTOP: Rect = Rect {
        x: 0,
        y: 0,
        width: 1600,
        height: 1000,
    };

    #[test]
    fn the_main_window_takes_sixty_percent_and_the_rest_stack_beside_it() {
        let tree = arrange(&[1, 2, 3], &how(Side::Auto, 1), LAPTOP, NO_GAPS);
        assert_eq!(
            frames(&tree, LAPTOP),
            [
                (1, rect(0, 0, 960, 1000)),
                (2, rect(960, 0, 640, 500)),
                (3, rect(960, 500, 640, 500)),
            ]
        );
    }

    #[test]
    fn auto_picks_centre_on_wide_left_on_landscape_and_top_on_portrait() {
        assert_eq!(Side::Auto.resolve(rect(0, 0, 3440, 1440)), Side::Centre);
        assert_eq!(Side::Auto.resolve(LAPTOP), Side::Left);
        assert_eq!(Side::Auto.resolve(rect(0, 0, 1000, 1600)), Side::Top);
        assert_eq!(Side::Right.resolve(rect(0, 0, 1000, 1600)), Side::Right);
    }

    #[test]
    fn every_side_puts_the_main_area_there() {
        let area = rect(0, 0, 2000, 1000);
        let main = |side| {
            let tree = arrange(&[1, 2, 3], &how(side, 1), area, NO_GAPS);
            frames(&tree, area)[0].1
        };
        assert_eq!(main(Side::Left), rect(0, 0, 1200, 1000));
        assert_eq!(main(Side::Right), rect(800, 0, 1200, 1000));
        assert_eq!(main(Side::Top), rect(0, 0, 2000, 600));
        assert_eq!(main(Side::Bottom), rect(0, 400, 2000, 600));
        assert_eq!(main(Side::Centre), rect(400, 0, 1200, 1000));
    }

    #[test]
    fn centre_fills_both_stacks_in_turn_and_reads_back_in_order() {
        let area = rect(0, 0, 3000, 1000);
        let tree = arrange(&[1, 2, 3, 4], &how(Side::Centre, 1), area, NO_GAPS);
        let frames = frames(&tree, area);
        assert_eq!(frames[1].1.x, 0);
        assert_eq!(frames[2].1.x, 2400);
        assert_eq!(frames[3].1.x, 0);
        let shape = infer(&tree, Side::Centre, StackStyle::Tiles, area, NO_GAPS).unwrap();
        assert_eq!(shape.main, [1]);
        assert_eq!(order(&tree, Some(&shape)), [1, 2, 3, 4]);
    }

    #[test]
    fn a_centre_tree_that_lost_a_stack_or_its_main_window_reads_back_in_order() {
        let area = rect(0, 0, 3000, 1000);
        let mut tree = arrange(&[1, 2, 3], &how(Side::Centre, 1), area, NO_GAPS);
        let shape = infer(&tree, Side::Centre, StackStyle::Tiles, area, NO_GAPS).unwrap();
        let mut closed = tree.clone();
        closed.remove(3, Orientation::Horizontal);
        assert_eq!(main_index(&closed, &shape), None);
        assert_eq!(order(&closed, Some(&shape)), [1, 2]);
        tree.remove(1, Orientation::Horizontal);
        assert_eq!(order(&tree, Some(&shape)), [2, 3]);
    }

    #[test]
    fn a_share_is_read_and_set_on_the_main_area_only() {
        let ids: Vec<_> = (1..=3).collect();
        let mut tree = arrange(&ids, &how(Side::Right, 1), LAPTOP, NO_GAPS);
        let shape = infer(&tree, Side::Right, StackStyle::Tiles, LAPTOP, NO_GAPS).unwrap();
        let index = main_index(&tree, &shape).unwrap();
        assert_eq!(index, 1);
        if let Node::Container(stack) = &mut tree.children[0].node {
            stack.children[0].weight = 3.0;
        }
        set_share(&mut tree, index, 70.0);
        assert!((share(&tree, index) - 70.0).abs() < 1e-9);
        let Node::Container(stack) = &tree.children[0].node else {
            panic!("the stack is a group");
        };
        assert!((stack.children[0].weight - 3.0).abs() < 1e-9);
        balance_stacks(&mut tree);
        let Node::Container(stack) = &tree.children[0].node else {
            panic!("the stack is a group");
        };
        assert!((stack.children[0].weight - stack.children[1].weight).abs() < 1e-9);
    }

    #[test]
    fn a_stack_past_the_smallest_tile_becomes_an_accordion() {
        let ids: Vec<_> = (1..=6).collect();
        let tree = arrange(&ids, &how(Side::Left, 1), LAPTOP, NO_GAPS);
        assert!(tree.has_accordion());
        let tree = arrange(&ids[..4], &how(Side::Left, 1), LAPTOP, NO_GAPS);
        assert!(!tree.has_accordion());
        let accordion = Arrangement {
            stack: StackStyle::Accordion,
            ..how(Side::Left, 1)
        };
        assert!(arrange(&ids[..3], &accordion, LAPTOP, NO_GAPS).has_accordion());
    }

    #[test]
    fn more_main_windows_share_the_main_area_and_at_least_one_stays_in_the_stack() {
        let tree = arrange(&[1, 2, 3], &how(Side::Left, 2), LAPTOP, NO_GAPS);
        assert_eq!(
            frames(&tree, LAPTOP),
            [
                (1, rect(0, 0, 960, 500)),
                (2, rect(0, 500, 960, 500)),
                (3, rect(960, 0, 640, 1000)),
            ]
        );
        let tree = arrange(&[1, 2, 3], &how(Side::Left, 9), LAPTOP, NO_GAPS);
        assert_eq!(
            infer(&tree, Side::Left, StackStyle::Tiles, LAPTOP, NO_GAPS)
                .unwrap()
                .main,
            [1, 2]
        );
    }

    #[test]
    fn a_right_side_tree_reads_back_main_first() {
        let tree = arrange(&[1, 2, 3], &how(Side::Right, 1), LAPTOP, NO_GAPS);
        let shape = infer(&tree, Side::Right, StackStyle::Tiles, LAPTOP, NO_GAPS).unwrap();
        assert_eq!(order(&tree, Some(&shape)), [1, 2, 3]);
        assert!((shape.share - 60.0).abs() < 1e-9);
    }

    #[test]
    fn new_windows_join_the_top_of_the_stack_or_the_main_area() {
        let mut order = vec![1, 2, 3];
        join(&mut order, &[4], 1, NewWindow::Stack);
        assert_eq!(order, [1, 4, 2, 3]);
        join(&mut order, &[5], 1, NewWindow::Main);
        assert_eq!(order, [5, 1, 4, 2, 3]);
    }

    #[test]
    fn make_main_swaps_with_the_first_main_or_the_top_of_the_stack() {
        let mut order = vec![1, 2, 3];
        make_main(&mut order, 3, 1).unwrap();
        assert_eq!(order, [3, 2, 1]);
        make_main(&mut order, 3, 1).unwrap();
        assert_eq!(order, [2, 3, 1]);
        assert!(make_main(&mut [1], 1, 1).is_err());
    }
}
