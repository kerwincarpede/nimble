//! Wakes the window manager when Windows reports a window opening, closing,
//! moving, resizing or taking focus, or a display change. The manager's
//! one-second check still runs if an event is missed.

use std::sync::Once;

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook},
        WindowsAndMessaging::{
            CHILDID_SELF, CreateWindowExW, DefWindowProcW, DispatchMessageW, EVENT_OBJECT_CLOAKED,
            EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_UNCLOAKED,
            EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MOVESIZEEND, GetMessageW, MSG, OBJID_WINDOW, RegisterClassW,
            TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT,
            WINEVENT_SKIPOWNPROCESS, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE, WNDCLASSW,
        },
    },
};
use windows::core::w;

/// The event ranges the manager wakes for. Location changes during a drag
/// are left to the move-and-resize end event, so a window is never laid out
/// while the user still holds it.
const EVENTS: &[(u32, u32)] = &[
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
    (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nimble-window-watch".into())
            .spawn(run);
    });
}

fn run() {
    let hooks: Vec<HWINEVENTHOOK> = EVENTS
        .iter()
        .map(|&(first, last)| unsafe {
            SetWinEventHook(
                first,
                last,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        })
        .collect();
    if hooks.iter().all(HWINEVENTHOOK::is_invalid) {
        eprintln!("Nimble could not watch window events; it checks windows every second instead.");
    }
    display_listener();
    let mut message = MSG::default();
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&raw const message);
            let _ = DispatchMessageW(&raw const message);
        }
    }
}

/// A hidden top-level window that hears display and scaling changes, which
/// Windows only sends to top-level windows.
fn display_listener() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance.into(),
            lpszClassName: w!("NimbleWindowWatch"),
            ..Default::default()
        };
        RegisterClassW(&raw const class);
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("NimbleWindowWatch"),
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        );
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(message, WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE) {
        crate::manager::window_settled();
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if super::win32::wakes(
        event,
        object == OBJID_WINDOW.0,
        child == CHILDID_SELF as i32,
    ) && !window.is_invalid()
    {
        crate::manager::window_settled();
    }
}
