use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::tiling::{Observed, Screen, display_of, tree::Rect, tree::WindowId};

pub(crate) const STUCK: &str = "This desktop doesn't let Nimble move the pointer.";

const POINTER_CAUSED: Duration = Duration::from_secs(1);
const REMEMBERED_SETS: usize = 8;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum FollowsFocus {
    #[default]
    Off,
    Display,
    Window,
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

pub(super) fn whole_display(screen: &Screen) -> Rect {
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
    pub fn before_focus_key(&mut self, id: WindowId) {
        if self.focus != Some(Focus::Window(id)) {
            self.focus = Some(Focus::Window(id));
            self.unfollowed = None;
            self.nimble_focused = None;
        }
    }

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
        if self.shown.len() == screens.len()
            && self
                .shown
                .iter()
                .all(|id| screens.iter().any(|screen| screen.id == *id))
        {
            return false;
        }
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
            let target = display_of(seen.screens, frame).map(|screen| &screen.id);
            let from = match at {
                Some(at) => display_at(seen.screens, at).map(|screen| &screen.id),
                None => previous
                    .as_ref()
                    .and_then(|focus| Self::frame_of(seen, focus))
                    .and_then(|frame| display_of(seen.screens, frame))
                    .map(|screen| &screen.id),
            };
            if target.is_some() && target == from {
                return None;
            }
        }
        Some(self.spot(&focus, frame))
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
}
