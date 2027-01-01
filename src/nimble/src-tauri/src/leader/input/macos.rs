use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::time::{Duration, Instant};

use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType, CallbackResult, EventField, KeyCode,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use tauri_plugin_global_shortcut::Code;

use super::typing::{Held, Typing};
use super::{Decision, Driver, HyperGate, HyperResponse, HyperTap, InputGate, KeyEvent, KeyKind};

pub(crate) const REPLAY_TAG: i64 = 0x4749_4d42;
const LEFT_CONTROL_FLAG: u64 = 0x01;
const LEFT_SHIFT_FLAG: u64 = 0x02;
const RIGHT_SHIFT_FLAG: u64 = 0x04;
const LEFT_COMMAND_FLAG: u64 = 0x08;
const RIGHT_COMMAND_FLAG: u64 = 0x10;
const LEFT_OPTION_FLAG: u64 = 0x20;
const RIGHT_CONTROL_FLAG: u64 = 0x2000;
const NON_COALESCED_FLAG: u64 = 0x100;
const COMBINED_SESSION_STATE: i32 = 0;
const HID_SYSTEM_STATE: i32 = 1;
const KEY_STATE: i32 = if cfg!(feature = "simulated-keys") {
    COMBINED_SESSION_STATE
} else {
    HID_SYSTEM_STATE
};
const SCROLL_COASTS: f64 = 0.25;
const HYPER_KEY: u16 = KeyCode::F20;

fn hyper_flags(include_shift: bool) -> CGEventFlags {
    let mut bits = CGEventFlags::CGEventFlagControl.bits()
        | CGEventFlags::CGEventFlagAlternate.bits()
        | CGEventFlags::CGEventFlagCommand.bits()
        | LEFT_CONTROL_FLAG
        | LEFT_OPTION_FLAG
        | LEFT_COMMAND_FLAG
        | NON_COALESCED_FLAG;
    if include_shift {
        bits |= CGEventFlags::CGEventFlagShift.bits() | LEFT_SHIFT_FLAG;
    }
    CGEventFlags::from_bits_retain(bits)
}

fn apply_hyper_flags(
    flags: CGEventFlags,
    include_shift: bool,
    strip_right_control: bool,
) -> CGEventFlags {
    let base = if strip_right_control {
        flags.bits() & !RIGHT_CONTROL_FLAG
    } else {
        flags.bits()
    };
    CGEventFlags::from_bits_retain(base | hyper_flags(include_shift).bits())
}

use core_foundation::runloop as cf;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopWakeUp(rl: *mut c_void);
    fn CFRetain(cf: *const c_void) -> *const c_void;
    fn CFRelease(cf: *const c_void);
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source: u8) -> i32;
}

const IDLE_WAIT: Duration = Duration::from_secs(60);
const SECURE_INPUT_POLL: Duration = Duration::from_millis(48);

/// Wakes the leader run loop from another thread.
///
/// `CFRunLoopWakeUp` alone does not end `CFRunLoopRunInMode` while the loop
/// has other sources, such as the event tap, so the waker adds its own
/// version-0 source and signals it before waking the loop. A signal sent
/// before the loop starts waiting stays pending and ends the next wait.
pub(super) struct RunLoopWaker {
    run_loop: *mut c_void,
    source: cf::CFRunLoopSourceRef,
}

unsafe impl Send for RunLoopWaker {}

extern "C" fn wake_source_perform(_info: *const c_void) {}

impl RunLoopWaker {
    fn current() -> Self {
        let run_loop = unsafe { CFRunLoopGetCurrent() };
        unsafe { CFRetain(run_loop) };
        let mut context = cf::CFRunLoopSourceContext {
            version: 0,
            info: std::ptr::null_mut(),
            retain: None,
            release: None,
            copyDescription: None,
            equal: None,
            hash: None,
            schedule: None,
            cancel: None,
            perform: wake_source_perform,
        };
        let source = unsafe { cf::CFRunLoopSourceCreate(std::ptr::null(), 0, &mut context) };
        if !source.is_null() {
            unsafe {
                cf::CFRunLoopAddSource(run_loop.cast(), source, cf::kCFRunLoopDefaultMode);
            }
        }
        Self { run_loop, source }
    }

    pub(super) fn wake(&self) {
        unsafe {
            if !self.source.is_null() {
                cf::CFRunLoopSourceSignal(self.source);
            }
            CFRunLoopWakeUp(self.run_loop);
        }
    }
}

