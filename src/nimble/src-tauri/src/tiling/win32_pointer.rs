//! Catches a move-key drag on Windows with a low-level mouse hook. The hook
//! swallows the presses, so the app under the pointer sees no click and
//! opens no context menu, and hands them to a worker thread that moves the
//! window, as the hook must answer quickly. The same hook runs wheel and
//! button bindings while a modifier is held.

use std::{
    cell::{Cell, RefCell},
    sync::{
        Once, OnceLock,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::Instant,
};

use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
            KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU,
            VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GA_ROOT, GetAncestor, GetMessageW, GetSystemMetrics,
            GetWindowThreadProcessId, HC_ACTION, IsZoomed, KBDLLHOOKSTRUCT, LLKHF_UP,
            LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, PostThreadMessageW, SM_SWAPBUTTON,
            SW_SHOWMAXIMIZED, SW_SHOWNOACTIVATE, SetWindowsHookExW, ShowWindowAsync,
            WH_KEYBOARD_LL, WH_MOUSE_LL, WHEEL_DELTA, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
            WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP, WindowFromPoint,
        },
    },
};

use super::{
    TilingConfig, WindowHandle,
    drag::Windows,
    gestures::Trigger,
    pointer::{self, Bindings, Button, Coalesced, Events, Gesture, Live, ModifierDrag, Surface},
    tree::Rect,
    win32,
    win32_desktop::{
        Post, SizeLimits, arranged, hwnd, id_of, move_outer, outer_frame, outer_limits, show,
        visible_frame,
    },
    zones::Modifiers,
};
use crate::{runtime::action::Platform, win32_handle::renew_hook};

/// An unassigned key, tapped while `Alt` or the Windows key is held, so
/// letting go of it opens no menu bar or Start menu.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

enum Event {
    Press(Gesture, (i32, i32), Box<TilingConfig>),
    Motion((i32, i32)),
    Escape,
    Release,
    /// A binding ran with `Alt` or the Windows key held.
    Mask,
}

impl Coalesced for Event {
    fn motion(&self) -> bool {
        matches!(self, Self::Motion(_))
    }
}

static EVENTS: OnceLock<mpsc::Sender<Event>> = OnceLock::new();

