//! A window drag, from the first move to the drop, the same on every system.
//!
//! The layout engine decides what a drop does, `dropzone` draws the preview
//! and this module joins them to what the user is doing. A backend supplies
//! four things:
//!
//! 1. In its [`Desktop`](super::Desktop): `pointer`, `button_down`,
//!    `window_number` (what the preview is stacked against), `frontmost`
//!    (the front window among overlapping tiles) and, where `live_frame` is
//!    slow or lags a drag, `drag_frame`. `support().drag` turns dragging on,
//!    and with it the **Hold while dragging** setting.
//! 2. A thread that owns one [`Session`] and calls [`Session::step`] with
//!    [`Windows`] and a [`Reading`]: when a window moves, then about every
//!    [`POLL`] while the button is down, then once after it is released. A
//!    step that returns `true` recorded a drop, so wake the manager with
//!    `manager::window_settled` after it, never before: the layout the
//!    manager applies next is the swap, insert or zone the user chose. A
//!    resize needs no drop. The same wake shares it with the neighbours.
//! 3. A call to [`Session::cancel`] when the pointer can no longer be read, and when Nimble stops managing windows.
//! 4. A `dropzone` system module, which stacks and shows the preview. See
//!    `dropzone::Preview`.
//!
//! Frames and the pointer are in the desktop's own units: points on macOS,
//! physical pixels on Windows and X11.

use std::time::Duration;

use super::{WindowHandle, zones::Modifiers};

/// How often a backend reads the pointer while the button is down.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) const POLL: Duration = Duration::from_millis(25);

/// What the backend saw since the last step.
pub(crate) struct Reading {
    /// The button that drags windows is down.
    pub down: bool,
    /// A window moved or changed size.
    pub moved: bool,
    /// That window, when the backend knows it. Otherwise the focused window
    /// is taken to be the one dragged.
    pub window: Option<WindowHandle>,
    /// The user pressed `Escape` since the last step. Windows and X11 put
    /// the window back themselves, though not always exactly on its tile, so
    /// the frame alone does not tell. macOS has no such key.
    pub cancelled: bool,
}

/// What a drag asks of the window manager and the preview.
pub(crate) trait Host {
    /// Whether the user is moving a tiled window, remembered until the drop.
    fn track(&self, moved: Option<&WindowHandle>) -> bool;
    /// Whether the zone key is held, or `None` while the manager is busy.
    fn zone_key_held(&self, modifiers: Modifiers) -> Option<bool>;
    /// Shows where the window would land, or hides the preview.
    fn preview(&self, modifiers: Option<Modifiers>);
    fn drop(&self, modifiers: Modifiers, previewed_zones: bool);
}

/// The window manager and preview of the running app.
pub(crate) struct Windows;

impl Host for Windows {
    fn track(&self, moved: Option<&WindowHandle>) -> bool {
        crate::manager::track_drag(moved)
    }
    fn zone_key_held(&self, modifiers: Modifiers) -> Option<bool> {
        crate::manager::zone_key_held(modifiers)
    }
    fn preview(&self, modifiers: Option<Modifiers>) {
        crate::dropzone::follow(modifiers);
    }
    fn drop(&self, modifiers: Modifiers, previewed_zones: bool) {
        crate::manager::record_drop(modifiers, previewed_zones);
    }
}

#[derive(Debug, Default)]
pub(crate) struct Session {
    dragging: bool,
    /// Zones were shown during this drag, so letting go of the key before
    /// the button cancels it rather than swapping.
    previewed_zones: bool,
    /// Nothing is previewed or dropped until the button is released.
    cancelled: bool,
    modifiers: Option<Modifiers>,
}

impl Session {
    /// Follows one reading. `held` reads the modifier keys, only when they
    /// matter. Returns whether the button was released and a drop recorded.
    pub(crate) fn step(
        &mut self,
        host: &impl Host,
        reading: &Reading,
        held: impl Fn() -> Modifiers,
    ) -> bool {
        if reading.down {
            self.dragging |= reading.moved;
            self.dragging |= host.track(reading.window.as_ref());
            if self.dragging && reading.cancelled && !self.cancelled {
                self.cancelled = true;
                host.preview(None);
            }
            if self.dragging && !self.cancelled {
                let modifiers = held();
                self.modifiers = Some(modifiers);
                if let Some(zones) = host.zone_key_held(modifiers) {
                    self.previewed_zones |= zones;
                    host.preview((zones || !self.previewed_zones).then_some(modifiers));
                }
            }
            return false;
        }
        if !std::mem::take(&mut self.dragging) {
            return false;
        }
        // Use the keys held while the button was down: sampling after the
        // release misses a modifier let go at the same moment.
        let modifiers = self.modifiers.take().unwrap_or_else(held);
        let previewed_zones = std::mem::take(&mut self.previewed_zones);
        if std::mem::take(&mut self.cancelled) {
            host.drop(Modifiers::default(), true);
        } else {
            host.drop(modifiers, previewed_zones);
        }
        host.preview(None);
        true
    }

