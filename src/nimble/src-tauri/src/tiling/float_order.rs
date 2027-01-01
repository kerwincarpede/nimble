use super::{Engine, Observed, Rect, Screen, TOLERANCE, Tiler, WindowId, screen_for};

const RAISE_TRIES: u8 = 3;

#[derive(Default)]
pub(super) struct FloatRaises {
    last: Option<(WindowId, Vec<WindowId>)>,
    tries: u8,
    filling: Option<WindowId>,
}

impl FloatRaises {
    fn allow(&mut self, tile: WindowId, floats: &[WindowId]) -> bool {
        if floats.is_empty() {
            self.last = None;
            return false;
        }
        let same = self
            .last
            .as_ref()
            .is_some_and(|(id, last)| *id == tile && last == floats);
        if !same {
            self.last = Some((tile, floats.to_vec()));
            self.tries = 0;
        }
        self.tries += 1;
        self.tries <= RAISE_TRIES
    }
}

type Placed = (WindowId, Rect);

fn touches(a: Rect, b: Rect) -> bool {
    a.overlap(b) > 0
}

fn holds(outer: Rect, inner: Rect) -> bool {
    outer.x <= inner.x
        && outer.y <= inner.y
        && outer.x + outer.width >= inner.x + inner.width
        && outer.y + outer.height >= inner.y + inner.height
}

fn beneath_tiles(front_to_back: &[WindowId], floats: &[Placed], tiles: &[Placed]) -> Vec<WindowId> {
    let frame = |windows: &[Placed], id: WindowId| {
        windows
            .iter()
            .find(|(window, _)| *window == id)
            .map(|(_, frame)| *frame)
    };
    let covered = |at: usize| {
        frame(floats, front_to_back[at]).is_some_and(|float| {
            front_to_back[..at]
                .iter()
                .any(|&id| frame(tiles, id).is_some_and(|tile| touches(tile, float)))
        })
    };
    let Some(lowest) = (0..front_to_back.len()).rev().find(|&at| covered(at)) else {
        return Vec::new();
    };
    front_to_back[..=lowest]
        .iter()
        .rev()
        .copied()
        .filter(|&id| frame(floats, id).is_some())
        .collect()
}

struct FloatsOver {
    tile: WindowId,
    fills: bool,
    floats: Vec<Placed>,
    tiles: Vec<Placed>,
}

impl Engine {
    fn floats_over_focused_tile(
        &self,
        screens: &[Screen],
        observed: &[Observed],
    ) -> Option<FloatsOver> {
        let focus = self.focus.filter(|&id| self.shows(id))?;
        let tracked = self.windows.get(&focus)?;
        let key = tracked.tree.as_deref()?;
        if self.held_move.is_some() {
            return None;
        }
        let here = observed.iter().find(|window| window.id == focus)?.frame;
        let in_place = tracked
            .target
            .is_some_and(|target| here.near(target, TOLERANCE));
        let fills = self.covering.contains(&focus)
            || self.fullscreen.get(key) == Some(&focus)
            || (!in_place && holds(here, screen_for(screens, here).work_area));
        let tree_of = |id| self.windows.get(&id).map(|tracked| tracked.tree.as_deref());
        let shown = || {
            observed
                .iter()
                .filter(|window| self.shows(window.id) && !self.covering.contains(&window.id))
        };
        let floats = shown()
            .filter(|window| tree_of(window.id) == Some(None))
            .map(|window| (window.id, window.frame))
            .collect::<Vec<_>>();
        if floats.is_empty() {
            return None;
        }
        let tiles = observed
            .iter()
            .filter(|window| self.shows(window.id) && tree_of(window.id) == Some(Some(key)))
            .filter(|window| window.id == focus || !self.covering.contains(&window.id))
            .map(|window| (window.id, window.frame))
            .collect::<Vec<_>>();
        let floats = floats
            .into_iter()
            .filter(|(_, float)| tiles.iter().any(|(_, tile)| touches(*tile, *float)))
            .collect::<Vec<_>>();
        (!floats.is_empty()).then_some(FloatsOver {
            tile: focus,
            fills,
            floats,
            tiles,
        })
    }
}

