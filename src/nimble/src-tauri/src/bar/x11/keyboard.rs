use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::WebviewWindow;

use super::server::{Connected, lock, with_connection};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Hold {
    label: String,
    bar: u32,
    app: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Rest,
    Close(String),
    GiveBack(Option<u32>),
}

#[derive(Debug)]
struct Keyboard {
    bars: BTreeMap<String, u32>,
    hold: Option<Hold>,
    behind: Option<u32>,
    adrift: Option<u32>,
    restoring: usize,
}

static KEYBOARD: Mutex<Keyboard> = Mutex::new(Keyboard::new());
static AWAITS_CLICK: AtomicBool = AtomicBool::new(false);

fn sync_awaits_click(keyboard: &Keyboard) {
    AWAITS_CLICK.store(
        keyboard.hold.is_some() || keyboard.adrift.is_some(),
        Ordering::Release,
    );
}

impl Keyboard {
    const fn new() -> Self {
        Self {
            bars: BTreeMap::new(),
            hold: None,
            behind: None,
            adrift: None,
            restoring: 0,
        }
    }

    fn is_bar(&self, window: u32) -> bool {
        self.bars.values().any(|bar| *bar == window)
    }

    fn app_behind(&self, active: Option<u32>) -> Option<u32> {
        match &self.hold {
            Some(hold) => hold.app,
            None => active
                .filter(|window| !self.is_bar(*window))
                .or_else(|| self.behind.filter(|_| active.is_some())),
        }
    }

    fn take(&mut self, label: &str, bar: u32, active: Option<u32>) {
        let app = self.app_behind(active);
        self.behind = app;
        self.adrift = None;
        self.hold = Some(Hold {
            label: label.to_owned(),
            bar,
            app,
        });
    }

    fn focus_behind(&mut self, window: u32) -> bool {
        let Some(hold) = &mut self.hold else {
            return false;
        };
        if hold.bar == window {
            return false;
        }
        hold.app = Some(window);
        self.behind = Some(window);
        true
    }

    fn release(&mut self, label: Option<&str>) -> Option<Hold> {
        self.hold
            .take_if(|hold| label.is_none_or(|label| hold.label == label))
    }

    fn settle(&mut self, typing_in_a_bar: bool, active: Option<u32>) -> Verdict {
        if active.is_some() {
            self.adrift = None;
        }
        match &self.hold {
            Some(hold) if self.restoring > 0 || typing_in_a_bar || active == Some(hold.bar) => {
                Verdict::Rest
            }
            Some(_) => self.release(None).map_or(Verdict::Rest, |hold| {
                self.adrift = hold.app.filter(|_| active.is_none());
                Verdict::Close(hold.label)
            }),
            None if typing_in_a_bar => Verdict::GiveBack(self.behind),
            None => Verdict::Rest,
        }
    }
}

fn give_back(x: &Connected, app: Option<u32>) -> Option<()> {
    match app {
        Some(app) => {
            x.ask_to_activate(app)?;
            x.type_in(app)
        }
        None => x.type_where_the_pointer_is(),
    }
}

pub(super) fn add_bar(label: &str, window: u32) {
    lock(&KEYBOARD).bars.insert(label.to_owned(), window);
}

pub(super) fn remove_bar(label: &str) {
    let mut keyboard = lock(&KEYBOARD);
    keyboard.release(Some(label));
    keyboard.bars.remove(label);
    sync_awaits_click(&keyboard);
}

pub(super) fn bars() -> Vec<u32> {
    lock(&KEYBOARD).bars.values().copied().collect()
}

pub(super) fn holder() -> Option<String> {
    lock(&KEYBOARD).hold.as_ref().map(|hold| hold.label.clone())
}

pub(super) fn awaits_click() -> bool {
    AWAITS_CLICK.load(Ordering::Acquire)
}

pub(super) fn app_behind(window: u32) -> u32 {
    let keyboard = lock(&KEYBOARD);
    if keyboard.is_bar(window) {
        keyboard.behind.unwrap_or(window)
    } else {
        window
    }
}

pub(super) fn focus_behind(window: u32) -> bool {
    lock(&KEYBOARD).focus_behind(window)
}

pub(crate) struct RestoreGuard;

