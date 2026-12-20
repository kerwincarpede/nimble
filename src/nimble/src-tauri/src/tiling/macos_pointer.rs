//! Catches a move-key drag on macOS with an event tap. The tap swallows the
//! presses, so the app under the pointer sees no click, and hands them to a
//! worker thread that moves the window through Accessibility, as the tap
//! must answer quickly.

use std::{
    cell::Cell,
    sync::{Once, mpsc},
};

use core_foundation::base::CFType;
use core_graphics::event::{
    CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};

use super::{
    TilingConfig, WindowHandle,
    drag::Windows,
    pointer::{self, Button, Coalesced, Events, Gesture, ModifierDrag, Surface},
    tree::Rect,
    watch::named_modifiers,
    zones::Modifiers,
};
use crate::runtime::action::Platform;

const ESCAPE: i64 = 53;

enum Event {
    Press(Gesture, (i32, i32), Box<TilingConfig>),
    Motion((i32, i32), Modifiers),
    Release(Modifiers),
    Escape(Modifiers),
    Lost,
}

impl Coalesced for Event {
    fn motion(&self) -> bool {
        matches!(self, Self::Motion(..))
    }
}

struct Ax;

impl Surface for Ax {
    fn frame(&self, window: &WindowHandle) -> Option<Rect> {
        super::macos::window_frame(window.native::<CFType>()?)
    }
    fn set_frame(&self, window: &WindowHandle, frame: Rect) {
        if let Some(element) = window.native::<CFType>() {
            super::macos::drag_window(element, frame);
        }
    }
    fn settled(&self) {
        crate::manager::window_settled();
    }
}

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let (sender, receiver) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("nimble-move-key".into())
            .spawn(move || follow(Events::new(receiver)));
        let _ = std::thread::Builder::new()
            .name("nimble-move-key-tap".into())
            .spawn(move || tap(&sender));
    });
}

fn button(event_type: CGEventType) -> Option<Button> {
    match event_type {
        CGEventType::LeftMouseDown | CGEventType::LeftMouseDragged | CGEventType::LeftMouseUp => {
            Some(Button::Primary)
        }
        CGEventType::RightMouseDown
        | CGEventType::RightMouseDragged
        | CGEventType::RightMouseUp => Some(Button::Secondary),
        _ => None,
    }
}

fn tap(sender: &mpsc::Sender<Event>) {
    loop {
        let pressed = Cell::new(None::<Button>);
        let disabled = Cell::new(false);
        let tapped = CGEventTap::with_enabled(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            vec![
                CGEventType::LeftMouseDown,
                CGEventType::LeftMouseDragged,
                CGEventType::LeftMouseUp,
                CGEventType::RightMouseDown,
                CGEventType::RightMouseDragged,
                CGEventType::RightMouseUp,
                CGEventType::KeyDown,
            ],
            |_, event_type, event| {
                if matches!(
                    event_type,
                    CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
                ) {
                    disabled.set(true);
                    unsafe {
                        core_foundation::runloop::CFRunLoopStop(
                            core_foundation::runloop::CFRunLoopGetCurrent(),
                        )
                    };
                    return CallbackResult::Keep;
                }
                let held = named_modifiers(event.get_flags().bits());
                let at = event.location();
                let at = (at.x.round() as i32, at.y.round() as i32);
                let send = |event| {
                    let _ = sender.send(event);
                    CallbackResult::Drop
                };
                match (event_type, button(event_type), pressed.get()) {
                    (CGEventType::KeyDown, _, Some(_))
                        if event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE)
                            == ESCAPE =>
                    {
                        send(Event::Escape(held))
                    }
                    (
                        CGEventType::LeftMouseDown | CGEventType::RightMouseDown,
                        Some(button),
                        None,
                    ) => {
                        // Most clicks hold no key, so they skip reading the settings.
                        if held == Modifiers::default() {
                            return CallbackResult::Keep;
                        }
                        let Some(config) = crate::manager::tiling_config() else {
                            return CallbackResult::Keep;
                        };
                        let Some(gesture) = config.pointer.gesture(Platform::Macos, button, held)
                        else {
                            return CallbackResult::Keep;
                        };
                        pressed.set(Some(button));
                        send(Event::Press(gesture, at, Box::new(config)))
                    }
                    (
                        CGEventType::LeftMouseDown | CGEventType::RightMouseDown,
                        Some(_),
                        Some(_),
                    ) => CallbackResult::Drop,
                    (
                        CGEventType::LeftMouseDragged | CGEventType::RightMouseDragged,
                        Some(_),
                        Some(_),
                    ) => send(Event::Motion(at, held)),
                    (
                        CGEventType::LeftMouseUp | CGEventType::RightMouseUp,
                        Some(button),
                        Some(down),
                    ) if button == down => {
                        pressed.set(None);
                        send(Event::Release(held))
                    }
                    _ => CallbackResult::Keep,
                }
            },
            || unsafe {
                core_foundation::runloop::CFRunLoopRun();
            },
        );
        if pressed.get().is_some() {
            let _ = sender.send(Event::Lost);
        }
        if tapped.is_err() {
            // Without Accessibility the tap cannot be made; ask again later.
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    }
}

fn follow(mut events: Events<Event>) {
    let mut drag = ModifierDrag::default();
    let mut config = TilingConfig::default();
    while let Some(event) = events.next() {
        match event {
            Event::Press(gesture, at, settings) => {
                config = *settings;
                drag.cancel(&Windows, &Ax);
                if let Some((window, _)) = super::macos::window_at(at) {
                    drag.press(&Ax, gesture, WindowHandle::new(window), at);
                }
                pointer::set_dragging(drag.active());
            }
            Event::Motion(at, held) => drag.motion(&Windows, &Ax, at, || {
                config.modifier_drag_keys(Platform::Macos, held)
            }),
            Event::Escape(held) => drag.escape(&Windows, &Ax, || {
                config.modifier_drag_keys(Platform::Macos, held)
            }),
            Event::Release(held) => {
                drag.release(&Windows, &Ax, || {
                    config.modifier_drag_keys(Platform::Macos, held)
                });
                pointer::set_dragging(drag.active());
            }
            Event::Lost => {
                drag.cancel(&Windows, &Ax);
                pointer::set_dragging(false);
            }
        }
    }
}