impl Tiler {
    pub(super) fn keep_floats_above(&mut self, screens: &[Screen], observed: &[Observed]) {
        let Some(FloatsOver {
            tile,
            fills,
            mut floats,
            tiles,
        }) = self.engine.floats_over_focused_tile(screens, observed)
        else {
            return;
        };
        let filled = std::mem::replace(&mut self.float_raises.filling, fills.then_some(tile));
        if fills && filled == Some(tile) {
            return;
        }
        let stale = self.desktop.stale();
        floats.retain(|(id, _)| !stale.contains(id));
        let ids = floats
            .iter()
            .chain(&tiles)
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let order = self.desktop.front_to_back(&ids);
        if fills {
            if order.first().is_some_and(|front| *front != tile) {
                let _ = self.desktop.raise_unfocused(tile, tile);
            }
            return;
        }
        let beneath = beneath_tiles(&order, &floats, &tiles);
        if self.float_raises.allow(tile, &beneath) {
            for id in beneath {
                let _ = self.desktop.raise_unfocused(id, tile);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::actions::Action;
    use super::super::tests::{rect, screen, settle, window};
    use super::super::{Command, Desktop, Move, TilingConfig};
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Stack {
        windows: Vec<Observed>,
        order: Vec<WindowId>,
        focused: WindowId,
        focus_requests: usize,
        covering: BTreeSet<WindowId>,
        raises: Vec<WindowId>,
        refuses: bool,
        reads: std::cell::Cell<usize>,
    }

    impl Stack {
        fn bring_forward(&mut self, id: WindowId) {
            self.order.retain(|window| *window != id);
            self.order.insert(0, id);
        }

        fn above(&self, upper: WindowId, lower: WindowId) -> bool {
            let at = |id| self.order.iter().position(|window| *window == id).unwrap();
            at(upper) < at(lower)
        }
    }

    struct StackDesktop(Arc<Mutex<Stack>>);

    impl Desktop for StackDesktop {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self.0.lock().unwrap().windows.clone())
        }
        fn focused(&self) -> Result<WindowId, String> {
            Ok(self.0.lock().unwrap().focused)
        }
        fn focus(&self, id: WindowId) -> Result<(), String> {
            let mut stack = self.0.lock().unwrap();
            stack.focused = id;
            stack.focus_requests += 1;
            stack.bring_forward(id);
            Ok(())
        }
        fn front_to_back(&self, ids: &[WindowId]) -> Vec<WindowId> {
            let stack = self.0.lock().unwrap();
            stack.reads.set(stack.reads.get() + 1);
            let order = stack.order.iter().copied();
            order.filter(|id| ids.contains(id)).collect()
        }
        fn raise(&self, id: WindowId) -> Result<(), String> {
            let mut stack = self.0.lock().unwrap();
            stack.raises.push(id);
            if !stack.refuses {
                stack.bring_forward(id);
            }
            Ok(())
        }
        fn covering(&self) -> BTreeSet<WindowId> {
            self.0.lock().unwrap().covering.clone()
        }
        fn apply(&mut self, moves: &[Move]) {
            settle(&mut self.0.lock().unwrap().windows, moves);
        }
    }

    struct Journey {
        stack: Arc<Mutex<Stack>>,
        tiler: Tiler,
        screens: [Screen; 1],
        config: TilingConfig,
    }

    impl Journey {
        fn start() -> Self {
            let stack = Arc::new(Mutex::new(Stack {
                windows: (1..=4)
                    .map(|id| window(id, "Editor", rect(10 * id as i32, 10, 300, 300)))
                    .collect(),
                order: vec![1, 2, 3, 4],
                focused: 3,
                ..Stack::default()
            }));
            let mut journey = Self {
                tiler: Tiler::new(Box::new(StackDesktop(stack.clone()))),
                stack,
                screens: [screen("A", "Built-in", rect(0, 0, 900, 500), true)],
                config: serde_json::from_value(serde_json::json!({"inner": 0, "outer": 0}))
                    .unwrap(),
            };
            journey.tick();
            for id in [3, 4] {
                journey.click(id);
                journey
                    .tiler
                    .action(Action::Float, &journey.screens, &journey.config)
                    .unwrap();
                journey.tick();
            }
            for (id, x) in [(3, 200), (4, 300)] {
                let mut stack = journey.stack.lock().unwrap();
                let floating = stack.windows.iter_mut().find(|w| w.id == id).unwrap();
                floating.frame = rect(x, 100, 300, 200);
            }
            journey.tick();
            journey.tick();
            journey.stack.lock().unwrap().raises.clear();
            journey
        }

        fn tick(&mut self) {
            self.tiler
                .run(Command::Tick { active: true }, &self.screens, &self.config)
                .unwrap();
        }

        fn click(&mut self, id: WindowId) {
            {
                let mut stack = self.stack.lock().unwrap();
                stack.focused = id;
                stack.bring_forward(id);
            }
            self.tick();
        }

        fn above(&self, upper: WindowId, lower: WindowId) -> bool {
            self.stack.lock().unwrap().above(upper, lower)
        }
    }

    #[test]
    fn floating_windows_stay_above_a_tile_that_takes_focus() {
        let mut journey = Journey::start();
        for tile in [1, 2, 1] {
            journey.click(tile);
            assert!(journey.above(3, tile) && journey.above(4, tile), "{tile}");
            assert!(journey.above(4, 3), "the floats keep their own order");
        }
        journey.click(3);
        assert!(journey.above(3, 4));
        journey.click(1);
        assert!(journey.above(4, 1) && journey.above(3, 4));

        let stack = journey.stack.lock().unwrap();
        assert_eq!((stack.focused, stack.focus_requests), (1, 0));
    }

    #[test]
    fn a_second_click_on_the_focused_tile_leaves_the_floating_windows_above_it() {
        let mut journey = Journey::start();
        journey.click(1);
        journey.click(1);
        assert!(journey.above(3, 1) && journey.above(4, 1));
        let raised = journey.stack.lock().unwrap().raises.len();
        journey.tick();
        assert_eq!(journey.stack.lock().unwrap().raises.len(), raised);
    }

    #[test]
    fn a_tile_that_fills_the_display_stays_in_front_of_floating_windows() {
        let mut journey = Journey::start();
        let tiled = {
            let mut stack = journey.stack.lock().unwrap();
            stack.covering = [1].into();
            let game = stack.windows.iter_mut().find(|w| w.id == 1).unwrap();
            std::mem::replace(&mut game.frame, rect(0, 0, 900, 500))
        };
        journey.click(1);
        assert!(journey.above(1, 3) && journey.above(1, 4));
        {
            let mut stack = journey.stack.lock().unwrap();
            stack.covering.clear();
            stack.windows.iter_mut().find(|w| w.id == 1).unwrap().frame = tiled;
        }
        journey.tick();
        assert!(journey.above(3, 1) && journey.above(4, 1));

        journey
            .tiler
            .action(Action::Fullscreen, &journey.screens, &journey.config)
            .unwrap();
        journey.tick();
        assert!(journey.above(1, 3) && journey.above(1, 4));
        journey.click(3);
        assert!(journey.above(3, 1));
        journey.click(1);
        assert!(journey.above(1, 3) && journey.above(1, 4));
        let raises = journey.stack.lock().unwrap().raises.len();
        journey.tick();
        assert_eq!(journey.stack.lock().unwrap().raises.len(), raises);
    }

    #[test]
    fn a_floating_window_that_cannot_rise_is_left_alone_after_a_few_tries() {
        let mut journey = Journey::start();
        journey.stack.lock().unwrap().refuses = true;
        journey.click(1);
        for _ in 0..6 {
            journey.tick();
        }
        let raises = journey.stack.lock().unwrap().raises.clone();
        assert_eq!(raises, [3, 4].repeat(usize::from(RAISE_TRIES)));
    }

    #[test]
    fn the_window_order_is_read_only_while_a_floating_window_is_over_a_tile() {
        let mut journey = Journey::start();
        for window in &mut journey.stack.lock().unwrap().windows {
            if window.id > 2 {
                window.frame = rect(1000, 0, 200, 200);
            }
        }
        journey.tick();
        let reads = |journey: &Journey| journey.stack.lock().unwrap().reads.get();
        let before = reads(&journey);
        journey.click(1);
        journey.click(2);
        assert_eq!(reads(&journey), before);
    }

    #[test]
    fn only_floats_under_an_overlapping_tile_rise_with_the_floats_above_them() {
        let tiles = [(1, rect(0, 0, 500, 500)), (2, rect(500, 0, 500, 500))];
        let floats = [(3, rect(100, 100, 50, 50)), (4, rect(600, 100, 50, 50))];
        let beneath = |order: &[WindowId]| beneath_tiles(order, &floats, &tiles);
        assert!(beneath(&[3, 4, 1, 2]).is_empty());
        assert!(beneath(&[1, 4, 2]).is_empty());
        assert_eq!(beneath(&[1, 3, 4, 2]), [3]);
        assert_eq!(beneath(&[4, 1, 3, 2]), [3, 4]);
        assert_eq!(beneath(&[1, 2, 4, 3]), [3, 4]);
    }
}