impl RestoreGuard {
    /// Whether a bar has the keyboard, which a window coming back can take
    /// a moment after it is in view.
    pub(crate) fn bar_has_keyboard(&self) -> bool {
        holder().is_some()
    }
}

pub(super) fn hold_for_restore() -> RestoreGuard {
    lock(&KEYBOARD).restoring += 1;
    RestoreGuard
}

impl Drop for RestoreGuard {
    fn drop(&mut self) {
        let bar = {
            let mut keyboard = lock(&KEYBOARD);
            keyboard.restoring = keyboard.restoring.saturating_sub(1);
            (keyboard.restoring == 0)
                .then(|| keyboard.hold.as_ref().map(|hold| hold.bar))
                .flatten()
        };
        if let Some(bar) = bar {
            with_connection(|x| {
                x.ask_to_activate(bar)?;
                x.type_in(bar)
            });
        }
    }
}

fn accept_focus(window: &WebviewWindow, accepts: bool) {
    use gtk::prelude::{GtkWindowExt, WidgetExt};
    if let Ok(window) = window.gtk_window() {
        window.set_accept_focus(accepts);
        window.display().sync();
    }
}

pub(super) fn take(window: &WebviewWindow, label: &str, bar: u32) -> bool {
    let mut keyboard = lock(&KEYBOARD);
    accept_focus(window, true);
    let taken = with_connection(|x| {
        let active = x.active();
        x.ask_to_activate(bar)?;
        x.type_in(bar)?;
        Some(active)
    });
    let Some(active) = taken else {
        return false;
    };
    keyboard.take(label, bar, active);
    sync_awaits_click(&keyboard);
    true
}

pub(super) fn end(window: &WebviewWindow, label: &str) {
    accept_focus(window, false);
    let mut keyboard = lock(&KEYBOARD);
    if let Some(hold) = keyboard.release(Some(label)) {
        sync_awaits_click(&keyboard);
        with_connection(|x| {
            if x.typing_in(&[hold.bar]) {
                give_back(x, hold.app)?;
            }
            Some(())
        });
    }
}

pub(super) fn release() -> Option<String> {
    let mut keyboard = lock(&KEYBOARD);
    let hold = keyboard.release(None)?;
    sync_awaits_click(&keyboard);
    with_connection(|x| give_back(x, hold.app));
    Some(hold.label)
}

pub(super) fn settle(x: &Connected) -> Option<String> {
    settle_with(&mut lock(&KEYBOARD), x)
}

pub(super) fn settle_after_blur() -> Option<String> {
    let mut keyboard = lock(&KEYBOARD);
    with_connection(|x| Some(settle_with(&mut keyboard, x))).flatten()
}

fn settle_with(keyboard: &mut Keyboard, x: &Connected) -> Option<String> {
    let bars: Vec<u32> = keyboard.bars.values().copied().collect();
    if bars.is_empty() {
        return None;
    }
    let typing = x.typing_in(&bars);
    let verdict = keyboard.settle(typing, x.active());
    sync_awaits_click(keyboard);
    match verdict {
        Verdict::Rest => None,
        Verdict::Close(label) => Some(label),
        Verdict::GiveBack(app) => {
            give_back(x, app);
            None
        }
    }
}

