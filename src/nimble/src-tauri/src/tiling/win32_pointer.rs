//! Catches a move-key drag on Windows with a low-level mouse hook. The hook
//! swallows the presses, so the app under the pointer sees no click and
//! opens no context menu, and hands them to a worker thread that moves the
//! window, as the hook must answer quickly.

use std::{
    cell::Cell,
    sync::{Once, OnceLock, mpsc},
};

use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
            KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU,
            VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GA_ROOT, GetAncestor, GetMessageW, GetSystemMetrics,
            HC_ACTION, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, SM_SWAPBUTTON, SetWindowsHookExW,
            WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
            WindowFromPoint,
        },
    },
};

use super::{
    TilingConfig, WindowHandle,
    drag::Windows,
    pointer::{self, Button, Coalesced, Events, Gesture, ModifierDrag, Surface},
    tree::Rect,
    win32,
    win32_desktop::{Post, hwnd, id_of, move_outer, outer_frame, visible_frame},
    zones::Modifiers,
};
use crate::runtime::action::Platform;

/// An unassigned key, tapped while `Alt` or the Windows key is held, so
/// letting go of it opens no menu bar or Start menu.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

enum Event {
    Press(Gesture, (i32, i32), Box<TilingConfig>),
    Motion((i32, i32)),
    Release,
}

impl Coalesced for Event {
    fn motion(&self) -> bool {
        matches!(self, Self::Motion(_))
    }
}

static EVENTS: OnceLock<mpsc::Sender<Event>> = OnceLock::new();

thread_local! {
    static PRESSED: Cell<Option<Button>> = const { Cell::new(None) };
}

fn down(key: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
    state < 0
}

fn held() -> Modifiers {
    Modifiers {
        shift: down(VK_SHIFT),
        control: down(VK_CONTROL),
        alt: down(VK_MENU),
        command: down(VK_LWIN) || down(VK_RWIN),
    }
}

struct Win32;

impl Surface for Win32 {
    fn frame(&self, window: &WindowHandle) -> Option<Rect> {
        visible_frame(hwnd(*window.native()?))
    }
    fn set_frame(&self, window: &WindowHandle, frame: Rect) {
        let Some(&id) = window.native() else {
            return;
        };
        let window = hwnd(id);
        if let (Some(outer), Some(visible)) = (outer_frame(window), visible_frame(window)) {
            move_outer(
                window,
                win32::outer_for(frame, outer, visible),
                Post::Queued,
            );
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
        let _ = EVENTS.set(sender);
        let _ = std::thread::Builder::new()
            .name("nimble-move-key".into())
            .spawn(move || follow(Events::new(receiver)));
        let _ = std::thread::Builder::new()
            .name("nimble-move-key-hook".into())
            .spawn(hook);
    });
}

fn hook() {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(None)
            .ok()
            .map(|module| HINSTANCE(module.0));
        if SetWindowsHookExW(WH_MOUSE_LL, Some(callback), module, 0).is_err() {
            eprintln!("Nimble could not watch the mouse for the move key.");
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&raw mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&raw const msg);
        }
    }
}

fn button(message: u32) -> Option<(Button, bool)> {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (left, pressed) = match message {
        WM_LBUTTONDOWN => (true, true),
        WM_LBUTTONUP => (true, false),
        WM_RBUTTONDOWN => (false, true),
        WM_RBUTTONUP => (false, false),
        _ => return None,
    };
    let primary = left != swapped;
    Some((
        if primary {
            Button::Primary
        } else {
            Button::Secondary
        },
        pressed,
    ))
}

/// Whether the hook swallows the message.
fn handle(message: u32, at: (i32, i32)) -> bool {
    let Some(events) = EVENTS.get() else {
        return false;
    };
    let pressed = PRESSED.get();
    if message == WM_MOUSEMOVE {
        if pressed.is_some() {
            let _ = events.send(Event::Motion(at));
        }
        // Swallowing a move would hold the pointer still.
        return false;
    }
    let Some((button, pressing)) = button(message) else {
        return false;
    };
    match (pressed, pressing) {
        (None, true) => {
            let Some(config) = crate::manager::tiling_config() else {
                return false;
            };
            let Some(gesture) = config.pointer.gesture(Platform::Windows, button, held()) else {
                return false;
            };
            PRESSED.set(Some(button));
            let _ = events.send(Event::Press(gesture, at, Box::new(config)));
            true
        }
        (Some(_), true) => true,
        (Some(first), false) if first == button => {
            PRESSED.set(None);
            let _ = events.send(Event::Release);
            true
        }
        _ => false,
    }
}

unsafe extern "system" fn callback(action: i32, message: WPARAM, details: LPARAM) -> LRESULT {
    if action == HC_ACTION as i32 {
        let event = unsafe { *(details.0 as *const MSLLHOOKSTRUCT) };
        if event.flags & LLMHF_INJECTED == 0 && handle(message.0 as u32, (event.pt.x, event.pt.y)) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, action, message, details) }
}

fn tap_mask_key() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: MASK_KEY,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

fn window_at((x, y): (i32, i32)) -> Option<HWND> {
    let hit = unsafe { WindowFromPoint(POINT { x, y }) };
    if hit.is_invalid() {
        return None;
    }
    let window = unsafe { GetAncestor(hit, GA_ROOT) };
    let class = crate::win32_window::class_name(window);
    (!window.is_invalid() && !win32::part_of_shell(&class)).then_some(window)
}

fn follow(mut events: Events<Event>) {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut drag = ModifierDrag::default();
    let mut config = TilingConfig::default();
    while let Some(event) = events.next() {
        let keys = held();
        match event {
            Event::Press(gesture, at, settings) => {
                config = *settings;
                if keys.alt || keys.command {
                    tap_mask_key();
                }
                drag.cancel(&Windows, &Win32);
                if let Some(window) = window_at(at) {
                    drag.press(&Win32, gesture, WindowHandle::new(id_of(window)), at);
                }
                pointer::set_dragging(drag.active());
            }
            Event::Motion(at) => {
                let translate = || config.modifier_drag_keys(Platform::Windows, keys);
                if down(VK_ESCAPE) {
                    drag.escape(&Windows, &Win32, translate);
                }
                drag.motion(&Windows, &Win32, at, translate);
            }
            Event::Release => {
                if keys.alt || keys.command {
                    tap_mask_key();
                }
                drag.release(&Windows, &Win32, || {
                    config.modifier_drag_keys(Platform::Windows, keys)
                });
                pointer::set_dragging(drag.active());
            }
        }
    }
}
