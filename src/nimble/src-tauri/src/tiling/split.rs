//! The Split layout: each new window halves the tile it opens beside.

use super::tree::{Child, Container, InnerGaps, Mode, Node, Orientation, Rect, WindowId};

/// The smallest tile Split makes before it stacks windows in an Accordion.
pub(super) const LEAST_WIDTH: i32 = 400;
pub(super) const LEAST_HEIGHT: i32 = 300;

fn child(node: Node) -> Child {
    Child { node, weight: 1.0 }
}

/// Whether `rect` halved along `orientation` leaves two tiles of at least
/// `least` (width, height), with `gap` between them.
fn halves(rect: Rect, orientation: Orientation, gap: InnerGaps, least: (i32, i32)) -> bool {
    match orientation {
        Orientation::Horizontal => {
            (rect.width - gap.horizontal) / 2 >= least.0 && rect.height >= least.1
        }
        Orientation::Vertical => {
            (rect.height - gap.vertical) / 2 >= least.1 && rect.width >= least.0
        }
    }
}

fn half(rect: Rect, orientation: Orientation, gap: InnerGaps) -> Rect {
    match orientation {
        Orientation::Horizontal => {
            let width = (rect.width - gap.horizontal) / 2;
            Rect {
                x: rect.x + width + gap.horizontal,
                width: rect.width - width - gap.horizontal,
                ..rect
            }
        }
        Orientation::Vertical => {
            let height = (rect.height - gap.vertical) / 2;
            Rect {
                y: rect.y + height + gap.vertical,
                height: rect.height - height - gap.vertical,
                ..rect
            }
        }
    }
}

/// The smallest tile, raised to a window's own minimum size.
pub(super) fn least(minimum: (i32, i32)) -> (i32, i32) {
    (minimum.0.max(LEAST_WIDTH), minimum.1.max(LEAST_HEIGHT))
}

/// Arranges `ids` as a spiral in their order: each window takes half of what
/// is left, along its longer side, until a half would be below the smallest
/// tile, when the rest share an Accordion.
pub(super) fn spiral(ids: &[WindowId], area: Rect, gap: InnerGaps) -> Container {
    let orientation = Orientation::automatic(area);
    let mut root = Container {
        orientation: Some(orientation),
        mode: Mode::Split,
        children: Vec::new(),
    };
    match ids {
        [] => {}
        [only] => root.children.push(child(Node::Window(*only))),
        [first, rest @ ..] => {
            let least = least((0, 0));
            if halves(area, orientation, gap, least) {
                root.children.push(child(Node::Window(*first)));
                root.children
                    .push(child(build(rest, half(area, orientation, gap), gap, least)));
            } else {
                let mut group = Container {
                    mode: Mode::Accordion,
                    ..Container::default()
                };
                group.insert_all(ids);
                root.children.push(child(Node::Container(group)));
            }
        }
    }
    root
}

fn build(ids: &[WindowId], rect: Rect, gap: InnerGaps, least: (i32, i32)) -> Node {
    let [first, rest @ ..] = ids else {
        unreachable!("a branch always holds a window")
    };
    if rest.is_empty() {
        return Node::Window(*first);
    }
    let orientation = Orientation::automatic(rect);
    if !halves(rect, orientation, gap, least) {
        let mut group = Container {
            orientation: Some(orientation),
            mode: Mode::Accordion,
            children: Vec::new(),
        };
        group.insert_all(ids);
        return Node::Container(group);
    }
    Node::Container(Container {
        orientation: Some(orientation),
        mode: Mode::Tiles,
        children: vec![
            child(Node::Window(*first)),
            child(build(rest, half(rect, orientation, gap), gap, least)),
        ],
    })
}

/// Where Split opens a new window: the tile it halves and the window's place.
pub(super) struct Opening {
    pub area: Rect,
    pub gap: InnerGaps,
    pub padding: i32,
    pub focus: Option<WindowId>,
    pub minimum: (i32, i32),
}

