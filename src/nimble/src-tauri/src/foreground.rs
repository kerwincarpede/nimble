//! Windows lets only the app that received the last input bring a window to the
//! front. Nimble swallows the leader keys in a hook, which does not count.

use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, GetForegroundWindow, GetWindowTextW, SetForegroundWindow,
    SwitchToThisWindow,
};

const ATTEMPTS: usize = 5;
const RETRY: Duration = Duration::from_millis(20);
const POLL_CAP: Duration = Duration::from_millis(16);

/// The desktop tests show this in their log, where nobody can watch the screen.
pub(crate) fn trace(message: impl FnOnce() -> String) {
    if cfg!(feature = "desktop-tests") {
        eprintln!("foreground: {}", message());
    }
}

fn describe(window: HWND) -> String {
    let mut title = [0; 128];
    let length = unsafe { GetWindowTextW(window, &mut title) };
    let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
    format!("{title:?} ({:?})", window.0)
}

pub(crate) fn front() -> String {
    describe(unsafe { GetForegroundWindow() })
}

/// Sends a mouse move of no distance, which makes Nimble the last input's source.
pub(crate) fn claim() {
    let still = INPUT {
        r#type: INPUT_MOUSE,
        ..INPUT::default()
    };
    unsafe { SendInput(&[still], size_of::<INPUT>() as i32) };
}

/// Lets the app that the next action opens come to the front.
pub(crate) fn share() {
    claim();
    let shared = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    trace(|| format!("shared foreground: {shared:?}"));
}

pub(crate) fn is_front(window: HWND) -> bool {
    unsafe { GetForegroundWindow() == window }
}

pub(crate) fn activate(window: HWND) -> bool {
    for attempt in 0..ATTEMPTS {
        if is_front(window) {
            return true;
        }
        claim();
        let _ = unsafe { SetForegroundWindow(window) };
        if crate::backoff::wait_until(|| is_front(window), RETRY, POLL_CAP) {
            return true;
        }
        trace(|| {
            format!(
                "attempt {attempt} to raise {} left {} in front",
                describe(window),
                front()
            )
        });
    }
    unsafe { SwitchToThisWindow(window, true) };
    is_front(window)
}