    /// Ends the drag with nothing dropped.
    pub(crate) fn cancel(&mut self, host: &impl Host) {
        if std::mem::take(self).dragging {
            host.preview(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const CONTROL: Modifiers = Modifiers {
        shift: false,
        control: true,
        alt: false,
        command: false,
    };
    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        command: false,
    };

    #[derive(Debug, PartialEq)]
    enum Call {
        Preview(Option<Modifiers>),
        Drop(Modifiers, bool),
    }

    #[derive(Default)]
    struct Fake {
        tracked: Cell<bool>,
        busy: Cell<bool>,
        calls: RefCell<Vec<Call>>,
    }

    impl Fake {
        fn calls(&self) -> Vec<Call> {
            self.calls.take()
        }
    }

    impl Host for Fake {
        fn track(&self, _: Option<&WindowHandle>) -> bool {
            self.tracked.get()
        }
        fn zone_key_held(&self, modifiers: Modifiers) -> Option<bool> {
            (!self.busy.get()).then_some(modifiers == CONTROL)
        }
        fn preview(&self, modifiers: Option<Modifiers>) {
            self.calls.borrow_mut().push(Call::Preview(modifiers));
        }
        fn drop(&self, modifiers: Modifiers, previewed_zones: bool) {
            self.calls
                .borrow_mut()
                .push(Call::Drop(modifiers, previewed_zones));
        }
    }

    fn reading(down: bool, moved: bool) -> Reading {
        Reading {
            down,
            moved,
            window: None,
            cancelled: false,
        }
    }

    #[test]
    fn a_drag_previews_each_step_and_drops_once_on_release() {
        let (host, mut session) = (Fake::default(), Session::default());
        assert!(!session.step(&host, &reading(true, false), || NONE));
        assert_eq!(host.calls(), []);
        assert!(!session.step(&host, &reading(true, true), || NONE));
        assert!(!session.step(&host, &reading(true, false), || NONE));
        assert_eq!(
            host.calls(),
            [Call::Preview(Some(NONE)), Call::Preview(Some(NONE))]
        );
        assert!(session.step(&host, &reading(false, false), || NONE));
        assert_eq!(host.calls(), [Call::Drop(NONE, false), Call::Preview(None)]);
        assert!(!session.step(&host, &reading(false, true), || NONE));
        assert_eq!(host.calls(), []);
    }

    #[test]
    fn a_window_the_manager_tracks_starts_a_drag_without_a_move_event() {
        let (host, mut session) = (Fake::default(), Session::default());
        host.tracked.set(true);
        session.step(&host, &reading(true, false), || NONE);
        assert_eq!(host.calls(), [Call::Preview(Some(NONE))]);
    }

    #[test]
    fn a_zone_key_released_with_the_button_still_places_in_the_zone() {
        let (host, mut session) = (Fake::default(), Session::default());
        session.step(&host, &reading(true, true), || CONTROL);
        host.calls();
        assert!(session.step(&host, &reading(false, false), || NONE));
        assert_eq!(
            host.calls(),
            [Call::Drop(CONTROL, true), Call::Preview(None)]
        );
    }

    #[test]
    fn letting_go_of_the_zone_key_first_hides_the_preview_and_cancels() {
        let (host, mut session) = (Fake::default(), Session::default());
        session.step(&host, &reading(true, true), || CONTROL);
        session.step(&host, &reading(true, false), || NONE);
        assert_eq!(
            host.calls(),
            [Call::Preview(Some(CONTROL)), Call::Preview(None)]
        );
        session.step(&host, &reading(false, false), || NONE);
        assert_eq!(host.calls(), [Call::Drop(NONE, true), Call::Preview(None)]);
        session.step(&host, &reading(true, true), || NONE);
        assert_eq!(host.calls(), [Call::Preview(Some(NONE))]);
    }

    #[test]
    fn a_busy_manager_keeps_the_last_preview_and_the_latest_keys() {
        let (host, mut session) = (Fake::default(), Session::default());
        host.busy.set(true);
        session.step(&host, &reading(true, true), || CONTROL);
        assert_eq!(host.calls(), []);
        session.step(&host, &reading(false, false), || NONE);
        assert_eq!(
            host.calls(),
            [Call::Drop(CONTROL, false), Call::Preview(None)]
        );
    }

    #[test]
    fn escape_hides_the_preview_until_release_and_puts_the_window_back() {
        let (host, mut session) = (Fake::default(), Session::default());
        session.step(&host, &reading(true, true), || CONTROL);
        host.calls();
        let escape = Reading {
            cancelled: true,
            ..reading(true, false)
        };
        session.step(&host, &escape, || CONTROL);
        session.step(&host, &reading(true, true), || CONTROL);
        assert_eq!(host.calls(), [Call::Preview(None)]);
        assert!(session.step(&host, &reading(false, false), || CONTROL));
        assert_eq!(host.calls(), [Call::Drop(NONE, true), Call::Preview(None)]);
        session.step(&host, &escape, || NONE);
        assert!(!session.step(&host, &reading(false, false), || NONE));
        assert_eq!(host.calls(), []);
        session.step(&host, &reading(true, true), || NONE);
        assert_eq!(host.calls(), [Call::Preview(Some(NONE))]);
    }

    #[test]
    fn a_cancelled_drag_hides_the_preview_and_drops_nothing() {
        let (host, mut session) = (Fake::default(), Session::default());
        session.step(&host, &reading(true, true), || CONTROL);
        host.calls();
        session.cancel(&host);
        assert_eq!(host.calls(), [Call::Preview(None)]);
        assert!(!session.step(&host, &reading(false, false), || NONE));
        session.cancel(&host);
        assert_eq!(host.calls(), []);
    }
}