impl Drop for RunLoopWaker {
    fn drop(&mut self) {
        unsafe {
            if !self.source.is_null() {
                cf::CFRunLoopSourceInvalidate(self.source);
                CFRelease(self.source.cast());
            }
            CFRelease(self.run_loop);
        }
    }
}

struct RunLoopGuard<'a> {
    input: &'a super::NativeInput,
}

impl<'a> RunLoopGuard<'a> {
    fn attach(input: &'a super::NativeInput) -> Self {
        *super::lock(&input.macos_waker) = Some(RunLoopWaker::current());
        Self { input }
    }
}

impl Drop for RunLoopGuard<'_> {
    fn drop(&mut self) {
        *super::lock(&self.input.macos_waker) = None;
    }
}

fn next_wait(
    now: Instant,
    hold_deadline: Option<Instant>,
    secure_deadline: Option<Instant>,
) -> Duration {
    match (hold_deadline, secure_deadline) {
        (Some(hold), Some(secure)) => hold.min(secure).saturating_duration_since(now),
        (Some(hold), None) => hold.saturating_duration_since(now),
        (None, Some(secure)) => secure.saturating_duration_since(now),
        (None, None) => IDLE_WAIT,
    }
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
    fn CGEventSourceCounterForEventType(state_id: i32, event_type: u32) -> u32;
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
    fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
    fn CGEventKeyboardGetUnicodeString(
        event: *mut c_void,
        max_length: std::ffi::c_ulong,
        actual_length: *mut std::ffi::c_ulong,
        buffer: *mut u16,
    );
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Typed {
    text: Option<char>,
    modified_text: Option<char>,
}

fn typed(event: &CGEvent) -> Typed {
    let flags = event.get_flags();
    if flags.contains(CGEventFlags::CGEventFlagNumericPad) {
        return Typed::default();
    }
    let shifted = flags.contains(CGEventFlags::CGEventFlagShift);
    let own = crate::runtime::key_layout::macos::typed_by(
        event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16,
        shifted,
        event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYBOARD_TYPE) as u32,
    );
    prefer_own(own, event_text(event), shifted)
}

fn prefer_own(own: Option<char>, event: Option<char>, shifted: bool) -> Typed {
    match own {
        Some(own) => Typed {
            text: Some(own),
            modified_text: if shifted {
                event
                    .map(|event| event.to_ascii_uppercase())
                    .filter(|event| event.is_ascii_uppercase() && !own.is_ascii())
            } else {
                event.filter(|&event| event != own)
            },
        },
        None => Typed {
            text: event,
            modified_text: None,
        },
    }
}

fn event_text(event: &CGEvent) -> Option<char> {
    use foreign_types::ForeignType;
    let mut buffer = [0u16; 4];
    let mut length: std::ffi::c_ulong = 0;
    unsafe {
        CGEventKeyboardGetUnicodeString(
            event.as_ptr().cast(),
            buffer.len() as std::ffi::c_ulong,
            &mut length,
            buffer.as_mut_ptr(),
        )
    };
    let units = buffer.get(..usize::try_from(length).ok()?)?;
    let mut chars = char::decode_utf16(units.iter().copied());
    match (chars.next(), chars.next()) {
        (Some(Ok(c)), None) if !c.is_control() => Some(c),
        _ => None,
    }
}

fn key_is_down(key: u32) -> bool {
    unsafe { CGEventSourceKeyState(KEY_STATE, key as u16) }
}

fn right_modifier(key: u32) -> bool {
    [
        KeyCode::RIGHT_COMMAND,
        KeyCode::RIGHT_OPTION,
        KeyCode::RIGHT_CONTROL,
    ]
    .contains(&(key as u16))
}

fn button_is_down() -> bool {
    (0..=4).any(|button| unsafe { CGEventSourceButtonState(KEY_STATE, button) })
}

#[derive(Debug, Clone, Copy)]
struct PointerCount {
    clicks: u32,
    scrolls: u32,
    scroll_age: f64,
}

impl PointerCount {
    fn read() -> Self {
        let count = |event_type: CGEventType| unsafe {
            CGEventSourceCounterForEventType(KEY_STATE, event_type as u32)
        };
        Self {
            clicks: count(CGEventType::LeftMouseDown)
                .wrapping_add(count(CGEventType::RightMouseDown))
                .wrapping_add(count(CGEventType::OtherMouseDown)),
            scrolls: count(CGEventType::ScrollWheel),
            scroll_age: unsafe {
                CGEventSourceSecondsSinceLastEventType(KEY_STATE, CGEventType::ScrollWheel as u32)
            },
        }
    }