/// Opens `id` after the focused window, halving its tile along the longer
/// side, or in an Accordion with it when a half would be below the smallest
/// tile. Without a focused window it opens after the last one.
pub(super) fn insert(tree: &mut Container, id: WindowId, opening: &Opening) {
    let frames = tree.frames(opening.area, opening.gap, opening.padding, opening.focus);
    let Some(&(anchor, rect)) = opening
        .focus
        .and_then(|focus| frames.iter().find(|(window, _)| *window == focus))
        .or_else(|| frames.last())
    else {
        tree.orientation = Some(Orientation::automatic(opening.area));
        tree.insert(id);
        return;
    };
    let orientation = Orientation::automatic(rect);
    let fits = halves(rect, orientation, opening.gap, least(opening.minimum));
    let root = tree
        .orientation
        .unwrap_or_else(|| Orientation::automatic(opening.area));
    split_beside(tree, root, anchor, id, orientation, fits);
}

fn split_beside(
    container: &mut Container,
    own: Orientation,
    anchor: WindowId,
    id: WindowId,
    orientation: Orientation,
    fits: bool,
) -> bool {
    let own = container.orientation.unwrap_or(own);
    if let Some(index) = container
        .children
        .iter()
        .position(|c| c.node == Node::Window(anchor))
    {
        if container.mode == Mode::Accordion {
            container.insert_beside(anchor, id, true);
        } else if fits && container.children.len() == 1 {
            container.orientation = Some(orientation);
            container.insert_beside(anchor, id, true);
        } else {
            container.children[index].node = Node::Container(Container {
                orientation: Some(orientation),
                mode: if fits { Mode::Tiles } else { Mode::Accordion },
                children: vec![child(Node::Window(anchor)), child(Node::Window(id))],
            });
        }
        return true;
    }
    container.children.iter_mut().any(|c| match &mut c.node {
        Node::Container(inner) => {
            split_beside(inner, own.opposite(), anchor, id, orientation, fits)
        }
        Node::Window(_) => false,
    })
}

/// Turns the split holding `id` between side by side and top and bottom.
pub(super) fn rotate(tree: &mut Container, id: WindowId, area: Rect) -> Result<(), String> {
    let root = tree
        .orientation
        .unwrap_or_else(|| Orientation::automatic(area));
    if rotate_in(tree, root, id) {
        Ok(())
    } else {
        Err("Focus a tiled window first.".into())
    }
}