thread_local! {
    static PRESSED: Cell<Option<Button>> = const { Cell::new(None) };
    static BINDINGS: RefCell<Bindings> = RefCell::new(Bindings::default());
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

#[derive(Default)]
struct Win32 {
    maximised_over: Cell<Option<Rect>>,
}

fn visible_limit(
    window: &WindowHandle,
    limit: impl FnOnce(SizeLimits) -> (i32, i32),
) -> Option<(i32, i32)> {
    let window = hwnd(*window.native()?);
    Some(win32::visible_size(
        limit(outer_limits(window)?),
        outer_frame(window)?,
        visible_frame(window)?,
    ))
}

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
    fn smallest(&self, window: &WindowHandle) -> Option<(i32, i32)> {
        visible_limit(window, |limits| limits.smallest)
    }
    fn largest(&self, window: &WindowHandle) -> Option<(i32, i32)> {
        visible_limit(window, |limits| limits.largest)
    }
    fn loosen(&self, window: &WindowHandle, gesture: Gesture, at: (i32, i32)) -> Option<Rect> {
        let window = hwnd(*window.native()?);
        if !arranged(window) {
            return None;
        }
        let held = visible_frame(window)?;
        let maximised = unsafe { IsZoomed(window) }.as_bool();
        show(window, SW_SHOWNOACTIVATE);
        let normal = visible_frame(window)?;
        self.maximised_over.set(maximised.then_some(normal));
        Some(match gesture {
            Gesture::Move => win32::picked_out(held, normal, at),
            Gesture::Resize => held,
        })
    }
    fn tighten(&self, window: &WindowHandle, held: Rect) {
        let normal = self.maximised_over.take();
        self.set_frame(window, normal.unwrap_or(held));
        if normal.is_some()
            && let Some(&id) = window.native()
        {
            let _ = unsafe { ShowWindowAsync(hwnd(id), SW_SHOWMAXIMIZED) };
        }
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

static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
const RENEW: u32 = WM_APP;

pub(super) fn renew() {
    let thread = HOOK_THREAD.load(Ordering::Acquire);
    if thread != 0 {
        let _ = unsafe { PostThreadMessageW(thread, RENEW, WPARAM(0), LPARAM(0)) };
    }
}

fn hook() {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(None)
            .ok()
            .map(|module| HINSTANCE(module.0));
        let watch_mouse = || SetWindowsHookExW(WH_MOUSE_LL, Some(callback), module, 0);
        let watch_keys = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0);
        let Ok(mut mouse) = watch_mouse() else {
            eprintln!("Nimble could not watch the mouse for the move key.");
            return;
        };
        // `Esc` during a drag; without it the drag still works, uncancelled.
        let mut keys = watch_keys().ok();
        let mut msg = MSG::default();
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::Release);
        while GetMessageW(&raw mut msg, None, 0, 0).0 > 0 {
            if msg.message == RENEW {
                renew_hook(&mut mouse, watch_mouse);
                if let Some(keys) = keys.as_mut() {
                    renew_hook(keys, watch_keys);
                }
            } else {
                DispatchMessageW(&raw const msg);
            }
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

/// Runs a wheel or button binding; whether the hook swallows the message.
fn bound(message: u32, data: u32, events: &mpsc::Sender<Event>) -> bool {
    let high = (data >> 16) as u16;
    let delta = high as i16;
    // A precise touchpad or a free-spinning wheel sends part of a notch.
    let smooth = i32::from(delta) % WHEEL_DELTA as i32 != 0;
    let notch = f64::from(WHEEL_DELTA);
    let delta = f64::from(delta);
    let runner = Live(Platform::Windows);
    let swallowed = BINDINGS.with_borrow_mut(|bindings| match message {
        WM_MOUSEWHEEL => bindings.wheel(
            &runner,
            held(),
            true,
            -delta / notch,
            smooth,
            Instant::now(),
        ),
        WM_MOUSEHWHEEL => bindings.wheel(
            &runner,
            held(),
            false,
            delta / notch,
            smooth,
            Instant::now(),
        ),
        WM_MBUTTONDOWN | WM_MBUTTONUP => bindings.button(
            &runner,
            held(),
            Trigger::MiddleClick,
            message == WM_MBUTTONDOWN,
        ),
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            let trigger = match high {
                1 => Trigger::Button4,
                2 => Trigger::Button5,
                _ => return false,
            };
            bindings.button(&runner, held(), trigger, message == WM_XBUTTONDOWN)
        }
        _ => false,
    });
    if swallowed {
        let keys = held();
        if keys.alt || keys.command {
            let _ = events.send(Event::Mask);
        }
    }
    swallowed
}

/// Whether the hook swallows the message.
fn handle(message: u32, data: u32, at: (i32, i32)) -> bool {
    let Some(events) = EVENTS.get() else {
        return false;
    };
    if matches!(
        message,
        WM_MOUSEWHEEL
            | WM_MOUSEHWHEEL
            | WM_MBUTTONDOWN
            | WM_MBUTTONUP
            | WM_XBUTTONDOWN
            | WM_XBUTTONUP
    ) {
        return bound(message, data, events);
    }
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
            // Most clicks hold no key, so they skip reading the settings.
            let keys = held();
            if keys == Modifiers::default() {
                return false;
            }
            let Some(config) = crate::manager::tiling_config() else {
                return false;
            };
            let Some(gesture) = config.pointer.gesture(Platform::Windows, button, keys) else {
                return false;
            };
            if window_at(at).is_none() {
                return false;
            }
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

/// Swallows `Esc` while a drag is held, so it cancels the drag and reaches
/// no app, however briefly it is tapped and wherever the pointer stands.
unsafe extern "system" fn keyboard(action: i32, message: WPARAM, details: LPARAM) -> LRESULT {
    if action == HC_ACTION as i32 && PRESSED.get().is_some() {
        let event = unsafe { *(details.0 as *const KBDLLHOOKSTRUCT) };
        if event.vkCode == u32::from(VK_ESCAPE.0) {
            if !event.flags.contains(LLKHF_UP)
                && let Some(events) = EVENTS.get()
            {
                let _ = events.send(Event::Escape);
            }
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, action, message, details) }
}

unsafe extern "system" fn callback(action: i32, message: WPARAM, details: LPARAM) -> LRESULT {
    if action == HC_ACTION as i32 {
        let event = unsafe { *(details.0 as *const MSLLHOOKSTRUCT) };
        if (cfg!(feature = "simulated-keys") || event.flags & LLMHF_INJECTED == 0)
            && handle(message.0 as u32, event.mouseData, (event.pt.x, event.pt.y))
        {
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
    if window.is_invalid() {
        return None;
    }
    // Nimble's own windows, such as the Workspace bar and the drop preview.
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    if process == std::process::id() {
        return None;
    }
    let class = crate::win32_window::class_name(window);
    (!win32::part_of_shell(&class)).then_some(window)
}

fn follow(mut events: Events<Event>) {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut drag = ModifierDrag::default();
    let surface = Win32::default();
    let mut config = TilingConfig::default();
    while let Some(event) = events.next() {
        let keys = held();
        match event {
            Event::Press(gesture, at, settings) => {
                config = *settings;
                if keys.alt || keys.command {
                    tap_mask_key();
                }
                drag.cancel(&Windows, &surface);
                if let Some(window) = window_at(at) {
                    drag.press(&surface, gesture, WindowHandle::new(id_of(window)), at);
                }
                pointer::set_dragging(drag.active());
                crate::highlight::carried(drag.moving());
            }
            Event::Motion(at) => drag.motion(&Windows, &surface, at, || {
                config.modifier_drag_keys(Platform::Windows, keys)
            }),
            Event::Escape => {
                drag.escape(&Windows, &surface, || {
                    config.modifier_drag_keys(Platform::Windows, keys)
                });
                crate::highlight::carried(drag.moving());
            }
            Event::Mask => tap_mask_key(),
            Event::Release => {
                if keys.alt || keys.command {
                    tap_mask_key();
                }
                drag.release(&Windows, &surface, || {
                    config.modifier_drag_keys(Platform::Windows, keys)
                });
                pointer::set_dragging(drag.active());
                crate::highlight::carried(drag.moving());
            }
        }
    }
}
