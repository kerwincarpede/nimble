//! Windows lets only the app that received the last input bring a window to the
//! front. Nimble swallows the leader keys in a hook, which does not count.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, IsWindowEnabled, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, EnumThreadWindows, GW_ENABLEDPOPUP, GW_OWNER, GWL_EXSTYLE,
    GetForegroundWindow, GetLastActivePopup, GetShellWindow, GetWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW,
    SwitchToThisWindow, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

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
    let title = crate::win32_window::title(window, &mut [0; 128]);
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

const UNASSIGNED: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

pub(crate) fn keep_menu_closed(tag: usize) {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: UNASSIGNED,
                dwFlags: flags,
                dwExtraInfo: tag,
                ..KEYBDINPUT::default()
            },
        },
    };
    let events = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
}

const fn unlisted(style: isize) -> isize {
    (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize)
}

pub(crate) fn leave_switcher(window: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, unlisted(style));
    }
}

/// Lets the app that the next action opens come to the front.
pub(crate) fn share() {
    claim();
    let shared = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    trace(|| format!("shared foreground: {shared:?}"));
}

pub(crate) fn is_front(window: HWND) -> bool {
    let front = unsafe { GetForegroundWindow() };
    front == window || (!front.is_invalid() && front == unsafe { GetLastActivePopup(window) })
}

fn keyboard_receiver(window: HWND) -> HWND {
    if unsafe { IsWindowEnabled(window) }.as_bool() {
        return window;
    }
    let popups = unsafe {
        [
            GetLastActivePopup(window),
            GetWindow(window, GW_ENABLEDPOPUP).unwrap_or_default(),
        ]
    };
    popups
        .into_iter()
        .find(|popup| unsafe {
            IsWindowVisible(*popup).as_bool() && IsWindowEnabled(*popup).as_bool()
        })
        .or_else(|| ownerless_dialog(window))
        .unwrap_or(window)
}

fn ownerless_dialog(window: HWND) -> Option<HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        let _ = EnumThreadWindows(thread, Some(collect), LPARAM(&raw mut windows as isize));
    }
    let mut dialogs = windows.into_iter().filter(|other| unsafe {
        IsWindowVisible(*other).as_bool()
            && !IsIconic(*other).as_bool()
            && IsWindowEnabled(*other).as_bool()
            && !GetWindow(*other, GW_OWNER).is_ok_and(|owner| !owner.is_invalid())
            && crate::win32_window::class_name(*other) == "#32770"
    });
    dialogs.next().filter(|_| dialogs.next().is_none())
}

unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    unsafe { &mut *(data.0 as *mut Vec<HWND>) }.push(window);
    true.into()
}

pub(crate) fn owned_dialogs(window: HWND) -> Vec<HWND> {
    let mut dialogs = Vec::new();
    let mut dialog = keyboard_receiver(window);
    while dialog != window {
        dialogs.push(dialog);
        match unsafe { GetWindow(dialog, GW_OWNER) } {
            Ok(owner) if !owner.is_invalid() => dialog = owner,
            _ => return Vec::new(),
        }
    }
    dialogs
}

fn desktop_class(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW")
}

fn desktop_in_front() -> bool {
    let front = unsafe { GetForegroundWindow() };
    !front.is_invalid() && desktop_class(&crate::win32_window::class_name(front))
}

pub(crate) fn activate_desktop() -> bool {
    let shell = unsafe { GetShellWindow() };
    !shell.is_invalid() && bring(shell, desktop_in_front)
}

pub(crate) fn activate(window: HWND) -> bool {
    let window = keyboard_receiver(window);
    bring(window, || is_front(window))
}

fn bring(window: HWND, arrived: impl Fn() -> bool) -> bool {
    for attempt in 0..ATTEMPTS {
        if arrived() {
            return true;
        }
        claim();
        let _ = unsafe { SetForegroundWindow(window) };
        if crate::backoff::wait_until(&arrived, RETRY, POLL_CAP) {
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
    arrived()
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::{
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, SW_SHOWMINNOACTIVE, ShowWindow, WS_EX_NOACTIVATE,
                WS_POPUP, WS_VISIBLE,
            },
        },
        core::w,
    };

    use super::*;

    fn window_owned_by(owner: Option<HWND>) -> HWND {
        unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("Test"),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                0,
                0,
                owner,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    #[test]
    fn the_keyboard_goes_to_the_dialog_that_blocks_a_window() {
        let app = window_owned_by(None);
        let editor = window_owned_by(Some(app));
        assert_eq!(keyboard_receiver(editor), editor);
        let save_as = window_owned_by(Some(editor));
        assert_eq!(keyboard_receiver(editor), editor, "nothing blocks it");
        let _ = unsafe { EnableWindow(editor, false) };
        assert_eq!(keyboard_receiver(editor), save_as);
        let _ = unsafe { DestroyWindow(save_as) };
        assert_eq!(keyboard_receiver(editor), editor, "no dialog to use");
        let _ = unsafe { DestroyWindow(app) };
    }

    #[test]
    fn either_window_explorer_shows_the_desktop_in_counts_as_the_desktop() {
        assert!(desktop_class("Progman"));
        assert!(desktop_class("WorkerW"));
        assert!(!desktop_class("CabinetWClass"));
        assert!(!desktop_class(""));
    }

    fn dialog() -> HWND {
        unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("#32770"),
                w!("Test"),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    #[test]
    fn the_keyboard_goes_to_a_blocking_dialog_that_names_no_owner() {
        let app = window_owned_by(None);
        let other = window_owned_by(None);
        let question = dialog();
        assert_eq!(keyboard_receiver(app), app, "nothing blocks it");
        let _ = unsafe { EnableWindow(app, false) };
        assert_eq!(keyboard_receiver(app), question);
        assert!(owned_dialogs(app).is_empty(), "it is a window of its own");
        let second = dialog();
        assert_eq!(keyboard_receiver(app), app, "either could block it");
        for window in [second, question, other, app] {
            let _ = unsafe { DestroyWindow(window) };
        }
    }

    #[test]
    fn a_minimised_dialog_that_names_no_owner_never_takes_the_keyboard() {
        let app = window_owned_by(None);
        let question = dialog();
        let _ = unsafe { EnableWindow(app, false) };
        assert_eq!(keyboard_receiver(app), question);
        let _ = unsafe { ShowWindow(question, SW_SHOWMINNOACTIVE) };
        assert_eq!(keyboard_receiver(app), app);
        for window in [question, app] {
            let _ = unsafe { DestroyWindow(window) };
        }
    }

    #[test]
    fn every_dialog_between_a_window_and_the_keyboard_is_found() {
        let app = window_owned_by(None);
        assert!(owned_dialogs(app).is_empty());
        let save_as = window_owned_by(Some(app));
        let _ = unsafe { EnableWindow(app, false) };
        let overwrite = window_owned_by(Some(save_as));
        let _ = unsafe { EnableWindow(save_as, false) };
        assert_eq!(owned_dialogs(app), [overwrite, save_as]);
        let _ = unsafe { DestroyWindow(app) };
    }

    #[test]
    fn an_overlay_is_left_out_of_the_window_switcher() {
        let listed = WS_EX_APPWINDOW.0 as isize | 0x20;
        assert_eq!(unlisted(listed), WS_EX_TOOLWINDOW.0 as isize | 0x20);
    }
}
