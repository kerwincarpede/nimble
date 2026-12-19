use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use serde::Deserialize;

use super::{Observed, Screen, tree::Rect, tree::WindowId};

pub(crate) const STUCK: &str = "This desktop doesn't let Nimble move the pointer.";
pub(crate) const DESKTOP_DECIDES: &str =
    "Your desktop decides whether focus follows the pointer. Set it in the desktop's own settings.";

const POINTER_CAUSED: Duration = Duration::from_secs(1);
const REMEMBERED_SETS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FollowsFocus {
    #[default]
    Off,
    Display,
    Window,
}

pub const DEFAULT_DELAY_MS: u32 = 150;
pub const MAX_DELAY_MS: u32 = 1000;
const KEY_HOLD: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PointerConfig {
    pub follows_focus: FollowsFocus,
    pub focus_follows: bool,
    #[schemars(range(min = 0, max = 1000))]
    pub delay: u32,
}

impl Default for PointerConfig {
    fn default() -> Self {
        Self {
            follows_focus: FollowsFocus::Off,
            focus_follows: false,
            delay: DEFAULT_DELAY_MS,
        }
    }
}

impl PointerConfig {
    pub fn wait(&self) -> Duration {
        Duration::from_millis(u64::from(self.delay.min(MAX_DELAY_MS)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Focus {
    Window(WindowId),
    Display(String),
}

pub struct Seen<'a> {
    pub focus: Option<Focus>,
    pub screens: &'a [Screen],
    pub windows: &'a [Observed],
}

#[derive(Debug, Default)]
pub struct Follow {
    focus: Option<Focus>,
    spots: BTreeMap<WindowId, (i32, i32)>,
    shown: BTreeSet<String>,
    sets: Vec<BTreeSet<String>>,
    pointer_caused_until: Option<Instant>,
    nimble_focused: Option<(Focus, Instant)>,
    unfollowed: Option<Option<Focus>>,
}

fn whole_display(screen: &Screen) -> Rect {
    screen.bounds.unwrap_or(screen.work_area)
}

fn display_at(screens: &[Screen], (x, y): (i32, i32)) -> Option<&Screen> {
    screens
        .iter()
        .find(|screen| whole_display(screen).contains(x, y))
}

fn clamp_into(frame: Rect, (x, y): (i32, i32)) -> (i32, i32) {
    (
        x.clamp(frame.x, frame.x + (frame.width - 1).max(0)),
        y.clamp(frame.y, frame.y + (frame.height - 1).max(0)),
    )
}

impl Follow {
    pub fn pointer_caused(&mut self, now: Instant) {
        self.pointer_caused_until = Some(now + POINTER_CAUSED);
    }

    /// Marks `focus` as the one focus change Nimble just made. It counts for
    /// that change only, and for at most a second, so a click or a desktop's
    /// own focus change soon after is never taken for Nimble's.
    pub fn nimble_focused(&mut self, focus: Option<Focus>, now: Instant) {
        let Some(focus) = focus else {
            return;
        };
        if self.focus.as_ref() == Some(&focus)
            && let Some(previous) = self.unfollowed.take()
        {
            self.focus = previous;
        }
        self.nimble_focused = Some((focus, now + POINTER_CAUSED));
    }

    fn focused_by_nimble(&mut self, focus: &Focus, now: Instant) -> bool {
        self.nimble_focused
            .take()
            .is_some_and(|(stamped, until)| stamped == *focus && now < until)
    }

    pub fn caused_by_pointer(&self, now: Instant) -> bool {
        self.pointer_caused_until.is_some_and(|until| now < until)
    }

    fn frame_of(seen: &Seen<'_>, focus: &Focus) -> Option<Rect> {
        match focus {
            Focus::Window(id) => seen
                .windows
                .iter()
                .find(|window| window.id == *id)
                .map(|window| window.frame),
            Focus::Display(id) => seen
                .screens
                .iter()
                .find(|screen| screen.id == *id)
                .map(|screen| screen.work_area),
        }
    }

    fn displays_returned(&mut self, screens: &[Screen]) -> bool {
        let shown: BTreeSet<String> = screens.iter().map(|screen| screen.id.clone()).collect();
        if shown == self.shown {
            return false;
        }
        let first = self.shown.is_empty();
        let returned = !first && self.sets.contains(&shown);
        if !shown.is_empty() && !self.sets.contains(&shown) {
            if self.sets.len() == REMEMBERED_SETS {
                self.sets.remove(0);
            }
            self.sets.push(shown.clone());
        }
        self.shown = shown;
        returned
    }

    fn remember_spot(&mut self, seen: &Seen<'_>, left: Option<&Focus>, at: Option<(i32, i32)>) {
        let (Some(Focus::Window(id)), Some((x, y))) = (left, at) else {
            return;
        };
        if let Some(frame) = Self::frame_of(seen, &Focus::Window(*id))
            && frame.contains(x, y)
        {
            self.spots.insert(*id, (x - frame.x, y - frame.y));
        }
    }

    fn spot(&self, focus: &Focus, frame: Rect) -> (i32, i32) {
        match focus {
            Focus::Window(id) => self.spots.get(id).map_or_else(
                || frame.centre(),
                |(x, y)| clamp_into(frame, (frame.x + x, frame.y + y)),
            ),
            Focus::Display(_) => frame.centre(),
        }
    }

    pub fn step(
        &mut self,
        mode: FollowsFocus,
        seen: &Seen<'_>,
        live: impl FnOnce(WindowId) -> Option<Rect>,
        pointer: impl FnOnce() -> Option<(i32, i32)>,
        button_down: impl FnOnce() -> bool,
        now: Instant,
    ) -> Option<(i32, i32)> {
        let returned = self.displays_returned(seen.screens);
        if seen.focus == self.focus && !returned {
            return None;
        }
        let focus = seen.focus.clone()?;
        if mode == FollowsFocus::Off {
            self.focus = Some(focus);
            return None;
        }
        let at = pointer();
        if self.focus.as_ref() != Some(&focus) {
            let left = self.focus.clone();
            self.remember_spot(seen, left.as_ref(), at);
            self.spots
                .retain(|id, _| seen.windows.iter().any(|window| window.id == *id));
        }
        let frame = match focus {
            Focus::Window(id) => live(id),
            Focus::Display(_) => None,
        }
        .or_else(|| Self::frame_of(seen, &focus))?;
        let previous = self.focus.replace(focus.clone());
        self.unfollowed = None;
        let by_nimble = self.focused_by_nimble(&focus, now);
        if previous.is_none() || self.caused_by_pointer(now) || button_down() {
            return None;
        }
        match at {
            Some((x, y)) if frame.contains(x, y) => return None,
            None if !by_nimble => {
                self.unfollowed = Some(previous);
                return None;
            }
            _ => {}
        }
        if mode == FollowsFocus::Display && !returned {
            let target = super::display_of(seen.screens, frame).map(|screen| &screen.id);
            let from = match at {
                Some(at) => display_at(seen.screens, at).map(|screen| &screen.id),
                None => previous
                    .as_ref()
                    .and_then(|focus| Self::frame_of(seen, focus))
                    .and_then(|frame| super::display_of(seen.screens, frame))
                    .map(|screen| &screen.id),
            };
            if target.is_some() && target == from {
                return None;
            }
        }
        Some(self.spot(&focus, frame))
    }
}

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
}

#[derive(Clone, Copy, Debug)]
struct Target {
    id: WindowId,
    frame: Rect,
    takes_focus: bool,
}

/// Focus that follows the pointer. The window list is read only when the
/// windows change, so each pointer motion is one walk over cached frames.
#[derive(Debug, Default)]
pub struct Hover {
    targets: Vec<Target>,
    last: Option<(i32, i32)>,
    over: Option<WindowId>,
    pending: Option<(WindowId, Instant)>,
    key_until: Option<Instant>,
}

/// A window takes focus from the pointer only when it sits wholly on one
/// display and no other window overlaps it, so Accordion's back windows,
/// Scrolling's side windows and anything under a floating window are left
/// to a click.
fn takes_focus(window: &Observed, screens: &[Screen], windows: &[&Observed]) -> bool {
    let frame = window.frame;
    frame.width > 0
        && frame.height > 0
        && screens
            .iter()
            .any(|screen| whole_display(screen).shared(frame) == frame)
        && !windows
            .iter()
            .any(|other| other.id != window.id && other.frame.overlap(frame) > 0)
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
        let shown: Vec<&Observed> = windows.iter().filter(|window| shown(window)).collect();
        self.targets = shown
            .iter()
            .map(|window| Target {
                id: window.id,
                frame: window.frame,
                takes_focus: takes_focus(window, screens, &shown),
            })
            .collect();
        self.settle(self.last);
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
        self.pending = match under {
            Some(target) if target.takes_focus && Some(target.id) != focused => {
                Some((target.id, now))
            }
            _ => None,
        };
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
        let typing = self.key_until.is_some_and(|until| now < until);
        if Some(id) == focused || holds.button || holds.key || holds.surface || typing {
            self.pending = None;
            return None;
        }
        if now.duration_since(since) < wait {
            return None;
        }
        self.pending = None;
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::tests::{rect, screen, window};

    struct Desk {
        follow: Follow,
        screens: Vec<Screen>,
        windows: Vec<Observed>,
        pointer: Option<(i32, i32)>,
        button: bool,
        now: Instant,
    }

    impl Desk {
        fn new(screens: Vec<Screen>, windows: Vec<Observed>) -> Self {
            Self {
                follow: Follow::default(),
                screens,
                windows,
                pointer: Some((5, 5)),
                button: false,
                now: Instant::now(),
            }
        }

        fn focus(&mut self, mode: FollowsFocus, focus: Option<Focus>) -> Option<(i32, i32)> {
            let seen = Seen {
                focus,
                screens: &self.screens,
                windows: &self.windows,
            };
            let pointer = self.pointer;
            let button = self.button;
            let moved = self
                .follow
                .step(mode, &seen, |_| None, || pointer, || button, self.now);
            if moved.is_some() {
                self.pointer = moved;
            }
            moved
        }
    }

    fn two_displays() -> Desk {
        Desk::new(
            vec![
                screen("A", "Left", rect(0, 0, 1000, 800), true),
                screen("B", "Right", rect(1000, 0, 1000, 800), false),
            ],
            vec![
                window(1, "Editor", rect(0, 0, 500, 800)),
                window(2, "Browser", rect(500, 0, 500, 800)),
                window(3, "Mail", rect(1000, 0, 1000, 800)),
            ],
        )
    }

    #[test]
    fn the_pointer_table_reads_each_choice_and_refuses_others() {
        let read = |value: serde_json::Value| {
            crate::tiling::TilingConfig::from_namespace(Some(&value))
                .map(|config| config.pointer.follows_focus)
        };
        assert_eq!(read(serde_json::json!({})), Ok(FollowsFocus::Off));
        assert_eq!(
            read(serde_json::json!({"pointer": {"followsFocus": "display"}})),
            Ok(FollowsFocus::Display)
        );
        assert_eq!(
            read(serde_json::json!({"pointer": {"followsFocus": "window"}})),
            Ok(FollowsFocus::Window)
        );
        assert!(read(serde_json::json!({"pointer": {"followsFocus": "always"}})).is_err());
        assert!(read(serde_json::json!({"pointer": {"follows": "window"}})).is_err());
    }

    #[test]
    fn off_never_moves_the_pointer() {
        let mut desk = two_displays();
        assert_eq!(desk.focus(FollowsFocus::Off, Some(Focus::Window(1))), None);
        assert_eq!(desk.focus(FollowsFocus::Off, Some(Focus::Window(3))), None);
        assert_eq!(desk.pointer, Some((5, 5)));
    }

    #[test]
    fn always_brings_the_pointer_to_the_centre_of_each_window_that_takes_focus() {
        let mut desk = two_displays();
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            None
        );
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(2))),
            Some((750, 400))
        );
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(3))),
            Some((1500, 400))
        );
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(3))),
            None
        );
    }

    #[test]
    fn the_pointer_stays_put_when_it_is_already_inside_the_focused_window() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = Some((620, 30));
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(2))),
            None
        );
        assert_eq!(desk.pointer, Some((620, 30)));
    }

    #[test]
    fn to_another_display_moves_only_when_focus_crosses_displays() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Display, Some(Focus::Window(1)));
        desk.pointer = Some((900, 700));
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Window(2))),
            None
        );
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Window(3))),
            Some((1500, 400))
        );
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Window(1))),
            Some((250, 400))
        );
    }

    #[test]
    fn to_another_display_goes_to_its_centre_when_no_window_there_has_focus() {
        let mut desk = two_displays();
        desk.windows.retain(|window| window.id != 3);
        desk.focus(FollowsFocus::Display, Some(Focus::Window(1)));
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Display("B".into()))),
            Some((1500, 400))
        );
    }

    #[test]
    fn without_a_readable_pointer_the_display_of_the_last_focus_decides() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Display, Some(Focus::Window(1)));
        desk.pointer = None;
        let seen = Seen {
            focus: Some(Focus::Window(2)),
            screens: &desk.screens,
            windows: &desk.windows,
        };
        desk.follow.nimble_focused(Some(Focus::Window(2)), desk.now);
        let step = |follow: &mut Follow, seen: &Seen<'_>| {
            follow.step(
                FollowsFocus::Display,
                seen,
                |_| None,
                || None,
                || false,
                desk.now,
            )
        };
        assert_eq!(step(&mut desk.follow, &seen), None);
        let seen = Seen {
            focus: Some(Focus::Window(3)),
            ..seen
        };
        desk.follow.nimble_focused(Some(Focus::Window(3)), desk.now);
        assert_eq!(step(&mut desk.follow, &seen), Some((1500, 400)));
    }

    #[test]
    fn the_pointer_returns_to_where_it_last_left_a_window() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = Some((120, 640));
        desk.focus(FollowsFocus::Window, Some(Focus::Window(3)));
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            Some((120, 640))
        );
        desk.windows[0].frame = rect(0, 0, 100, 300);
        desk.focus(FollowsFocus::Window, Some(Focus::Window(3)));
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            Some((99, 299))
        );
    }

    #[test]
    fn a_closed_window_forgets_its_spot() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = Some((120, 640));
        desk.focus(FollowsFocus::Window, Some(Focus::Window(3)));
        let reopened = desk.windows.remove(0);
        desk.focus(FollowsFocus::Window, Some(Focus::Window(2)));
        desk.windows.insert(0, reopened);
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            Some((250, 400))
        );
    }

    #[test]
    fn a_bar_click_or_a_held_button_leaves_the_pointer_alone() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = Some((1500, 2));
        desk.follow.pointer_caused(desk.now);
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(2))),
            None
        );
        desk.now += POINTER_CAUSED;
        desk.button = true;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            None
        );
        desk.button = false;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(2))),
            Some((750, 400))
        );
    }

    #[test]
    fn a_known_set_of_displays_returning_brings_the_pointer_to_the_focus() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Display, Some(Focus::Window(1)));
        let right = desk.screens.pop().unwrap();
        desk.pointer = Some((700, 300));
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Window(1))),
            None
        );
        desk.screens.push(right);
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Window(1))),
            Some((250, 400))
        );
    }

    #[test]
    fn a_new_set_of_displays_leaves_the_pointer_alone() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Display, Some(Focus::Window(1)));
        desk.pointer = Some((2500, 300));
        desk.screens
            .push(screen("C", "Far", rect(2000, 0, 1000, 800), false));
        assert_eq!(
            desk.focus(FollowsFocus::Display, Some(Focus::Window(1))),
            None
        );
    }

    #[test]
    fn a_window_not_seen_yet_is_followed_once_it_is() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(9))),
            None
        );
        desk.windows
            .push(window(9, "Notes", rect(1000, 400, 1000, 400)));
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(9))),
            Some((1500, 600))
        );
    }

    #[test]
    fn without_a_readable_pointer_only_focus_nimble_moved_brings_the_pointer() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = None;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(2))),
            None
        );
        desk.pointer = None;
        desk.follow.nimble_focused(Some(Focus::Window(3)), desk.now);
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(3))),
            Some((1500, 400))
        );
        desk.pointer = None;
        desk.follow.nimble_focused(Some(Focus::Window(1)), desk.now);
        desk.now += POINTER_CAUSED;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            None
        );
    }

    #[test]
    fn without_a_readable_pointer_a_focus_change_soon_after_nimbles_stays_put() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = None;
        desk.follow.nimble_focused(Some(Focus::Window(2)), desk.now);
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(2))),
            Some((750, 400))
        );
        desk.pointer = None;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            None
        );
        desk.pointer = None;
        desk.follow.nimble_focused(Some(Focus::Window(3)), desk.now);
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(1))),
            None
        );
    }

    #[test]
    fn without_a_readable_pointer_nimbles_focus_seen_first_by_a_tick_is_still_followed() {
        let mut desk = two_displays();
        desk.focus(FollowsFocus::Window, Some(Focus::Window(1)));
        desk.pointer = None;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(3))),
            None
        );
        desk.follow.nimble_focused(Some(Focus::Window(3)), desk.now);
        desk.pointer = None;
        assert_eq!(
            desk.focus(FollowsFocus::Window, Some(Focus::Window(3))),
            Some((1500, 400))
        );
    }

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