    fn coasts_for(&self) -> Option<Duration> {
        (self.scroll_age < SCROLL_COASTS)
            .then(|| Duration::from_secs_f64((SCROLL_COASTS - self.scroll_age).max(0.001)))
    }

    fn used_by(&mut self, now: Self) -> bool {
        if self.clicks == now.clicks && self.coasts_for().is_some() {
            *self = now;
            return false;
        }
        self.clicks != now.clicks || self.scrolls != now.scrolls
    }
}

#[derive(Default)]
struct SecureShortcuts {
    secure: Cell<bool>,
    registered: Cell<bool>,
}

impl SecureShortcuts {
    fn change(&self, secure: bool, flags: u64) -> Option<bool> {
        self.secure.set(secure);
        self.modifiers_changed(flags)
    }

    fn modifiers_changed(&self, flags: u64) -> Option<bool> {
        let wanted = self.secure.get() && flags & RIGHT_CONTROL_FLAG != 0;
        (self.registered.replace(wanted) != wanted).then_some(wanted)
    }
}

fn accepts(key: u16, user_data: i64, source_pid: i64) -> bool {
    key != KeyCode::FUNCTION
        && user_data != REPLAY_TAG
        && (cfg!(feature = "simulated-keys") || source_pid <= 0)
}

pub(super) fn start(driver: Driver) {
    std::thread::spawn(move || {
        loop {
            if crate::runtime::permissions::can_filter_keys() {
                run(&driver);
            }
            driver.capability(
                false,
                Some(stopped(crate::runtime::permissions::can_filter_keys()).into()),
            );
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

fn stopped(allowed: bool) -> &'static str {
    if allowed {
        "macOS did not start key capture. Nimble tries again every few seconds."
    } else {
        "Allow Nimble in Accessibility and Input Monitoring in System Settings to capture taps and holds."
    }
}

fn code(key: u16) -> Option<Code> {
    Some(match key {
        KeyCode::RIGHT_COMMAND => Code::MetaRight,
        KeyCode::RIGHT_OPTION => Code::AltRight,
        KeyCode::RIGHT_CONTROL => Code::ControlRight,
        KeyCode::TAB => Code::Tab,
        KeyCode::SPACE => Code::Space,
        KeyCode::F1 => Code::F1,
        KeyCode::F2 => Code::F2,
        KeyCode::F3 => Code::F3,
        KeyCode::F4 => Code::F4,
        KeyCode::F5 => Code::F5,
        KeyCode::F6 => Code::F6,
        KeyCode::F7 => Code::F7,
        KeyCode::F8 => Code::F8,
        KeyCode::F9 => Code::F9,
        KeyCode::F10 => Code::F10,
        KeyCode::F11 => Code::F11,
        KeyCode::F12 => Code::F12,
        KeyCode::F13 => Code::F13,
        KeyCode::F14 => Code::F14,
        KeyCode::F15 => Code::F15,
        KeyCode::F16 => Code::F16,
        KeyCode::F17 => Code::F17,
        KeyCode::F18 => Code::F18,
        KeyCode::F19 => Code::F19,
        _ => return None,
    })
}

fn modifier_down(key: u16, flags: CGEventFlags) -> bool {
    let flag = match key {
        KeyCode::COMMAND => LEFT_COMMAND_FLAG,
        KeyCode::RIGHT_COMMAND => RIGHT_COMMAND_FLAG,
        KeyCode::SHIFT => LEFT_SHIFT_FLAG,
        KeyCode::RIGHT_SHIFT => RIGHT_SHIFT_FLAG,
        KeyCode::OPTION => LEFT_OPTION_FLAG,
        KeyCode::RIGHT_OPTION => 0x40,
        KeyCode::CONTROL => LEFT_CONTROL_FLAG,
        KeyCode::RIGHT_CONTROL => RIGHT_CONTROL_FLAG,
        KeyCode::FUNCTION => CGEventFlags::CGEventFlagSecondaryFn.bits(),
        _ => 0,
    };
    flags.bits() & flag != 0
}

fn kind(event_type: &CGEventType, key: u16) -> KeyKind {
    match (event_type, key) {
        (CGEventType::FlagsChanged, KeyCode::SHIFT | KeyCode::RIGHT_SHIFT) => KeyKind::Shift,
        (CGEventType::FlagsChanged, _) => KeyKind::Modifier,
        _ => KeyKind::Key,
    }
}

fn with_shift(press: CGEventFlags, now: CGEventFlags) -> CGEventFlags {
    let shift = CGEventFlags::CGEventFlagShift.bits() | LEFT_SHIFT_FLAG | RIGHT_SHIFT_FLAG;
    CGEventFlags::from_bits_retain(press.bits() | (now.bits() & shift))
}

fn modified(key: u16, flags: CGEventFlags) -> bool {
    let mut modifiers = CGEventFlags::CGEventFlagShift
        | CGEventFlags::CGEventFlagControl
        | CGEventFlags::CGEventFlagAlternate
        | CGEventFlags::CGEventFlagCommand;
    let own = match key {
        KeyCode::RIGHT_COMMAND if flags.bits() & LEFT_COMMAND_FLAG == 0 => {
            CGEventFlags::CGEventFlagCommand
        }
        KeyCode::RIGHT_OPTION if flags.bits() & LEFT_OPTION_FLAG == 0 => {
            CGEventFlags::CGEventFlagAlternate
        }
        KeyCode::RIGHT_CONTROL if flags.bits() & LEFT_CONTROL_FLAG == 0 => {
            CGEventFlags::CGEventFlagControl
        }
        _ => CGEventFlags::empty(),
    };
    modifiers.remove(own);
    flags.intersects(modifiers)
}

fn replay(proxy: CGEventTapProxy, event: &CGEvent) {
    event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, REPLAY_TAG);
    event.post_from_tap(proxy);
}

fn replay_to_the_app(event: &CGEvent) {
    event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, REPLAY_TAG);
    event.post(CGEventTapLocation::Session);
}

fn pastes(event: &CGEvent) -> bool {
    let flags = event.get_flags();
    if !flags.contains(CGEventFlags::CGEventFlagCommand)
        || flags.contains(CGEventFlags::CGEventFlagControl)
    {
        return false;
    }
    let key = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
    let types = crate::runtime::key_layout::macos::typed_by(
        key,
        false,
        event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYBOARD_TYPE) as u32,
    );
    match types {
        Some(types) if types.is_ascii() => types == 'v',
        _ => key == KeyCode::ANSI_V,
    }
}