pub(super) fn click_away(x: &Connected) -> Option<String> {
    let clicked = x.focusable_client_under_pointer();
    let mut keyboard = lock(&KEYBOARD);
    let adrift = keyboard.adrift.take();
    let Some(hold) = keyboard.release(None) else {
        sync_awaits_click(&keyboard);
        if clicked.is_none() && adrift.is_some() && x.active().is_none() {
            give_back(x, adrift);
        }
        return None;
    };
    sync_awaits_click(&keyboard);
    if let Some(clicked) = clicked {
        keyboard.behind = Some(clicked);
        if x.active() == Some(clicked) && x.typing_in(&[hold.bar]) {
            x.type_in(clicked);
        }
    } else {
        give_back(x, hold.app);
    }
    Some(hold.label)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: u32 = 7;
    const OTHER: u32 = 8;
    const LEFT: u32 = 40;
    const RIGHT: u32 = 41;

    fn keyboard() -> Keyboard {
        Keyboard {
            bars: [("left".into(), LEFT), ("right".into(), RIGHT)].into(),
            ..Keyboard::new()
        }
    }

    #[test]
    fn a_bar_gives_the_keyboard_back_to_the_app_that_had_it() {
        let mut keyboard = keyboard();
        keyboard.take("left", LEFT, Some(APP));
        assert_eq!(keyboard.settle(true, Some(APP)), Verdict::Rest);
        assert_eq!(keyboard.settle(true, Some(LEFT)), Verdict::Rest);
        assert_eq!(keyboard.release(Some("right")), None);
        assert_eq!(
            keyboard.release(Some("left")).and_then(|hold| hold.app),
            Some(APP)
        );
    }

    #[test]
    fn a_window_focused_under_an_open_panel_waits_for_the_panel_to_close() {
        let mut keyboard = keyboard();
        assert!(!keyboard.focus_behind(OTHER));
        keyboard.take("left", LEFT, Some(APP));
        assert!(keyboard.focus_behind(OTHER));
        assert_eq!(keyboard.settle(true, Some(LEFT)), Verdict::Rest);
        assert_eq!(keyboard.app_behind(Some(LEFT)), Some(OTHER));
        assert_eq!(
            keyboard.release(None).and_then(|hold| hold.app),
            Some(OTHER)
        );
        assert!(!keyboard.focus_behind(APP));
    }

    #[test]
    fn a_second_bar_returns_the_keyboard_to_the_app_and_not_the_first_bar() {
        let mut keyboard = keyboard();
        keyboard.take("left", LEFT, Some(APP));
        keyboard.take("right", RIGHT, Some(LEFT));
        assert_eq!(keyboard.release(None).and_then(|hold| hold.app), Some(APP));
        keyboard.take("left", LEFT, Some(RIGHT));
        assert_eq!(keyboard.release(None).and_then(|hold| hold.app), Some(APP));
    }

    #[test]
    fn switching_to_any_app_closes_the_panel() {
        for active in [Some(APP), Some(OTHER), None] {
            let mut keyboard = keyboard();
            keyboard.take("left", LEFT, Some(APP));
            assert_eq!(
                keyboard.settle(false, active),
                Verdict::Close("left".into())
            );
            assert_eq!(keyboard.settle(false, active), Verdict::Rest);
        }
    }

    #[test]
    fn a_click_that_focuses_nothing_knows_which_app_to_return_to() {
        let mut keyboard = keyboard();
        keyboard.take("left", LEFT, Some(APP));
        keyboard.settle(false, None);
        assert_eq!(keyboard.adrift, Some(APP));
        assert_eq!(keyboard.settle(false, None), Verdict::Rest);
        assert_eq!(keyboard.adrift, Some(APP));
        keyboard.settle(false, Some(OTHER));
        assert_eq!(keyboard.adrift, None);

        keyboard.take("left", LEFT, Some(APP));
        keyboard.settle(false, Some(OTHER));
        assert_eq!(keyboard.adrift, None);
    }

    #[test]
    fn a_bar_without_a_panel_never_keeps_the_keyboard() {
        let mut keyboard = keyboard();
        assert_eq!(keyboard.settle(false, Some(APP)), Verdict::Rest);
        keyboard.take("left", LEFT, Some(APP));
        keyboard.release(None);
        assert_eq!(
            keyboard.settle(true, Some(LEFT)),
            Verdict::GiveBack(Some(APP))
        );
    }

    #[test]
    fn with_no_app_in_front_there_is_none_to_return_to() {
        let mut keyboard = keyboard();
        keyboard.behind = Some(APP);
        keyboard.take("left", LEFT, None);
        assert_eq!(keyboard.release(None).and_then(|hold| hold.app), None);
    }

    #[test]
    fn restoring_a_workspace_window_does_not_close_an_open_bar_panel() {
        let mut keyboard = keyboard();
        keyboard.take("left", LEFT, Some(APP));
        keyboard.restoring = 1;
        assert_eq!(keyboard.settle(false, Some(OTHER)), Verdict::Rest);
        keyboard.restoring = 0;
        assert_eq!(
            keyboard.settle(false, Some(OTHER)),
            Verdict::Close("left".into())
        );
    }
}