fn rotate_in(container: &mut Container, own: Orientation, id: WindowId) -> bool {
    let own = container.orientation.unwrap_or(own);
    if container
        .children
        .iter()
        .any(|c| c.node == Node::Window(id))
    {
        container.orientation = Some(own.opposite());
        return true;
    }
    container.children.iter_mut().any(|c| match &mut c.node {
        Node::Container(inner) => rotate_in(inner, own.opposite(), id),
        Node::Window(_) => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Rect = Rect {
        x: 0,
        y: 0,
        width: 1600,
        height: 1000,
    };
    const PORTRAIT: Rect = Rect {
        x: 0,
        y: 0,
        width: 1000,
        height: 1600,
    };
    const NO_GAPS: InnerGaps = InnerGaps::all(0);

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn open(tree: &mut Container, area: Rect, focus: Option<WindowId>, id: WindowId) {
        insert(
            tree,
            id,
            &Opening {
                area,
                gap: NO_GAPS,
                padding: 0,
                focus,
                minimum: (0, 0),
            },
        );
    }

    fn opened(area: Rect, count: WindowId) -> Container {
        let mut tree = Container {
            mode: Mode::Split,
            ..Container::default()
        };
        for id in 1..=count {
            let focus = (id > 1).then_some(id - 1);
            open(&mut tree, area, focus, id);
        }
        tree
    }

    fn frames(tree: &Container, area: Rect) -> Vec<(WindowId, Rect)> {
        let mut frames = tree.frames(area, NO_GAPS, 0, None);
        frames.sort_by_key(|(id, _)| *id);
        frames
    }

    #[test]
    fn each_new_window_halves_the_focused_tile_along_its_longer_side() {
        let tree = opened(LAPTOP, 3);
        assert_eq!(
            frames(&tree, LAPTOP),
            [
                (1, rect(0, 0, 800, 1000)),
                (2, rect(800, 0, 800, 500)),
                (3, rect(800, 500, 800, 500)),
            ]
        );
    }

    #[test]
    fn a_new_window_opens_after_the_focused_one_not_the_last() {
        let mut tree = opened(LAPTOP, 2);
        open(&mut tree, LAPTOP, Some(1), 3);
        assert_eq!(
            frames(&tree, LAPTOP),
            [
                (1, rect(0, 0, 800, 500)),
                (2, rect(800, 0, 800, 1000)),
                (3, rect(0, 500, 800, 500)),
            ]
        );
    }

    #[test]
    fn a_portrait_display_splits_top_and_bottom_first() {
        let tree = opened(PORTRAIT, 2);
        assert_eq!(
            frames(&tree, PORTRAIT),
            [(1, rect(0, 0, 1000, 800)), (2, rect(0, 800, 1000, 800))]
        );
    }

    #[test]
    fn a_window_past_the_smallest_tile_joins_the_focused_one_in_an_accordion() {
        let tree = opened(LAPTOP, 6);
        let accordion = tree.has_accordion();
        assert!(accordion, "{tree:?}");
        for (_, frame) in tree.frames(LAPTOP, NO_GAPS, 0, Some(6)) {
            assert!(frame.width >= LEAST_WIDTH && frame.height >= LEAST_HEIGHT);
        }
    }

    #[test]
    fn an_app_minimum_size_stacks_sooner() {
        let mut tree = opened(LAPTOP, 1);
        insert(
            &mut tree,
            2,
            &Opening {
                area: LAPTOP,
                gap: NO_GAPS,
                padding: 0,
                focus: Some(1),
                minimum: (900, 0),
            },
        );
        assert!(tree.has_accordion());
    }

    #[test]
    fn closing_a_window_gives_its_half_back_to_its_neighbour() {
        let mut tree = opened(LAPTOP, 3);
        tree.remove(3, Orientation::Horizontal);
        assert_eq!(
            frames(&tree, LAPTOP),
            [(1, rect(0, 0, 800, 1000)), (2, rect(800, 0, 800, 1000))]
        );
    }

    #[test]
    fn entering_split_arranges_the_windows_as_a_spiral_in_their_order() {
        let tree = spiral(&[4, 5, 6, 7], LAPTOP, NO_GAPS);
        assert_eq!(tree.windows(), [4, 5, 6, 7]);
        assert_eq!(
            frames(&tree, LAPTOP),
            [
                (4, rect(0, 0, 800, 1000)),
                (5, rect(800, 0, 800, 500)),
                (6, rect(800, 500, 400, 500)),
                (7, rect(1200, 500, 400, 500)),
            ]
        );
    }

    #[test]
    fn a_spiral_stacks_the_windows_left_once_tiles_would_be_too_small() {
        let tree = spiral(&[1, 2, 3, 4, 5, 6, 7], LAPTOP, NO_GAPS);
        assert!(tree.has_accordion());
        assert_eq!(tree.windows(), [1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn rotate_split_turns_the_focused_windows_split() {
        let mut tree = opened(LAPTOP, 3);
        rotate(&mut tree, 3, LAPTOP).unwrap();
        assert_eq!(
            frames(&tree, LAPTOP),
            [
                (1, rect(0, 0, 800, 1000)),
                (2, rect(800, 0, 400, 1000)),
                (3, rect(1200, 0, 400, 1000)),
            ]
        );
        rotate(&mut tree, 1, LAPTOP).unwrap();
        assert_eq!(frames(&tree, LAPTOP)[0], (1, rect(0, 0, 1600, 500)));
    }

    #[test]
    fn rotate_split_turns_a_tiles_group_too() {
        let mut tree = Container::default();
        tree.insert_all(&[1, 2]);
        rotate(&mut tree, 2, LAPTOP).unwrap();
        assert_eq!(
            frames(&tree, LAPTOP),
            [(1, rect(0, 0, 1600, 500)), (2, rect(0, 500, 1600, 500))]
        );
        assert!(rotate(&mut tree, 9, LAPTOP).is_err());
    }
}
