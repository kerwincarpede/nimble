//! Focus that follows the pointer: the window the pointer rests in takes
//! focus once the wait ends, unless a button, a key or a Nimble surface
//! holds it.

use std::time::{Duration, Instant};

use super::follow::whole_display;
use crate::tiling::{Observed, Screen, tree::Rect, tree::WindowId};

pub(crate) const DESKTOP_DECIDES: &str =
    "Your desktop decides whether focus follows the pointer. Set it in the desktop's own settings.";

pub const DEFAULT_DELAY_MS: u32 = 150;
pub const MAX_DELAY_MS: u32 = 1000;
const KEY_HOLD: Duration = Duration::from_millis(500);
const TILES_CATCH_UP: Duration = Duration::from_millis(1500);

/// The tiling table with `[tiling.pointer] focusFollows` set, keeping
/// everything else.
pub fn with_focus_follows(tiling: Option<serde_json::Value>, on: bool) -> serde_json::Value {
    let mut tiling = match tiling {
        Some(serde_json::Value::Object(fields)) => fields,
        _ => serde_json::Map::new(),
    };
    let pointer = tiling
        .entry("pointer")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if !pointer.is_object() {
        *pointer = serde_json::Value::Object(serde_json::Map::new());
    }
    if let Some(pointer) = pointer.as_object_mut() {
        pointer.insert("focusFollows".into(), serde_json::Value::Bool(on));
    }
    serde_json::Value::Object(tiling)
}

/// What keeps focus where it is while the pointer moves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Holds {
    pub button: bool,
    pub key: bool,
    pub surface: bool,
    pub covered: bool,
}

#[derive(Clone, Copy, Debug)]
struct Target {
    id: WindowId,
    frame: Rect,
    /// A window takes focus from the pointer only when it sits wholly on one
    /// display and no other window overlaps it, so Accordion's back windows,
    /// Scrolling's side windows and anything under a floating window are left
    /// to a click.
    takes_focus: bool,
}

/// Focus that follows the pointer. The window list is read only when the
/// windows change, so each pointer motion is one walk over cached frames.
#[derive(Debug, Default)]
pub struct Hover {
    targets: Vec<Target>,
    screen_bounds: Vec<Rect>,
    order: Vec<usize>,
    last: Option<(i32, i32)>,
    over: Option<WindowId>,
    pending: Option<(WindowId, Instant)>,
    unsure: bool,
    key_until: Option<Instant>,
}