struct Outlet<'a> {
    typing: &'a Typing,
    held: RefCell<Held<CGEvent>>,
}

impl Outlet<'_> {
    fn replay(&self, proxy: CGEventTapProxy, event: &CGEvent) {
        if !self.holds(event) {
            replay(proxy, event);
        }
    }

    fn holds(&self, event: &CGEvent) -> bool {
        let mut held = self.held.borrow_mut();
        let holds = held.holds(self.typing, || pastes(event));
        if holds {
            held.keep(self.typing, event.clone(), pastes(event));
        }
        holds
    }

    fn let_go(&self) -> Vec<CGEvent> {
        self.held.borrow_mut().let_go(self.typing, Instant::now())
    }
}

fn send_escape(outlet: &Outlet, proxy: CGEventTapProxy) {
    let Ok(source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) else {
        return;
    };
    for down in [true, false] {
        if let Ok(event) = CGEvent::new_keyboard_event(source.clone(), KeyCode::ESCAPE, down) {
            event.set_flags(CGEventFlags::empty());
            outlet.replay(proxy, &event);
        }
    }
}

fn run(driver: &Driver) {
    let gate = RefCell::new(InputGate::default());
    let hyper = RefCell::new(HyperGate::default());
    let deferred = RefCell::new(None::<CGEvent>);
    let secure = SecureShortcuts::default();
    let pointer = Cell::new(None::<PointerCount>);
    let outlet = Outlet {
        typing: &driver.input.typing,
        held: RefCell::default(),
    };
    let given_back = || {
        let used = pointer.get().is_some_and(|mut count| {
            let used = count.used_by(PointerCount::read());
            pointer.set(Some(count));
            used
        });
        (used && gate.borrow_mut().pointer_used())
            .then(|| deferred.borrow_mut().take())
            .flatten()
    };
    let disabled = Cell::new(false);
    let on_event = |proxy, event_type, event: &CGEvent| {
        if matches!(
            event_type,
            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
        ) {
            disabled.set(true);
            return CallbackResult::Keep;
        }
        let flags = event.get_flags();
        if matches!(event_type, CGEventType::FlagsChanged)
            && let Some(register) = secure.modifiers_changed(flags.bits())
        {
            (driver.secure_input)(register);
        }
        let key = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
        let down = match event_type {
            CGEventType::KeyDown => true,
            CGEventType::FlagsChanged => modifier_down(key, flags),
            _ => false,
        };
        if !accepts(
            key,
            event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA),
            event.get_integer_value_field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID),
        ) {
            return CallbackResult::Keep;
        }
        for waited in outlet.let_go() {
            replay(proxy, &waited);
        }
        let repeat = event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
        if let Some(config) = driver.hyper_config() {
            let is_flags = matches!(event_type, CGEventType::FlagsChanged);
            let is_hyper_key = if config.secure_input {
                is_flags && key == KeyCode::RIGHT_CONTROL
            } else {
                !is_flags && key == HYPER_KEY
            };
            if is_hyper_key || !is_flags {
                let held = hyper.borrow().held;
                if held && !is_hyper_key && down && !repeat {
                    let still_down = if config.secure_input {
                        flags.bits() & RIGHT_CONTROL_FLAG != 0
                    } else {
                        key_is_down(u32::from(HYPER_KEY))
                    };
                    hyper.borrow_mut().reconcile_held(still_down);
                }
                let (hyper_response, generation) =
                    driver.hyper_event(&mut hyper.borrow_mut(), is_hyper_key, down, repeat, None);
                match hyper_response {
                    HyperResponse::Pass => {}
                    HyperResponse::Consume { tap } => {
                        match tap {
                            HyperTap::None => {}
                            HyperTap::OpenLeader(path) => driver.open(Some(path), generation),
                            HyperTap::SendEscape => send_escape(&outlet, proxy),
                            HyperTap::ToggleCapsLock => super::super::hyper::toggle_caps_lock(),
                        }
                        return CallbackResult::Drop;
                    }
                    HyperResponse::Chord {
                        include_shift,
                        strip_right_control,
                    } => event.set_flags(apply_hyper_flags(
                        flags,
                        include_shift,
                        strip_right_control,
                    )),
                }
            }
        }
        let flags = event.get_flags();
        if let Some(press) = given_back() {
            outlet.replay(proxy, &press);
        }
        if down && !repeat {
            let current = u32::from(key);
            let mut gate = gate.borrow_mut();
            gate.reconcile_down(|held| held != current && key_is_down(held));
            gate.reconcile_taken(|held| {
                held != current && (right_modifier(held) || key_is_down(held))
            });
        }
        let reads_text = gate
            .borrow()
            .reads_text(matches!(event_type, CGEventType::KeyDown), repeat);
        let typed = if reads_text {
            typed(event)
        } else {
            Typed::default()
        };
        let leader = code(key);
        let (response, generation) = driver.event(
            &mut gate.borrow_mut(),
            KeyEvent {
                key: u32::from(key),
                kind: kind(&event_type, key),
                code: leader,
                down,
                repeat,
                injected: false,
                modified: modified(key, flags)
                    || (leader.is_some() && down && !repeat && button_is_down()),
                text: typed.text,
                modified_text: typed.modified_text,
            },
        );
        driver.open(response.open, generation);
        let press =
            gate.borrow()
                .update_deferred(response.decision, &mut deferred.borrow_mut(), || {
                    event.clone()
                });
        pointer.set(match response.decision {
            Decision::Defer => Some(PointerCount::read()),
            _ => pointer.get().filter(|_| gate.borrow().pending.is_some()),
        });
        match response.decision {
            Decision::Pass if outlet.holds(event) => CallbackResult::Drop,
            Decision::Pass => CallbackResult::Keep,
            Decision::Consume | Decision::Defer => CallbackResult::Drop,
            Decision::Replay => {
                if let Some(press) = press {
                    press.set_flags(with_shift(press.get_flags(), flags));
                    outlet.replay(proxy, &press);
                }
                outlet.replay(proxy, event);
                CallbackResult::Drop
            }
        }
    };
    let tap = unsafe {
        CGEventTap::new_unchecked(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            vec![
                CGEventType::KeyDown,
                CGEventType::KeyUp,
                CGEventType::FlagsChanged,
            ],
            on_event,
        )
    };
    let Ok(tap) = tap else {
        return;
    };
    let Ok(source) = tap.mach_port().create_runloop_source(0) else {
        return;
    };
    cf::CFRunLoop::get_current().add_source(&source, unsafe { cf::kCFRunLoopCommonModes });
    tap.enable();
    let _waker = RunLoopGuard::attach(&driver.input);
    driver.capability(true, None);
    let mut next_secure: Option<Instant> = None;
    loop {
        if disabled.take() {
            if !crate::runtime::permissions::can_filter_keys() {
                break;
            }
            let flags = unsafe { CGEventSourceFlagsState(KEY_STATE) };
            let is_down = |key| {
                key_is_down(key) || modifier_down(key as u16, CGEventFlags::from_bits_retain(flags))
            };
            if gate.borrow_mut().resume(is_down) {
                *deferred.borrow_mut() = None;
            }
            let secure_input = driver
                .hyper_config()
                .is_some_and(|config| config.secure_input);
            hyper
                .borrow_mut()
                .reconcile_held(is_down(u32::from(if secure_input {
                    KeyCode::RIGHT_CONTROL
                } else {
                    HYPER_KEY
                })));
            tap.enable();
        }
        let now = Instant::now();
        let watch_secure = driver
            .hyper_config()
            .is_some_and(|config| config.secure_input);
        if !watch_secure || next_secure.is_none_or(|at| now >= at) {
            let active = watch_secure && unsafe { IsSecureEventInputEnabled() };
            let flags = if active {
                unsafe { CGEventSourceFlagsState(KEY_STATE) }
            } else {
                0
            };
            if let Some(register) = secure.change(active, flags) {
                (driver.secure_input)(register);
            }
            next_secure = watch_secure.then(|| Instant::now() + SECURE_INPUT_POLL);
        }
        let now = Instant::now();
        let coasted = pointer
            .get()
            .filter(|_| gate.borrow().opening().is_some())
            .and_then(|count| count.coasts_for())
            .map(|left| now + left);
        let held_until = outlet.held.borrow().deadline(outlet.typing);
        let hold_deadline = [gate.borrow().next_deadline(), coasted, held_until]
            .into_iter()
            .flatten()
            .min();
        let wait = next_wait(now, hold_deadline, next_secure);
        if !wait.is_zero() {
            unsafe {
                CFRunLoopRunInMode(kCFRunLoopDefaultMode, wait.as_secs_f64(), 1);
            }
        }
        for waited in outlet.let_go() {
            replay_to_the_app(&waited);
        }
        if let Some(press) = given_back()
            && !outlet.holds(&press)
        {
            replay_to_the_app(&press);
        }
        driver.tick(&mut gate.borrow_mut());
    }
    for waited in outlet.held.borrow_mut().all() {
        replay_to_the_app(&waited);
    }
    if let Some(register) = secure.change(false, 0) {
        (driver.secure_input)(register);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_test_build_accepts_simulated_keys() {
        assert!(accepts(KeyCode::F9, 0, 0));
        assert!(!accepts(KeyCode::FUNCTION, 0, 0));
        assert!(!accepts(KeyCode::F9, REPLAY_TAG, 0));
        assert!(!accepts(KeyCode::F9, REPLAY_TAG, 42));
        assert_eq!(
            accepts(KeyCode::F9, 0, 42),
            cfg!(feature = "simulated-keys")
        );
        assert_eq!(
            KEY_STATE,
            if cfg!(feature = "simulated-keys") {
                COMBINED_SESSION_STATE
            } else {
                HID_SYSTEM_STATE
            }
        );
    }

    #[test]
    fn native_chord_text_leaves_keypad_keys_to_the_menu_window() {
        let source = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
        let digit = CGEvent::new_keyboard_event(source.clone(), KeyCode::ANSI_1, true).unwrap();
        digit.set_string("1");
        let keypad = CGEvent::new_keyboard_event(source, KeyCode::ANSI_KEYPAD_1, true).unwrap();
        keypad.set_string("1");
        keypad.set_flags(CGEventFlags::CGEventFlagNumericPad);
        assert_eq!(typed(&digit).text, Some('1'));
        assert_eq!(typed(&keypad), Typed::default());
    }

    #[test]
    fn the_user_s_own_paste_is_told_from_other_keys() {
        let command = CGEventFlags::CGEventFlagCommand;
        let shift = CGEventFlags::CGEventFlagShift;
        let control = CGEventFlags::CGEventFlagControl;
        let source = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
        for (key, flags, expected) in [
            (KeyCode::ANSI_V, command, true),
            (KeyCode::ANSI_V, command | shift, true),
            (KeyCode::ANSI_V, CGEventFlags::empty(), false),
            (KeyCode::ANSI_V, command | control, false),
            (KeyCode::ANSI_C, command, false),
            (KeyCode::RETURN, command, false),
        ] {
            let event = CGEvent::new_keyboard_event(source.clone(), key, true).unwrap();
            event.set_flags(flags);
            assert_eq!(pastes(&event), expected, "{key} with {flags:?}");
        }
    }

    #[test]
    fn a_leader_s_own_modifier_does_not_change_the_character_of_a_cut() {
        let chosen = |own, event, shifted| {
            let typed = prefer_own(own, event, shifted);
            (typed.text, typed.modified_text)
        };
        assert_eq!(chosen(Some('w'), Some('∑'), false), (Some('w'), Some('∑')));
        assert_eq!(chosen(Some('w'), None, false), (Some('w'), None));
        assert_eq!(chosen(Some('w'), Some('w'), false), (Some('w'), None));
        assert_eq!(chosen(Some('A'), Some('a'), true), (Some('A'), None));
        assert_eq!(chosen(None, Some('a'), false), (Some('a'), None));
        assert_eq!(chosen(Some('Ц'), Some('w'), true), (Some('Ц'), Some('W')));
        assert_eq!(chosen(Some('Ц'), Some('W'), true), (Some('Ц'), Some('W')));
        assert_eq!(chosen(Some('Ö'), Some('ö'), true), (Some('Ö'), None));
    }

    #[test]
    fn maps_supported_keycodes_and_modifier_flags() {
        assert_eq!(code(KeyCode::RIGHT_COMMAND), Some(Code::MetaRight));
        assert_eq!(code(KeyCode::RIGHT_CONTROL), Some(Code::ControlRight));
        assert_eq!(code(KeyCode::RIGHT_OPTION), Some(Code::AltRight));
        assert_eq!(code(KeyCode::F19), Some(Code::F19));
        assert_eq!(code(KeyCode::TAB), Some(Code::Tab));
        assert_eq!(code(KeyCode::SPACE), Some(Code::Space));
        assert_eq!(code(KeyCode::F12), Some(Code::F12));
        assert_eq!(code(KeyCode::RETURN), None);

        let command = CGEventFlags::CGEventFlagCommand;
        let right_cmd = command | CGEventFlags::from_bits_retain(RIGHT_COMMAND_FLAG);
        let left_cmd = command | CGEventFlags::from_bits_retain(LEFT_COMMAND_FLAG);
        assert!(modifier_down(KeyCode::RIGHT_COMMAND, right_cmd));
        assert!(!modifier_down(KeyCode::RIGHT_COMMAND, left_cmd));
        assert!(!modified(KeyCode::RIGHT_COMMAND, right_cmd));
        assert!(modified(KeyCode::RIGHT_COMMAND, right_cmd | left_cmd));
        assert!(modified(KeyCode::RIGHT_COMMAND, left_cmd));
        assert!(modified(KeyCode::TAB, CGEventFlags::CGEventFlagShift));
        assert!(!modified(KeyCode::TAB, CGEventFlags::empty()));

        let with_shift = hyper_flags(true);
        assert!(modified(KeyCode::TAB, with_shift));
        assert!(with_shift.contains(CGEventFlags::CGEventFlagShift));
        assert_ne!(with_shift.bits() & LEFT_CONTROL_FLAG, 0);
        assert_ne!(with_shift.bits() & LEFT_SHIFT_FLAG, 0);
        assert_ne!(with_shift.bits() & LEFT_OPTION_FLAG, 0);
        assert_ne!(with_shift.bits() & LEFT_COMMAND_FLAG, 0);

        let without_shift = hyper_flags(false);
        assert!(!without_shift.contains(CGEventFlags::CGEventFlagShift));
        assert_eq!(without_shift.bits() & LEFT_SHIFT_FLAG, 0);
        assert!(without_shift.contains(CGEventFlags::CGEventFlagControl));
        assert!(without_shift.contains(CGEventFlags::CGEventFlagAlternate));
        assert!(without_shift.contains(CGEventFlags::CGEventFlagCommand));

        let rctrl =
            CGEventFlags::CGEventFlagControl | CGEventFlags::from_bits_retain(RIGHT_CONTROL_FLAG);
        let chord = apply_hyper_flags(rctrl, true, true);
        assert_eq!(chord.bits() & RIGHT_CONTROL_FLAG, 0);
        assert_ne!(chord.bits() & LEFT_CONTROL_FLAG, 0);
        assert!(chord.contains(CGEventFlags::CGEventFlagCommand));
        assert_eq!(code(HYPER_KEY), None);
    }

    #[test]
    fn a_replayed_leader_press_keeps_the_shift_pressed_after_it() {
        let command = CGEventFlags::from_bits_retain(
            CGEventFlags::CGEventFlagCommand.bits() | RIGHT_COMMAND_FLAG,
        );
        let shift =
            CGEventFlags::from_bits_retain(CGEventFlags::CGEventFlagShift.bits() | LEFT_SHIFT_FLAG);
        let option = CGEventFlags::CGEventFlagAlternate;
        assert_eq!(with_shift(command, command), command);
        assert_eq!(with_shift(command, shift | option), command | shift);
        assert_eq!(
            kind(&CGEventType::FlagsChanged, KeyCode::RIGHT_SHIFT),
            KeyKind::Shift
        );
        assert_eq!(
            kind(&CGEventType::FlagsChanged, KeyCode::OPTION),
            KeyKind::Modifier
        );
        assert_eq!(kind(&CGEventType::KeyDown, KeyCode::ANSI_A), KeyKind::Key);
    }

    #[test]
    fn a_click_or_a_new_scroll_counts_as_using_the_pointer_but_a_coasting_one_does_not() {
        let still = PointerCount {
            clicks: 4,
            scrolls: 90,
            scroll_age: 3.0,
        };
        let coasting = PointerCount {
            scroll_age: 0.02,
            ..still
        };
        let clicked = PointerCount { clicks: 5, ..still };
        let scrolled = PointerCount {
            scrolls: 91,
            ..still
        };
        let used = |before: PointerCount, now| {
            let mut before = before;
            before.used_by(now)
        };
        assert!(!used(still, still));
        assert!(used(still, clicked) && used(still, scrolled));
        assert!(used(coasting, clicked) && !used(coasting, scrolled));
    }

    #[test]
    fn a_scroll_after_the_last_one_has_run_out_counts_again() {
        let at = |scrolls, scroll_age| PointerCount {
            clicks: 4,
            scrolls,
            scroll_age,
        };
        let mut count = at(90, 0.02);
        assert!(!count.used_by(at(91, 0.01)));
        assert!(count.coasts_for().unwrap() > Duration::from_millis(230));
        assert!(!count.used_by(at(95, 0.26)));
        assert_eq!(count.coasts_for(), None);
        assert!(count.used_by(at(96, 0.0)));
    }

    #[test]
    fn secure_shortcuts_are_registered_only_while_right_control_is_down() {
        let control = CGEventFlags::CGEventFlagControl.bits();
        let left = control | LEFT_CONTROL_FLAG;
        let right = control | RIGHT_CONTROL_FLAG;
        let shortcuts = SecureShortcuts::default();
        assert_eq!(shortcuts.modifiers_changed(right), None);
        assert_eq!(shortcuts.change(true, 0), None);
        assert_eq!(shortcuts.modifiers_changed(left), None);
        assert_eq!(shortcuts.modifiers_changed(right), Some(true));
        assert_eq!(shortcuts.change(true, right), None);
        assert_eq!(shortcuts.modifiers_changed(left | right), None);
        assert_eq!(shortcuts.modifiers_changed(0), Some(false));
        assert_eq!(shortcuts.change(true, right), Some(true));
        assert_eq!(shortcuts.change(false, right), Some(false));
        assert_eq!(shortcuts.change(false, 0), None);
    }

    #[test]
    fn deadline_wait_uses_idle_hold_and_secure_deadlines_and_wakes_run_loop() {
        let now = Instant::now();
        assert_eq!(next_wait(now, None, None), IDLE_WAIT);
        let hold = now + Duration::from_millis(120);
        let secure = now + Duration::from_millis(48);
        assert_eq!(next_wait(now, Some(hold), None), Duration::from_millis(120));
        assert_eq!(
            next_wait(now, None, Some(secure)),
            Duration::from_millis(48)
        );
        assert_eq!(
            next_wait(now, Some(hold), Some(secure)),
            Duration::from_millis(48)
        );
        assert_eq!(
            next_wait(now + Duration::from_millis(200), Some(hold), None),
            Duration::ZERO
        );

        let input = super::super::NativeInput::default();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let thread_input = input.clone();
        std::thread::spawn(move || {
            let _guard = RunLoopGuard::attach(&thread_input);
            // With the waker's source attached, an unsignalled wait runs to its
            // timeout, as it does on the leader thread with the event tap.
            let started = Instant::now();
            unsafe {
                CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 1);
            }
            assert!(started.elapsed() >= Duration::from_millis(40));
            let _ = ready_tx.send(());
            let started = Instant::now();
            unsafe {
                CFRunLoopRunInMode(kCFRunLoopDefaultMode, IDLE_WAIT.as_secs_f64(), 1);
            }
            let _ = done_tx.send(started.elapsed());
        });
        ready_rx.recv().unwrap();
        std::thread::sleep(Duration::from_millis(10));
        input.pause(true);
        let elapsed = done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(elapsed < Duration::from_secs(2), "elapsed: {elapsed:?}");
    }
}
