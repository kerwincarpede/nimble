//! Catches a move-key drag on X11 with a button grab on the root window.
//! When another client, usually the window manager, already holds the move
//! key's drag, the grab is refused and the drag stays the desktop's.
//! Wheel and button bindings get their own grabs, so X11 hands Nimble only
//! the scrolls and clicks that run a command.

use std::{
    sync::{Arc, Once},
    time::{Duration, Instant},
};

use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xproto::{ButtonIndex, ConnectionExt as _, EventMask, GrabMode, ModMask},
    },
    rust_connection::RustConnection,
};

use super::{
    TilingConfig, WindowHandle, WindowId,
    drag::Windows,
    gestures::{Gestures, Lookup, Trigger},
    pointer::{self, Bindings, Button, Grab, Grabbed, Live, ModifierDrag, Surface},
    tree::Rect,
    x11,
    x11_desktop::{Connected, connect},
    zones::Modifiers,
};
use crate::runtime::action::Platform;

/// How often the grab follows a changed move key.
const RECHECK: Duration = Duration::from_secs(1);

/// The modifier mask of a move key.
fn mask(keys: Modifiers) -> u16 {
    u16::from(keys.shift)
        | u16::from(keys.control) << 2
        | u16::from(keys.alt) << 3
        | u16::from(keys.command) << 6
}

/// Every mask the grab needs: the move key, and the move key with the zone
/// key, as X11 hands a press only to a grab of exactly the keys held. Each
/// comes with `⇧` for a resize, and with and without Caps Lock and Num
/// Lock, which X11 counts as modifiers.
pub(crate) fn grab_masks(keys: Modifiers, zone: Option<Modifiers>) -> Vec<(u8, u16)> {
    let mut bases = vec![mask(keys)];
    if let Some(zone) = zone.map(mask)
        && !bases.contains(&(bases[0] | zone))
    {
        bases.push(bases[0] | zone);
    }
    let mut masks = Vec::new();
    for button in [1_u8, 3] {
        for &base in &bases {
            let mut held = vec![base];
            if button == 1 && base & 1 == 0 {
                held.push(base | 1);
            }
            for mask in held {
                for locks in LOCKS {
                    if !masks.contains(&(button, mask | locks)) {
                        masks.push((button, mask | locks));
                    }
                }
            }
        }
    }
    masks
}

const LOCKS: [u16; 4] = [0, 1 << 1, 1 << 4, (1 << 1) | (1 << 4)];

/// The X11 button for a binding's trigger: the wheel is buttons 4 to 7.
const fn x_button(trigger: Trigger) -> u8 {
    match trigger {
        Trigger::MiddleClick => 2,
        Trigger::WheelUp => 4,
        Trigger::WheelDown => 5,
        Trigger::WheelLeft => 6,
        Trigger::WheelRight => 7,
        Trigger::Button4 => 8,
        Trigger::Button5 => 9,
    }
}

const fn trigger_of(button: u8) -> Option<Trigger> {
    Some(match button {
        2 => Trigger::MiddleClick,
        4 => Trigger::WheelUp,
        5 => Trigger::WheelDown,
        6 => Trigger::WheelLeft,
        7 => Trigger::WheelRight,
        8 => Trigger::Button4,
        9 => Trigger::Button5,
        _ => return None,
    })
}

/// Every grab the bindings need, each with and without the lock keys.
pub(crate) fn binding_masks(gestures: &Gestures) -> Vec<(u8, u16)> {
    let mut masks: Vec<(u8, u16)> = gestures
        .chords()
        .flat_map(|chord| {
            LOCKS
                .into_iter()
                .map(move |locks| (x_button(chord.trigger), mask(chord.keys) | locks))
        })
        .collect();
    masks.sort_unstable();
    masks.dedup();
    masks
}

struct X(Connected);

impl Surface for X {
    fn frame(&self, window: &WindowHandle) -> Option<Rect> {
        let client = u32::try_from(*window.native::<WindowId>()?).ok()?;
        self.0.frame_within(client, self.0.extents(client))
    }
    fn set_frame(&self, window: &WindowHandle, frame: Rect) {
        if let Some(client) = window
            .native::<WindowId>()
            .and_then(|&id| u32::try_from(id).ok())
        {
            self.0.move_to(client, frame, self.0.extents(client));
        }
    }
    fn settled(&self) {
        crate::manager::window_settled();
    }
}

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let (Some((conn, root, _)), Some(surface)) = (connect(), connect()) else {
            return;
        };
        let conn = Arc::new(conn);
        let grabs = Arc::clone(&conn);
        let _ = std::thread::Builder::new()
            .name("nimble-move-key-grab".into())
            .spawn(move || keep_grab(&grabs, root));
        let _ = std::thread::Builder::new()
            .name("nimble-move-key".into())
            .spawn(move || follow(&conn, &X(Connected::new(surface))));
    });
}

