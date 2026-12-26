//! Catches a move-key drag on macOS with an event tap. The tap swallows the
//! presses, so the app under the pointer sees no click, and hands them to a
//! worker thread that moves the window through Accessibility, as the tap
//! must answer quickly. The same tap runs wheel and button bindings while a
//! modifier is held.

use std::{
    cell::{Cell, RefCell},
    sync::{
        Once,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use core_foundation::base::CFType;
use core_graphics::event::{
    CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};

use super::{
    TilingConfig, WindowHandle,
    drag::Windows,
    gestures::Trigger,
    pointer::{
        self, Bindings, Button, Coalesced, Corner, Events, Gesture, Live, ModifierDrag,
        ScrollPhase, Surface,
    },
    tree::Rect,
    watch::named_modifiers,
    zones::Modifiers,
};
use crate::runtime::action::Platform;

const ESCAPE: i64 = 53;

const ANSWER_WAIT: Duration = Duration::from_millis(100);

/// How far smooth scrolling from a trackpad or a free-spinning wheel
/// travels, in points, for one step.
const POINTS_PER_STEP: f64 = 60.0;

/// `kCGScrollWheelEventMomentumPhase`: non-zero while a trackpad swipe
/// coasts on after the fingers lift.
const MOMENTUM_PHASE: u32 = 123;

const SCROLL_PHASE: u32 = 99;

const fn scroll_phase(phase: i64, momentum: i64) -> ScrollPhase {
    match (phase, momentum) {
        (_, 1..) => ScrollPhase::Momentum,
        (1 | 128, _) => ScrollPhase::Began,
        (4 | 8, _) => ScrollPhase::Ended,
        (0, _) => ScrollPhase::Wheel,
        _ => ScrollPhase::Moved,
    }
}

static FLAGS: AtomicU64 = AtomicU64::new(0);

enum Event {
    Press(Gesture, (i32, i32), Box<TilingConfig>, mpsc::Sender<bool>),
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
    fn resize(&self, window: &WindowHandle, frame: Rect, corner: Corner) {
        if let Some(element) = window.native::<CFType>() {
            super::macos::resize_window(element, frame, corner);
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

fn other_button(event: &core_graphics::event::CGEvent) -> Option<Trigger> {
    match event.get_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER) {
        2 => Some(Trigger::MiddleClick),
        3 => Some(Trigger::Button4),
        4 => Some(Trigger::Button5),
        _ => None,
    }
}

/// Runs a wheel binding; whether the tap swallows the event.
fn wheel(
    bindings: &RefCell<Bindings>,
    event: &core_graphics::event::CGEvent,
    phase: ScrollPhase,
) -> bool {
    let held = named_modifiers(event.get_flags().bits());
    let smooth = event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_IS_CONTINUOUS) != 0;
    // macOS counts up and left as positive.
    let (vertical, horizontal) = if smooth {
        (
            -event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1)
                / POINTS_PER_STEP,
            -event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2)
                / POINTS_PER_STEP,
        )
    } else {
        (
            -event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1) as f64,
            -event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_2) as f64,
        )
    };
    bindings.borrow_mut().scroll(
        &Live(Platform::Macos),
        held,
        (vertical, horizontal),
        phase,
        smooth,
        Instant::now(),
    )
}

fn finds_window(wait: Duration, ask: impl FnOnce(mpsc::Sender<bool>)) -> bool {
    let (sender, answer) = mpsc::channel();
    ask(sender);
    match answer.recv_timeout(wait) {
        Ok(found) => found,
        Err(mpsc::RecvTimeoutError::Timeout) => true,
        Err(mpsc::RecvTimeoutError::Disconnected) => false,
    }
}

fn tap(sender: &mpsc::Sender<Event>) {
    let bindings = RefCell::new(Bindings::default());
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
                CGEventType::FlagsChanged,
                CGEventType::ScrollWheel,
                CGEventType::OtherMouseDown,
                CGEventType::OtherMouseUp,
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
                match event_type {
                    CGEventType::ScrollWheel => {
                        let phase = scroll_phase(
                            event.get_integer_value_field(SCROLL_PHASE),
                            event.get_integer_value_field(MOMENTUM_PHASE),
                        );
                        return if super::macos_touch::swallows_scroll(phase)
                            || wheel(&bindings, event, phase)
                        {
                            CallbackResult::Drop
                        } else {
                            CallbackResult::Keep
                        };
                    }
                    CGEventType::OtherMouseDown | CGEventType::OtherMouseUp => {
                        let swallowed = other_button(event).is_some_and(|trigger| {
                            bindings.borrow_mut().button(
                                &Live(Platform::Macos),
                                named_modifiers(event.get_flags().bits()),
                                trigger,
                                matches!(event_type, CGEventType::OtherMouseDown),
                            )
                        });
                        return if swallowed {
                            CallbackResult::Drop
                        } else {
                            CallbackResult::Keep
                        };
                    }
                    _ => {}
                }
                let flags = event.get_flags().bits();
                FLAGS.store(flags, Ordering::Relaxed);
                let held = named_modifiers(flags);
                let at = event.location();
                let at = (at.x.round() as i32, at.y.round() as i32);
                let click = |button: Button| {
                    if button == Button::Primary {
                        crate::manager::clicked(|| Some(at));
                    }
                    CallbackResult::Keep
                };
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
                            return click(button);
                        }
                        let Some(config) = crate::manager::tiling_config() else {
                            return click(button);
                        };
                        let Some(gesture) = config.pointer.gesture(Platform::Macos, button, held)
                        else {
                            return click(button);
                        };
                        if !finds_window(ANSWER_WAIT, |answer| {
                            let press = Event::Press(gesture, at, Box::new(config), answer);
                            let _ = sender.send(press);
                        }) {
                            return CallbackResult::Keep;
                        }
                        pressed.set(Some(button));
                        CallbackResult::Drop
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
    loop {
        let event = match events.next(drag.key_check()) {
            Ok(event) => event,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                drag.check_keys(&Windows, || {
                    let held = named_modifiers(FLAGS.load(Ordering::Relaxed));
                    config.modifier_drag_keys(Platform::Macos, held)
                });
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match event {
            Event::Press(gesture, at, settings, answer) => {
                config = *settings;
                drag.cancel(&Windows, &Ax);
                if let Some((window, _)) = super::macos::window_at(at) {
                    drag.press(&Ax, gesture, WindowHandle::new(window), at);
                }
                let _ = answer.send(drag.active());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_with_the_move_key_is_taken_only_when_a_window_is_there_to_drag() {
        let answers = |found: bool| {
            finds_window(Duration::from_secs(5), |answer| {
                std::thread::spawn(move || answer.send(found));
            })
        };
        assert!(answers(true));
        assert!(!answers(false));
        assert!(!finds_window(Duration::from_secs(5), drop));

        let mut asked = None;
        assert!(finds_window(Duration::ZERO, |answer| asked = Some(answer)));
    }
}