fn wholly_on_screen(frame: Rect, screens: &[Rect]) -> bool {
    frame.width > 0
        && frame.height > 0
        && screens.iter().any(|screen| screen.shared(frame) == frame)
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

impl Hover {
    /// Takes the windows as they are now. A window that moved or switched
    /// under a still pointer becomes the one it is over without taking focus.
    pub fn refresh(&mut self, screens: &[Screen], windows: &[Observed]) {
        self.refresh_shown(screens, windows, |_| true);
    }

    /// Like `refresh`, taking only the windows `shown` keeps: a window on a
    /// hidden Workspace neither takes focus nor covers another.
    pub fn refresh_shown(
        &mut self,
        screens: &[Screen],
        windows: &[Observed],
        shown: impl Fn(&Observed) -> bool,
    ) {
        let screens_same = self.screen_bounds.len() == screens.len()
            && self
                .screen_bounds
                .iter()
                .zip(screens)
                .all(|(cached, screen)| *cached == whole_display(screen));
        if screens_same {
            let mut iter = windows.iter().filter(|window| shown(window));
            let mut same = true;
            for target in &self.targets {
                match iter.next() {
                    Some(window) if window.id == target.id && window.frame == target.frame => {}
                    _ => {
                        same = false;
                        break;
                    }
                }
            }
            if same && iter.next().is_none() {
                return;
            }
        }

        self.screen_bounds.clear();
        self.screen_bounds.extend(screens.iter().map(whole_display));
        self.targets.clear();
        for window in windows.iter().filter(|window| shown(window)) {
            self.targets.push(Target {
                id: window.id,
                frame: window.frame,
                takes_focus: wholly_on_screen(window.frame, &self.screen_bounds),
            });
        }

        let len = self.targets.len();
        if len <= 8 {
            for i in 0..len {
                let a = self.targets[i].frame;
                if a.width <= 0 || a.height <= 0 {
                    continue;
                }
                let a_id = self.targets[i].id;
                for j in (i + 1)..len {
                    let b = self.targets[j].frame;
                    if b.width <= 0 || b.height <= 0 || a_id == self.targets[j].id {
                        continue;
                    }
                    if overlaps(a, b) {
                        self.targets[i].takes_focus = false;
                        self.targets[j].takes_focus = false;
                    }
                }
            }
        } else {
            self.order.clear();
            self.order.extend(
                self.targets
                    .iter()
                    .enumerate()
                    .filter(|(_, target)| target.frame.width > 0 && target.frame.height > 0)
                    .map(|(index, _)| index),
            );
            self.order
                .sort_unstable_by_key(|&index| self.targets[index].frame.x);
            let count = self.order.len();
            for pos in 0..count {
                let i = self.order[pos];
                let a = self.targets[i].frame;
                let a_right = a.x + a.width;
                let a_bottom = a.y + a.height;
                let a_id = self.targets[i].id;
                for &j in &self.order[(pos + 1)..count] {
                    let b = self.targets[j].frame;
                    if b.x >= a_right {
                        break;
                    }
                    if a_id != self.targets[j].id && a.y < b.y + b.height && b.y < a_bottom {
                        self.targets[i].takes_focus = false;
                        self.targets[j].takes_focus = false;
                    }
                }
            }
        }
        self.follow_tiles();
    }

    fn follow_tiles(&mut self) {
        let waited = self.pending.filter(|_| self.unsure);
        self.settle(self.last);
        if let (Some((_, since)), Some(over)) = (waited, self.over) {
            self.pending = Some((over, since));
        }
    }

    /// The pointer is at `at` without the user moving it, such as after
    /// Nimble moved it.
    pub fn settle(&mut self, at: Option<(i32, i32)>) {
        self.last = at;
        self.over = at.and_then(|at| self.under(at)).map(|target| target.id);
        if self.pending.is_some_and(|(id, _)| self.over != Some(id)) {
            self.pending = None;
        }
    }

    fn under(&self, (x, y): (i32, i32)) -> Option<Target> {
        self.targets
            .iter()
            .find(|target| target.frame.contains(x, y))
            .copied()
    }

    pub fn key_pressed(&mut self, now: Instant) {
        self.key_until = Some(now + KEY_HOLD);
    }

    /// One look at the keyboard on a pointer check. A key seen down holds
    /// focus for half a second after the last check that saw it.
    pub fn keys_seen(&mut self, down: bool, now: Instant) {
        if down {
            self.key_pressed(now);
        }
    }

    /// Real pointer motion to `at`. Injected events don't count.
    pub fn moved(
        &mut self,
        at: (i32, i32),
        injected: bool,
        focused: Option<WindowId>,
        now: Instant,
    ) {
        if injected || self.last == Some(at) {
            return;
        }
        self.last = Some(at);
        let under = self.under(at);
        let id = under.map(|target| target.id);
        if id == self.over {
            return;
        }
        self.over = id;
        self.pending = under
            .filter(|target| Some(target.id) != focused)
            .map(|target| (target.id, now));
        self.unsure = under.is_some_and(|target| !target.takes_focus);
    }

    pub fn at(&self) -> Option<(i32, i32)> {
        self.last
    }

    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// The window to focus once the pointer has stayed in it for `wait`.
    /// Anything holding focus drops the crossing.
    pub fn due(
        &mut self,
        wait: Duration,
        holds: Holds,
        focused: Option<WindowId>,
        now: Instant,
    ) -> Option<WindowId> {
        let (id, since) = self.pending?;
        let takes_focus = self
            .targets
            .iter()
            .any(|target| target.id == id && target.takes_focus);
        let typing = self.key_until.is_some_and(|until| now < until);
        if Some(id) == focused || holds.button || holds.key || holds.surface || typing {
            self.pending = None;
            return None;
        }
        if !takes_focus {
            if now.duration_since(since) >= TILES_CATCH_UP {
                self.pending = None;
            }
            return None;
        }
        self.unsure = false;
        if now.duration_since(since) < wait {
            return None;
        }
        self.pending = None;
        if holds.covered {
            self.over = None;
            return None;
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::tests::{rect, screen, window};

    struct Pointing {
        hover: Hover,
        screens: Vec<Screen>,
        windows: Vec<Observed>,
        focused: Option<WindowId>,
        now: Instant,
        holds: Holds,
    }

    const WAIT: Duration = Duration::from_millis(150);

    impl Pointing {
        fn new(windows: Vec<Observed>) -> Self {
            let mut pointing = Self {
                hover: Hover::default(),
                screens: vec![screen("A", "Left", rect(0, 0, 1000, 800), true)],
                windows,
                focused: Some(1),
                now: Instant::now(),
                holds: Holds::default(),
            };
            pointing.refresh();
            pointing
        }

        fn tiles() -> Self {
            Self::new(vec![
                window(1, "Editor", rect(0, 0, 500, 800)),
                window(2, "Browser", rect(500, 0, 500, 800)),
            ])
        }

        fn refresh(&mut self) {
            self.hover.refresh(&self.screens, &self.windows);
        }

        fn point(&mut self, at: (i32, i32)) {
            self.hover.moved(at, false, self.focused, self.now);
        }

        fn wait(&mut self, by: Duration) -> Option<WindowId> {
            self.now += by;
            let focus = self.hover.due(WAIT, self.holds, self.focused, self.now);
            if focus.is_some() {
                self.focused = focus;
            }
            focus
        }
    }

    #[test]
    fn the_pointer_table_reads_focus_following_and_its_wait() {
        let read = |value: serde_json::Value| {
            crate::tiling::TilingConfig::from_namespace(Some(&value)).map(|config| config.pointer)
        };
        let start = read(serde_json::json!({})).unwrap();
        assert!(!start.focus_follows);
        assert_eq!(start.wait(), Duration::from_millis(150));
        let set = read(serde_json::json!({"pointer": {"focusFollows": true, "delay": 0}})).unwrap();
        assert!(set.focus_follows);
        assert_eq!(set.wait(), Duration::ZERO);
        let long = read(serde_json::json!({"pointer": {"delay": 5000}})).unwrap();
        assert_eq!(long.wait(), Duration::from_millis(1000));
        assert!(read(serde_json::json!({"pointer": {"delay": -1}})).is_err());
    }

    #[test]
    fn the_toggle_command_saves_focus_following_and_keeps_the_rest() {
        use crate::tiling::actions::Action;
        assert_eq!(
            Action::parse("toggle-pointer-focus"),
            Some(Action::TogglePointerFocus(None))
        );
        assert_eq!(
            Action::parse("toggle-pointer-focus on"),
            Some(Action::TogglePointerFocus(Some(true)))
        );
        assert_eq!(
            Action::parse("toggle-pointer-focus off"),
            Some(Action::TogglePointerFocus(Some(false)))
        );
        assert_eq!(Action::parse("toggle-pointer-focus maybe"), None);
        let saved = with_focus_follows(
            Some(serde_json::json!({"layout": "tiles", "pointer": {"delay": 300}})),
            true,
        );
        assert_eq!(
            saved,
            serde_json::json!({"layout": "tiles", "pointer": {"delay": 300, "focusFollows": true}})
        );
        assert_eq!(
            with_focus_follows(None, false),
            serde_json::json!({"pointer": {"focusFollows": false}})
        );
    }

    #[test]
    fn crossing_into_another_window_focuses_it_after_the_wait() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.point((600, 100));
        assert_eq!(desk.wait(Duration::from_millis(100)), None);
        assert_eq!(desk.wait(Duration::from_millis(50)), Some(2));
        desk.point((700, 300));
        assert_eq!(desk.wait(WAIT), None);
    }

    #[test]
    fn a_crossing_among_overlapping_windows_goes_to_the_tile_that_lands_there() {
        let mut desk = Pointing::new(vec![
            window(1, "Editor", rect(0, 0, 100, 100)),
            window(2, "Browser", rect(200, 0, 800, 800)),
            window(3, "Mail", rect(300, 0, 700, 700)),
        ]);
        desk.point((50, 50));
        desk.point((900, 600));
        assert_eq!(desk.wait(WAIT), None);
        desk.windows[1].frame = rect(200, 0, 300, 800);
        desk.windows[2].frame = rect(500, 0, 500, 800);
        desk.refresh();
        assert_eq!(desk.wait(Duration::ZERO), Some(3));
        desk.windows[1].frame = rect(500, 0, 500, 800);
        desk.windows[2].frame = rect(200, 0, 300, 800);
        desk.refresh();
        assert_eq!(desk.wait(WAIT), None);
    }

    #[test]
    fn leaving_before_the_wait_ends_keeps_focus() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.point((600, 100));
        desk.wait(Duration::from_millis(100));
        desk.point((100, 100));
        assert_eq!(desk.wait(WAIT), None);
        assert_eq!(desk.focused, Some(1));
    }

    #[test]
    fn the_desktop_or_a_gap_keeps_focus() {
        let mut desk = Pointing::new(vec![
            window(1, "Editor", rect(0, 0, 480, 800)),
            window(2, "Browser", rect(520, 0, 480, 800)),
        ]);
        desk.focused = Some(2);
        desk.point((600, 100));
        desk.point((500, 100));
        assert_eq!(desk.wait(WAIT), None);
        assert_eq!(desk.focused, Some(2));
    }

    #[test]
    fn crossing_back_after_a_key_moved_focus_focuses_the_window_again() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.focused = Some(2);
        desk.point((120, 140));
        assert_eq!(desk.wait(WAIT), None);
        desk.point((600, 140));
        desk.point((100, 140));
        assert_eq!(desk.wait(WAIT), Some(1));
    }

    #[test]
    fn a_window_switching_under_a_still_pointer_keeps_focus() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.windows[0].frame = rect(500, 0, 500, 800);
        desk.windows[1].frame = rect(0, 0, 500, 800);
        desk.refresh();
        assert_eq!(desk.wait(WAIT), None);
        desk.point((110, 100));
        assert_eq!(desk.wait(WAIT), None);
        assert_eq!(desk.focused, Some(1));
    }

    #[test]
    fn nimble_moving_the_pointer_and_injected_events_keep_focus() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.hover.settle(Some((750, 400)));
        assert_eq!(desk.wait(WAIT), None);
        desk.hover.moved((100, 100), true, desk.focused, desk.now);
        desk.hover.moved((760, 400), true, desk.focused, desk.now);
        assert_eq!(desk.wait(WAIT), None);
        assert_eq!(desk.focused, Some(1));
    }

    #[test]
    fn a_held_button_a_key_or_a_nimble_surface_keeps_focus() {
        for hold in [
            Holds {
                button: true,
                ..Holds::default()
            },
            Holds {
                key: true,
                ..Holds::default()
            },
            Holds {
                surface: true,
                ..Holds::default()
            },
        ] {
            let mut desk = Pointing::tiles();
            desk.point((100, 100));
            desk.point((600, 100));
            desk.holds = hold;
            assert_eq!(desk.wait(WAIT), None, "{hold:?}");
            desk.holds = Holds::default();
            desk.point((610, 100));
            assert_eq!(desk.wait(WAIT), None, "{hold:?}");
        }
    }

    #[test]
    fn leaving_a_popup_inside_a_window_counts_as_crossing_into_it() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.point((600, 100));
        desk.holds.covered = true;
        assert_eq!(desk.wait(WAIT), None, "over the popup");
        desk.point((610, 100));
        assert_eq!(desk.wait(WAIT), None, "still over the popup");
        desk.holds.covered = false;
        assert_eq!(desk.wait(WAIT), None, "the popup closed by itself");
        desk.point((700, 300));
        assert_eq!(desk.wait(Duration::from_millis(100)), None);
        assert_eq!(desk.wait(Duration::from_millis(50)), Some(2));
    }

    #[test]
    fn focus_holds_for_half_a_second_after_a_key_press() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.hover.key_pressed(desk.now);
        desk.point((600, 100));
        assert_eq!(desk.wait(WAIT), None);
        desk.now += KEY_HOLD;
        desk.point((100, 100));
        desk.point((600, 100));
        assert_eq!(desk.wait(WAIT), Some(2));
    }

    #[test]
    fn focus_holds_for_half_a_second_after_a_key_last_seen_down_in_any_app() {
        let mut desk = Pointing::tiles();
        desk.point((100, 100));
        desk.hover.keys_seen(true, desk.now);
        desk.now += Duration::from_millis(25);
        desk.hover.keys_seen(false, desk.now);
        desk.now += Duration::from_millis(200);
        desk.hover.keys_seen(false, desk.now);
        desk.point((600, 100));
        assert_eq!(desk.wait(WAIT), None);
        desk.hover.keys_seen(false, desk.now);
        desk.now += KEY_HOLD;
        desk.point((100, 100));
        desk.point((600, 100));
        assert_eq!(desk.wait(WAIT), Some(2));
    }

    #[test]
    fn covered_and_partly_off_display_windows_wait_for_a_click() {
        let mut desk = Pointing::new(vec![
            window(1, "Editor", rect(0, 0, 500, 800)),
            window(2, "Back", rect(500, 0, 500, 800)),
            window(3, "Front", rect(530, 30, 440, 740)),
            window(4, "Side", rect(-200, 0, 150, 800)),
        ]);
        desk.screens = vec![
            screen("A", "Left", rect(0, 0, 1000, 800), true),
            screen("B", "Right", rect(-1000, 0, 1000, 800), false),
        ];
        desk.windows[3].frame = rect(-100, 0, 300, 800);
        desk.windows[0].frame = rect(200, 0, 300, 800);
        desk.refresh();
        desk.point((300, 100));
        desk.point((510, 10));
        assert_eq!(desk.wait(WAIT), None);
        desk.point((600, 100));
        assert_eq!(desk.wait(WAIT), None);
        desk.point((300, 100));
        desk.point((-50, 100));
        assert_eq!(desk.wait(WAIT), None);
        assert_eq!(desk.focused, Some(1));
    }
}