struct RootGrab<'a> {
    conn: &'a RustConnection,
    root: u32,
}

impl Grab for RootGrab<'_> {
    fn take(&self, keys: Modifiers, zone: Option<Modifiers>) -> bool {
        let events =
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        let grab = |(button, modifiers): (u8, u16)| {
            self.conn
                .grab_button(
                    false,
                    self.root,
                    events,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                    x11rb::NONE,
                    x11rb::NONE,
                    ButtonIndex::from(button),
                    ModMask::from(modifiers),
                )
                .ok()
                .and_then(|cookie| cookie.check().ok())
                .is_some()
        };
        let needed = grab_masks(keys, None);
        if !needed.iter().all(|&mask| grab(mask)) {
            return false;
        }
        // The zone key's grab is a bonus: when the desktop holds it, a move
        // key drag still works, only without zones.
        for extra in grab_masks(keys, zone) {
            if !needed.contains(&extra) {
                grab(extra);
            }
        }
        true
    }
    fn release(&self) {
        // Only the move key's buttons: the bindings hold the others.
        for button in [ButtonIndex::M1, ButtonIndex::M3] {
            let _ = self.conn.ungrab_button(button, self.root, ModMask::ANY);
        }
        let _ = self.conn.flush();
    }
}

impl RootGrab<'_> {
    /// Follows changed bindings. A chord another client holds stays its.
    fn bindings(&self, held: &mut Vec<(u8, u16)>, wanted: Vec<(u8, u16)>) {
        if *held == wanted {
            return;
        }
        for &(button, modifiers) in held.iter() {
            let _ = self.conn.ungrab_button(
                ButtonIndex::from(button),
                self.root,
                ModMask::from(modifiers),
            );
        }
        let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE;
        for &(button, modifiers) in &wanted {
            let _ = self.conn.grab_button(
                false,
                self.root,
                events,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
                x11rb::NONE,
                x11rb::NONE,
                ButtonIndex::from(button),
                ModMask::from(modifiers),
            );
        }
        let _ = self.conn.flush();
        *held = wanted;
    }
}

/// Grabs the move key's drag on the root, and lets it go again when the
/// move key changes or Nimble stops arranging windows.
fn keep_grab(conn: &RustConnection, root: u32) {
    let grab = RootGrab { conn, root };
    let mut grabbed = Grabbed::default();
    let mut bound = Vec::new();
    loop {
        let config = crate::manager::tiling_config();
        let wanted = config
            .as_ref()
            .and_then(|config| config.pointer.move_key(Platform::Linux));
        let zone = config
            .as_ref()
            .and_then(|config| config.zone_key(Platform::Linux));
        if let Some(refused) = grabbed.follow(&grab, wanted, zone) {
            pointer::set_refused(refused);
        }
        // A busy manager keeps the grabs it has, so a scroll never slips
        // through to an app while it works.
        match crate::manager::tiling_gestures(Platform::Linux) {
            Lookup::Bound(gestures) => grab.bindings(&mut bound, binding_masks(&gestures)),
            Lookup::Off => grab.bindings(&mut bound, Vec::new()),
            Lookup::Busy => {}
        }
        std::thread::sleep(RECHECK);
    }
}

fn follow(conn: &RustConnection, surface: &X) {
    let mut drag = ModifierDrag::default();
    let mut config = TilingConfig::default();
    let mut pending = None;
    let mut bindings = Bindings::default();
    let runner = Live(Platform::Linux);
    loop {
        let event = match pending.take() {
            Some(event) => event,
            None => match conn.wait_for_event() {
                Ok(event) => event,
                Err(_) => {
                    // The connection is gone, and the release with it.
                    drag.cancel(&Windows, surface);
                    pointer::set_dragging(false);
                    surface.0.watch_escape(false);
                    return;
                }
            },
        };
        match event {
            Event::ButtonPress(press) if trigger_of(press.detail).is_some() => {
                let Some(trigger) = trigger_of(press.detail) else {
                    continue;
                };
                let held = x11::modifiers(u16::from(press.state));
                if trigger.wheel() {
                    let by = if matches!(trigger, Trigger::WheelUp | Trigger::WheelLeft) {
                        -1.0
                    } else {
                        1.0
                    };
                    let vertical = matches!(trigger, Trigger::WheelUp | Trigger::WheelDown);
                    bindings.wheel(&runner, held, vertical, by, false, Instant::now());
                } else {
                    bindings.button(&runner, held, trigger, true);
                }
            }
            Event::ButtonRelease(release) if trigger_of(release.detail).is_some() => {
                if let Some(trigger) = trigger_of(release.detail).filter(|trigger| !trigger.wheel())
                {
                    bindings.button(&runner, Modifiers::default(), trigger, false);
                }
            }
            Event::ButtonPress(press) if !drag.active() => {
                let button = match press.detail {
                    1 => Button::Primary,
                    3 => Button::Secondary,
                    _ => continue,
                };
                let held = x11::modifiers(u16::from(press.state));
                let Some(settings) = crate::manager::tiling_config() else {
                    continue;
                };
                let Some(gesture) = settings.pointer.gesture(Platform::Linux, button, held) else {
                    continue;
                };
                config = settings;
                let at = (i32::from(press.root_x), i32::from(press.root_y));
                if press.child != x11rb::NONE
                    && let Some(client) = surface.0.client_in(press.child)
                {
                    drag.press(
                        surface,
                        gesture,
                        WindowHandle::new(WindowId::from(client)),
                        at,
                    );
                }
                pointer::set_dragging(drag.active());
                surface.0.watch_escape(drag.active());
            }
            Event::MotionNotify(mut motion) if drag.active() => {
                // Only the latest of several waiting motions matters.
                while let Ok(Some(next)) = conn.poll_for_event() {
                    if let Event::MotionNotify(later) = next {
                        motion = later;
                    } else {
                        pending = Some(next);
                        break;
                    }
                }
                let held = x11::modifiers(u16::from(motion.state));
                let keys = || config.modifier_drag_keys(Platform::Linux, held);
                if surface.0.escape_pressed() {
                    drag.escape(&Windows, surface, keys);
                }
                let at = (i32::from(motion.root_x), i32::from(motion.root_y));
                drag.motion(&Windows, surface, at, keys);
            }
            Event::ButtonRelease(release) if drag.active() => {
                let held = x11::modifiers(u16::from(release.state));
                let keys = || config.modifier_drag_keys(Platform::Linux, held);
                // `Esc` pressed while the pointer stood still.
                if surface.0.escape_pressed() {
                    drag.escape(&Windows, surface, keys);
                }
                drag.release(&Windows, surface, keys);
                pointer::set_dragging(false);
                surface.0.watch_escape(false);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grab_covers_resize_and_the_lock_keys() {
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let masks = grab_masks(alt, None);
        assert!(masks.contains(&(1, 8)));
        assert!(masks.contains(&(1, 9)));
        assert!(masks.contains(&(3, 8 | 16 | 2)));
        assert!(!masks.contains(&(3, 9)));
        assert_eq!(masks.len(), 12);
        let alt_shift = Modifiers { shift: true, ..alt };
        assert_eq!(grab_masks(alt_shift, None).len(), 8);
    }

    #[test]
    fn the_grab_covers_the_zone_key_held_with_the_move_key() {
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let masks = grab_masks(alt, Some(control));
        assert!(masks.contains(&(1, 8 | 4)));
        assert!(masks.contains(&(1, 8 | 4 | 1)));
        assert!(masks.contains(&(1, 8 | 4 | 2 | 16)));
        assert!(masks.contains(&(3, 8 | 4)));
        assert!(!masks.contains(&(3, 8 | 4 | 1)));
        assert_eq!(masks.len(), 24);
        let alt_control = Modifiers {
            alt: true,
            ..control
        };
        assert_eq!(grab_masks(alt_control, Some(control)).len(), 12);
    }

    #[test]
    fn the_bindings_grab_only_their_buttons_with_the_lock_keys() {
        let table = [
            ("Alt+WheelDown".to_owned(), "next".into()),
            ("Alt+Button4".to_owned(), "workspace-previous".into()),
        ]
        .into_iter()
        .collect();
        let masks = binding_masks(&Gestures::new(&table, Platform::Linux));
        assert_eq!(masks.len(), 8);
        assert!(masks.contains(&(5, 8)));
        assert!(masks.contains(&(8, 8 | 2)));
        assert!(!masks.iter().any(|(button, _)| [1, 3].contains(button)));
        for button in 1..=12 {
            if let Some(trigger) = trigger_of(button) {
                assert_eq!(x_button(trigger), button);
            }
        }
    }
}
