use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri_plugin_global_shortcut::Code;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    SendInput, ToUnicodeEx, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_ESCAPE, VK_LBUTTON,
    VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MBUTTON, VK_MENU, VK_NUMLOCK, VK_RBUTTON,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SCROLL, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DestroyWindow, DispatchMessageW, EVENT_SYSTEM_FOREGROUND,
    GA_ROOT, GetAncestor, GetClientRect, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, HC_ACTION, KBDLLHOOKSTRUCT, KBDLLHOOKSTRUCT_FLAGS, KillTimer,
    LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP, MSG, MSLLHOOKSTRUCT, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_POWERBROADCAST,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WM_WTSSESSION_CHANGE, WM_XBUTTONDOWN, WM_XBUTTONUP,
    WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT,
    WTS_SESSION_LOCK, WTS_SESSION_LOGOFF, WTS_SESSION_UNLOCK, WindowFromPoint,
};
use windows::core::w;

use crate::win32_handle::renew_hook;

use super::super::hyper::HyperKey;
use super::desktop::{Capture, Menu, MenuInput};
use super::typing::Held;
use super::{
    Decision, Driver, HyperGate, HyperResponse, HyperTap, InputGate, KeyEvent, KeyKind, NativeInput,
};

pub(crate) const REPLAY_TAG: usize = 0x4749_4d42;
const ALTGR_CONTROL_SCAN: u32 = 0x021d;

struct Hook {
    driver: Driver,
    held: Held<Waiting>,
    gate: InputGate,
    hyper: Hyper,
    generation: u64,
    menu_changes: u64,
    deferred: Option<KBDLLHOOKSTRUCT>,
    altgr_control_swallowed: bool,
    frontless: Frontless,
    unheard: Unheard,
    renew: bool,
    menu_keys: HashMap<u32, KBDLLHOOKSTRUCT>,
    menu_clicks: HashMap<(u32, u32), u64>,
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

pub(super) fn start(driver: Driver) {
    std::thread::spawn(move || {
        if let Err(error) = run(&driver) {
            driver.capability(
                false,
                Some(format!(
                    "Windows could not start native key capture. {error}"
                )),
            );
        }
    });
}

pub(super) fn capture_menu<R: tauri::Runtime>(
    input: &NativeInput,
    overlay: &tauri::WebviewWindow<R>,
) -> Option<u64> {
    if !input.windows_applied.menu_ready.load(Ordering::Acquire) {
        return None;
    }
    #[cfg(feature = "desktop-tests")]
    if input
        .windows_applied
        .simulated_unavailable
        .load(Ordering::Acquire)
    {
        return None;
    }
    let window = overlay.hwnd().ok()?.0 as usize;
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_invalid() || foreground.0 as usize == window || !supports_capture(foreground)?
    {
        return None;
    }
    let foreground = foreground.0 as usize;
    (window != 0).then(|| {
        input
            .desktop_menu
            .open(window, Capture::Active { foreground })
    })
}

fn supports_capture(window: HWND) -> Option<bool> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == std::process::id() {
            return Some(true);
        }
        let process = crate::win32_handle::open_process(pid)?;
        let elevated = process_elevated(process.0);
        drop(process);
        Some(!elevated? || process_elevated(GetCurrentProcess())?)
    }
}

fn process_elevated(process: HANDLE) -> Option<bool> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let mut elevation = TOKEN_ELEVATION::default();
        let mut length = 0;
        let result = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        let _ = CloseHandle(token);
        result.ok()?;
        Some(elevation.TokenIsElevated != 0)
    }
}

fn run(driver: &Driver) -> windows::core::Result<()> {
    HOOK.with_borrow_mut(|slot| *slot = Some(Hook::new(driver.clone())));
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(None)?;
        // This can be slow at startup. Windows skips a hook whose thread is busy, so
        // keys pressed meanwhile would miss Nimble.
        let session_window = SessionWindow::new(HINSTANCE(module.0));
        let instance = Some(HINSTANCE(module.0));
        let hook_keys = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), instance, 0);
        let hook_mouse = || SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_callback), instance, 0);
        let mut hook = hook_keys()?;
        let timer = SetTimer(None, 0, 8, None);
        if timer == 0 {
            let error = windows::core::Error::from_thread();
            let _ = UnhookWindowsHookEx(hook);
            return Err(error);
        }
        let foreground = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        crate::workspace::remember_windows_foreground(GetForegroundWindow());
        let mut mouse = hook_mouse().ok();
        #[cfg(feature = "desktop-tests")]
        driver.input.windows_applied.session_window.store(
            session_window
                .as_ref()
                .map_or(0, |window| window.0.0 as usize),
            Ordering::Release,
        );
        driver.input.windows_applied.menu_ready.store(
            mouse.is_some() && session_window.is_some(),
            Ordering::Release,
        );
        driver.capability(true, None);
        let mut msg = MSG::default();
        let result = loop {
            let status = GetMessageW(&mut msg, None, 0, 0).0;
            if status <= 0 {
                break if status == 0 {
                    Ok(())
                } else {
                    Err(windows::core::Error::from_thread())
                };
            }
            if msg.message == WM_TIMER {
                let (version, releases) =
                    HOOK.with_borrow_mut(|slot| slot.as_mut().map(Hook::tick).unwrap_or_default());
                release_chords(&releases);
                let_go_of_held();
                if HOOK.with_borrow_mut(|slot| {
                    slot.as_mut()
                        .is_some_and(|hook| std::mem::take(&mut hook.renew))
                }) {
                    renew_hook(&mut hook, hook_keys);
                    if let Some(mouse) = mouse.as_mut() {
                        renew_hook(mouse, hook_mouse);
                    }
                }
                let applied = &driver.input.windows_applied;
                *super::lock(&applied.version) = version;
                applied.changed.notify_all();
            } else {
                DispatchMessageW(&msg);
            }
        };
        driver
            .input
            .windows_applied
            .menu_ready
            .store(false, Ordering::Release);
        if let Some(menu) = driver.input.desktop_menu.current() {
            driver.close_menu(menu.id);
        }
        drop(session_window);
        if let Some(mouse) = mouse {
            let _ = UnhookWindowsHookEx(mouse);
        }
        let (waited, releases) = HOOK.with_borrow_mut(|slot| {
            slot.take()
                .map(|mut hook| (hook.held.all(), hook.hyper.cancel()))
                .unwrap_or_default()
        });
        send(&waited.iter().map(|key| key.input).collect::<Vec<_>>());
        release_chords(&releases);
        if !foreground.is_invalid() {
            let _ = UnhookWinEvent(foreground);
        }
        let _ = KillTimer(None, timer);
        let _ = UnhookWindowsHookEx(hook);
        if result.is_ok() {
            driver.capability(false, None);
        }
        result
    }
}

unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    crate::workspace::remember_windows_foreground(window);
}

struct SessionWindow(HWND);

impl SessionWindow {
    fn new(module: HINSTANCE) -> Option<Self> {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module),
                None,
            )
        }
        .ok()?;
        unsafe {
            if SetWindowSubclass(window, Some(session_notification), 1, 0).as_bool()
                && WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION).is_ok()
            {
                Some(Self(window))
            } else {
                let _ = DestroyWindow(window);
                None
            }
        }
    }
}

impl Drop for SessionWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = WTSUnRegisterSessionNotification(self.0);
            let _ = DestroyWindow(self.0);
        }
    }
}

fn hooks_may_have_gone(message: u32, parameter: u32) -> bool {
    match message {
        WM_POWERBROADCAST => matches!(parameter, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND),
        WM_WTSSESSION_CHANGE => matches!(
            parameter,
            WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT
        ),
        _ => false,
    }
}

unsafe extern "system" fn session_notification(
    window: HWND,
    message: u32,
    parameter: WPARAM,
    details: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if matches!(message, WM_POWERBROADCAST | WM_WTSSESSION_CHANGE) {
        HOOK.with_borrow_mut(|slot| {
            if let Some(hook) = slot.as_mut() {
                hook.session_changed(message, parameter.0 as u32);
            }
        });
    }
    unsafe { DefSubclassProc(window, message, parameter, details) }
}

#[cfg(feature = "desktop-tests")]
pub(super) fn simulate_capture_unavailable(input: &NativeInput) {
    input
        .windows_applied
        .simulated_unavailable
        .store(true, Ordering::Release);
}

#[cfg(feature = "desktop-tests")]
pub(super) fn simulate_session_change(input: &NativeInput, locked: bool) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
    let window = input.windows_applied.session_window.load(Ordering::Acquire);
    if window == 0 {
        return Err("Windows session notifications were not registered.".into());
    }
    unsafe {
        PostMessageW(
            Some(HWND(window as *mut _)),
            WM_WTSSESSION_CHANGE,
            WPARAM(if locked {
                WTS_SESSION_LOCK
            } else {
                WTS_SESSION_UNLOCK
            } as usize),
            LPARAM(0),
        )
    }
    .map_err(|error| error.to_string())
}

fn code(key: u32) -> Option<Code> {
    Some(match key {
        0x09 => Code::Tab,
        0x13 => Code::Pause,
        0x14 => Code::CapsLock,
        0x20 => Code::Space,
        0x2d => Code::Insert,
        0x5c => Code::MetaRight,
        0x5d => Code::ContextMenu,
        0x91 => Code::ScrollLock,
        0xa3 => Code::ControlRight,
        0xa5 => Code::AltRight,
        0x70 => Code::F1,
        0x71 => Code::F2,
        0x72 => Code::F3,
        0x73 => Code::F4,
        0x74 => Code::F5,
        0x75 => Code::F6,
        0x76 => Code::F7,
        0x77 => Code::F8,
        0x78 => Code::F9,
        0x79 => Code::F10,
        0x7a => Code::F11,
        0x7b => Code::F12,
        0x7c => Code::F13,
        0x7d => Code::F14,
        0x7e => Code::F15,
        0x7f => Code::F16,
        0x80 => Code::F17,
        0x81 => Code::F18,
        0x82 => Code::F19,
        0x83 => Code::F20,
        0x84 => Code::F21,
        0x85 => Code::F22,
        0x86 => Code::F23,
        0x87 => Code::F24,
        _ => return None,
    })
}

fn kind(vk: u32) -> KeyKind {
    match vk {
        0xa0 | 0xa1 => KeyKind::Shift,
        0xa2..=0xa5 | 0x5b | 0x5c => KeyKind::Modifier,
        _ => KeyKind::Key,
    }
}

fn modified() -> bool {
    let modifiers = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN];
    let buttons = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2];
    modifiers
        .into_iter()
        .chain(buttons)
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

fn typed_char(buffer: &[u16], count: i32) -> Option<char> {
    let units = buffer.get(..count.unsigned_abs() as usize)?;
    let mut chars = char::decode_utf16(units.iter().copied());
    match (chars.next(), chars.next()) {
        (Some(Ok(c)), None) if !c.is_control() => Some(c),
        _ => None,
    }
}

fn menu_key_state(
    vk: u32,
    mut is_down: impl FnMut(VIRTUAL_KEY) -> bool,
    mut is_toggled: impl FnMut(VIRTUAL_KEY) -> bool,
) -> Option<[u8; 256]> {
    let mut state = [0_u8; 256];
    for key in [
        VK_SHIFT,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_CONTROL,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_MENU,
        VK_LMENU,
        VK_RMENU,
    ] {
        if is_down(key) {
            state[usize::from(key.0)] = 0x80;
        }
    }
    for key in [VK_NUMLOCK, VK_SCROLL] {
        state[usize::from(key.0)] = u8::from(is_toggled(key));
    }
    *state.get_mut(usize::try_from(vk).ok()?)? |= 0x80;
    Some(state)
}

fn typed(event: KBDLLHOOKSTRUCT) -> Option<char> {
    typed_with(
        event,
        |key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0,
    )
    .map(|(typed, _)| typed)
}

fn typed_with(
    event: KBDLLHOOKSTRUCT,
    is_down: impl FnMut(VIRTUAL_KEY) -> bool,
) -> Option<(char, bool)> {
    let mut buffer = [0_u16; 8];
    let count = unsafe {
        let state = menu_key_state(event.vkCode, is_down, |key| {
            GetKeyState(i32::from(key.0)) & 1 != 0
        })?;
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let layout = GetKeyboardLayout(thread);
        ToUnicodeEx(
            event.vkCode,
            event.scanCode,
            &state,
            &mut buffer,
            4,
            Some(layout),
        )
    };
    typed_char(&buffer, count).map(|typed| (typed, count < 0))
}

fn latin_letter(vk: u32) -> Option<char> {
    char::from_u32(vk).filter(char::is_ascii_uppercase)
}

fn menu_key(
    event: KBDLLHOOKSTRUCT,
    mut is_down: impl FnMut(VIRTUAL_KEY) -> bool,
) -> Option<(String, bool)> {
    let extended = event.flags.contains(LLKHF_EXTENDED);
    let key = match event.vkCode {
        0x08 => "Backspace",
        0x09 if is_down(VK_SHIFT) => "Shift+Tab",
        0x09 => "Tab",
        0x0d if extended => "NumpadEnter",
        0x0d => "Enter",
        0x1b => "Escape",
        0x20 => "Space",
        0x21 if extended => "PageUp",
        0x22 if extended => "PageDown",
        0x23 if extended => "End",
        0x24 if extended => "Home",
        0x25 if extended => "ArrowLeft",
        0x26 if extended => "ArrowUp",
        0x27 if extended => "ArrowRight",
        0x28 if extended => "ArrowDown",
        0x2d if extended => "Insert",
        0x2e if extended => "Delete",
        0x60..=0x69 => return Some((format!("Numpad{}", event.vkCode - 0x60), false)),
        0x6a => "NumpadMultiply",
        0x6b => "NumpadAdd",
        0x6d => "NumpadSubtract",
        0x6e => "NumpadDecimal",
        0x6f => "NumpadDivide",
        0x70..=0x87 => return Some((format!("F{}", event.vkCode - 0x6f), false)),
        0x92 => "NumpadEqual",
        0x21 => "Numpad9",
        0x22 => "Numpad3",
        0x23 => "Numpad1",
        0x24 => "Numpad7",
        0x25 => "Numpad4",
        0x26 => "Numpad8",
        0x27 => "Numpad6",
        0x28 => "Numpad2",
        0x0c => "Numpad5",
        0x2d => "Numpad0",
        0x2e => "NumpadDecimal",
        _ => {
            return typed_with(event, is_down).map(|(key, accent)| (key.to_string(), accent));
        }
    };
    Some((key.into(), false))
}

fn key_is_down(encoded: u32) -> bool {
    let vk = (encoded & 0xff) as i32;
    unsafe { GetAsyncKeyState(vk) < 0 }
}

fn input(event: KBDLLHOOKSTRUCT) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS::default();
    if event.flags.contains(LLKHF_EXTENDED) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if event.flags.contains(LLKHF_UP) {
        flags |= KEYEVENTF_KEYUP;
    }
    let by_scan = event.scanCode != 0 && event.vkCode != 0x13;
    if by_scan {
        flags |= KEYEVENTF_SCANCODE;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(if by_scan { 0 } else { event.vkCode as u16 }),
                wScan: if by_scan { event.scanCode as u16 } else { 0 },
                dwFlags: flags,
                time: 0,
                dwExtraInfo: REPLAY_TAG,
            },
        },
    }
}

fn hyper_key(key: HyperKey) -> VIRTUAL_KEY {
    match key {
        HyperKey::CapsLock => VK_CAPITAL,
        HyperKey::RightCommand => VK_RWIN,
        HyperKey::RightOption => VK_RMENU,
        HyperKey::RightControl => VK_RCONTROL,
        HyperKey::RightShift => VK_RSHIFT,
        HyperKey::LeftCommand => VK_LWIN,
        HyperKey::LeftOption => VK_LMENU,
        HyperKey::LeftControl => VK_LCONTROL,
        HyperKey::LeftShift => VK_LSHIFT,
    }
}

const MODIFIER_PAIRS: [(VIRTUAL_KEY, VIRTUAL_KEY); 4] = [
    (VK_LCONTROL, VK_RCONTROL),
    (VK_LMENU, VK_RMENU),
    (VK_LWIN, VK_RWIN),
    (VK_LSHIFT, VK_RSHIFT),
];

fn virtual_input(key: VIRTUAL_KEY, down: bool) -> INPUT {
    let mut flags = KBDLLHOOKSTRUCT_FLAGS::default();
    if matches!(key, VK_LWIN | VK_RWIN | VK_RCONTROL | VK_RMENU) {
        flags |= LLKHF_EXTENDED;
    }
    if !down {
        flags |= LLKHF_UP;
    }
    input(KBDLLHOOKSTRUCT {
        vkCode: u32::from(key.0),
        flags,
        ..KBDLLHOOKSTRUCT::default()
    })
}

fn encoded(event: KBDLLHOOKSTRUCT) -> u32 {
    (event.scanCode << 9) | (u32::from(event.flags.contains(LLKHF_EXTENDED)) << 8) | event.vkCode
}

fn released(mut event: KBDLLHOOKSTRUCT) -> INPUT {
    event.flags |= LLKHF_UP;
    input(event)
}

fn send(events: &[INPUT]) -> usize {
    if events.is_empty() {
        return 0;
    }
    unsafe { SendInput(events, size_of::<INPUT>() as i32) as usize }
}

fn as_pressed(event: KBDLLHOOKSTRUCT) -> INPUT {
    let mut again = input(KBDLLHOOKSTRUCT {
        scanCode: 0,
        ..event
    });
    again.Anonymous.ki.wScan = (event.scanCode & 0xff) as u16;
    again
}

#[derive(Clone, Copy)]
struct Waiting {
    input: INPUT,
    pressed: Option<u32>,
}

impl Waiting {
    fn key(event: KBDLLHOOKSTRUCT) -> Self {
        Self {
            input: as_pressed(event),
            pressed: (!event.flags.contains(LLKHF_UP)).then_some(event.vkCode),
        }
    }
}

fn pastes(
    event: KBDLLHOOKSTRUCT,
    held: &Held<Waiting>,
    is_down: impl Fn(VIRTUAL_KEY) -> bool,
) -> bool {
    let with = |keys: &[VIRTUAL_KEY]| {
        keys.iter()
            .any(|key| is_down(*key) || held.any(|key_held| key_held.pressed == Some(key.0.into())))
    };
    !event.flags.contains(LLKHF_UP)
        && match event.vkCode {
            0x56 => with(&[VK_LCONTROL, VK_RCONTROL, VK_LWIN, VK_RWIN]),
            0x2d => with(&[VK_LSHIFT, VK_RSHIFT]),
            _ => false,
        }
}

fn let_go_of_held() -> bool {
    let waited = HOOK.with_borrow_mut(|slot| {
        slot.as_mut()
            .map(|hook| hook.held.let_go(&hook.driver.input.typing, Instant::now()))
            .unwrap_or_default()
    });
    let waited: Vec<_> = waited.iter().map(|key| key.input).collect();
    send(&waited);
    !waited.is_empty()
}

fn has_to_wait(event: KBDLLHOOKSTRUCT) -> bool {
    HOOK.with_borrow_mut(|slot| slot.as_mut().is_some_and(|hook| hook.holds(event)))
}

fn send_to_the_app(events: &[INPUT]) -> usize {
    let held = HOOK.with_borrow_mut(|slot| {
        slot.as_mut().is_some_and(|hook| {
            let typing = &hook.driver.input.typing;
            let held = !events.is_empty() && hook.held.holds(typing, || false);
            if held {
                for &input in events {
                    let pressed = None;
                    hook.held.keep(typing, Waiting { input, pressed }, false);
                }
            }
            held
        })
    });
    if held { events.len() } else { send(events) }
}

fn modifier_keys(include_shift: bool, mut is_down: impl FnMut(u32) -> bool) -> Vec<VIRTUAL_KEY> {
    MODIFIER_PAIRS[..if include_shift { 4 } else { 3 }]
        .iter()
        .filter_map(|&(left, right)| {
            (!is_down(u32::from(left.0)) && !is_down(u32::from(right.0))).then_some(left)
        })
        .collect()
}

fn chord_inputs(event: KBDLLHOOKSTRUCT, modifiers: &[VIRTUAL_KEY]) -> Vec<INPUT> {
    let mut events: Vec<_> = modifiers
        .iter()
        .map(|key| virtual_input(*key, true))
        .collect();
    events.push(input(event));
    events.extend(modifiers.iter().rev().map(|key| virtual_input(*key, false)));
    events
}

fn send_chord(event: KBDLLHOOKSTRUCT, modifiers: &[VIRTUAL_KEY]) -> bool {
    let events = chord_inputs(event, modifiers);
    let sent = send_to_the_app(&events);
    if sent < events.len() {
        let pressed = sent.min(modifiers.len());
        let released = sent.saturating_sub(modifiers.len() + 1);
        let missing: Vec<_> = modifiers[..pressed]
            .iter()
            .rev()
            .skip(released)
            .map(|key| virtual_input(*key, false))
            .collect();
        send_to_the_app(&missing);
    }
    sent > modifiers.len()
}

#[derive(Default)]
struct Hyper {
    gate: HyperGate,
    source: Option<u32>,
    chords: Vec<KBDLLHOOKSTRUCT>,
    swallowed: HashSet<u32>,
}

impl Hyper {
    fn cancel(&mut self) -> Vec<KBDLLHOOKSTRUCT> {
        if let Some(source) = self.source.take() {
            self.swallowed.insert(source);
        }
        self.let_go_of_chords()
    }

    fn let_go_of_chords(&mut self) -> Vec<KBDLLHOOKSTRUCT> {
        let releases: Vec<_> = self.chords.drain(..).rev().collect();
        self.swallowed.extend(releases.iter().copied().map(encoded));
        releases
    }

    fn track_chord(&mut self, event: KBDLLHOOKSTRUCT) {
        let key = encoded(event);
        if !self.chords.iter().any(|press| encoded(*press) == key) {
            self.chords.push(event);
        }
    }
}

fn release_chords(releases: &[KBDLLHOOKSTRUCT]) {
    let events: Vec<_> = releases.iter().copied().map(released).collect();
    let sent = send_to_the_app(&events);
    if sent < releases.len() {
        HOOK.with_borrow_mut(|slot| {
            if let Some(hook) = slot.as_mut() {
                for &event in &releases[sent..] {
                    hook.hyper.swallowed.remove(&encoded(event));
                }
            }
        });
    }
}

const FRONTLESS: Duration = Duration::from_millis(400);

#[derive(Default)]
struct Frontless(Option<Instant>);

impl Frontless {
    fn lasts(&mut self, missing: bool, now: Instant) -> bool {
        if !missing {
            self.0 = None;
            return false;
        }
        now.duration_since(*self.0.get_or_insert(now)) >= FRONTLESS
    }
}

#[derive(Default)]
struct Unheard {
    front: usize,
    front_unheard: bool,
    unheard: bool,
}

impl Unheard {
    fn begins(
        &mut self,
        front: usize,
        frontless: bool,
        supports_capture: impl FnOnce() -> bool,
    ) -> bool {
        if self.front != front {
            self.front = front;
            self.front_unheard = front != 0 && !supports_capture();
        }
        let unheard = frontless || self.front_unheard;
        let before = std::mem::replace(&mut self.unheard, unheard);
        unheard && !before
    }
}

enum Output {
    Native(Decision, Option<KBDLLHOOKSTRUCT>),
    Consume(Vec<INPUT>),
    Chord {
        include_shift: bool,
        source: VIRTUAL_KEY,
    },
}

impl Hook {
    fn new(driver: Driver) -> Self {
        Self {
            driver,
            held: Held::default(),
            gate: InputGate::default(),
            hyper: Hyper::default(),
            generation: 0,
            menu_changes: 0,
            deferred: None,
            altgr_control_swallowed: false,
            frontless: Frontless::default(),
            unheard: Unheard::default(),
            renew: false,
            menu_keys: HashMap::new(),
            menu_clicks: HashMap::new(),
        }
    }

    fn sync(&mut self) -> (u64, Vec<KBDLLHOOKSTRUCT>) {
        let (version, generation, menu_changes) = {
            let rules = super::lock(&self.driver.input.rules);
            (rules.version, rules.hyper_generation(), rules.menu_changes)
        };
        let menu_changed = std::mem::replace(&mut self.menu_changes, menu_changes) != menu_changes;
        let releases = if generation != self.generation {
            self.generation = generation;
            self.hyper.gate.sync_cancel(generation);
            self.hyper.cancel()
        } else if menu_changed {
            self.hyper.let_go_of_chords()
        } else {
            Vec::new()
        };
        (version, releases)
    }

    fn tick(&mut self) -> (u64, Vec<KBDLLHOOKSTRUCT>) {
        let (version, mut releases) = self.sync();
        let front = unsafe { GetForegroundWindow() };
        let frontless = self.frontless.lasts(front.is_invalid(), Instant::now());
        let unheard = self.unheard.begins(front.0 as usize, frontless, || {
            supports_capture(front) == Some(true)
        });
        let hyper_held = self.hyper.source.is_some()
            || !self.hyper.chords.is_empty()
            || !self.hyper.swallowed.is_empty()
            || self.altgr_control_swallowed;
        if unheard || self.renew || (frontless && hyper_held) {
            releases.extend(self.forget_held());
        }
        self.active_menu();
        self.driver.tick(&mut self.gate);
        (version, releases)
    }

    fn session_changed(&mut self, message: u32, parameter: u32) {
        self.renew |= hooks_may_have_gone(message, parameter);
        if message == WM_WTSSESSION_CHANGE
            && matches!(
                parameter,
                WTS_SESSION_LOCK
                    | WTS_SESSION_LOGOFF
                    | WTS_CONSOLE_DISCONNECT
                    | WTS_REMOTE_DISCONNECT
            )
        {
            self.menu_keys.clear();
            self.menu_clicks.clear();
            if let Some(menu) = self.driver.input.desktop_menu.current() {
                self.driver.close_menu(menu.id);
            }
        }
    }

    fn forget_held(&mut self) -> Vec<KBDLLHOOKSTRUCT> {
        self.hyper.gate = HyperGate::default();
        let releases = self.hyper.cancel();
        self.hyper.swallowed.clear();
        self.altgr_control_swallowed = false;
        self.gate = InputGate::default();
        self.deferred = None;
        self.menu_keys.clear();
        self.menu_clicks.clear();
        releases
    }

    fn altgr_control(&mut self, down: bool, is_down: impl Fn(u32) -> bool) -> bool {
        if !down {
            return std::mem::take(&mut self.altgr_control_swallowed);
        }
        if !self.altgr_control_swallowed && !is_down(u32::from(VK_RMENU.0)) {
            let rules = super::lock(&self.driver.input.rules);
            self.altgr_control_swallowed = rules
                .hyper
                .is_some_and(|config| config.key == HyperKey::RightOption)
                || (!rules.paused
                    && !rules.menu_open
                    && rules.bindings.contains_key(&Code::AltRight));
        }
        self.altgr_control_swallowed
    }

    fn holds(&mut self, event: KBDLLHOOKSTRUCT) -> bool {
        let typing = &self.driver.input.typing;
        let is_down = |key: VIRTUAL_KEY| key_is_down(key.0.into());
        let held = self
            .held
            .holds(typing, || pastes(event, &Held::default(), is_down));
        if held {
            let pastes = pastes(event, &self.held, is_down);
            self.held.keep(typing, Waiting::key(event), pastes);
        }
        held
    }

    /// A key swallowed by a menu stays with it until released, even after the menu closes.
    fn menu_takes(&self, event: KBDLLHOOKSTRUCT) -> bool {
        event.dwExtraInfo != REPLAY_TAG
            && (self.driver.input.has_desktop_menu()
                || self.menu_keys.contains_key(&encoded(event)))
    }

    fn active_menu(&self) -> Option<Menu> {
        let menu = self.driver.input.desktop_menu.current()?;
        let Capture::Active { foreground } = menu.capture else {
            return None;
        };
        if (unsafe { GetForegroundWindow() }).0 as usize != foreground {
            self.driver.close_menu(menu.id);
            return None;
        }
        Some(menu)
    }

    fn pointer_used(&mut self, message: u32) -> Option<INPUT> {
        let uses = matches!(
            message,
            WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_XBUTTONDOWN
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
        );
        (uses && self.gate.pointer_used())
            .then(|| self.deferred.take())
            .flatten()
            .map(input)
    }

    fn mouse(&mut self, message: u32, details: MSLLHOOKSTRUCT) -> bool {
        let (button, down) = match message {
            WM_LBUTTONDOWN => (WM_LBUTTONDOWN, true),
            WM_LBUTTONUP => (WM_LBUTTONDOWN, false),
            WM_RBUTTONDOWN => (WM_RBUTTONDOWN, true),
            WM_RBUTTONUP => (WM_RBUTTONDOWN, false),
            WM_MBUTTONDOWN => (WM_MBUTTONDOWN, true),
            WM_MBUTTONUP => (WM_MBUTTONDOWN, false),
            WM_XBUTTONDOWN => (WM_XBUTTONDOWN, true),
            WM_XBUTTONUP => (WM_XBUTTONDOWN, false),
            _ => return false,
        };
        let button = (
            button,
            if button == WM_XBUTTONDOWN {
                details.mouseData >> 16
            } else {
                0
            },
        );
        let menu = self.active_menu();
        if !down {
            let Some(held) = self.menu_clicks.remove(&button) else {
                return false;
            };
            if let Some(menu) = menu.filter(|menu| menu.id == held && button.0 == WM_LBUTTONDOWN)
                && let Some((x, y)) = menu_point(menu, details.pt)
            {
                (self.driver.menu_input)(menu.id, MenuInput::Pointer { down: false, x, y });
            }
            return true;
        }
        if let Some(menu) = menu {
            if let Some((x, y)) = menu_point(menu, details.pt) {
                self.menu_clicks.insert(button, menu.id);
                if button.0 == WM_LBUTTONDOWN {
                    (self.driver.menu_input)(menu.id, MenuInput::Pointer { down: true, x, y });
                }
                return true;
            }
            self.driver.close_menu(menu.id);
        }
        false
    }

    fn menu_event(
        &mut self,
        event: KBDLLHOOKSTRUCT,
        pressed: impl Fn(u32) -> bool,
    ) -> Option<Output> {
        let key = encoded(event);
        let down = !event.flags.contains(LLKHF_UP);
        if !down && self.menu_keys.remove(&key).is_some() {
            return Some(Output::Consume(Vec::new()));
        }
        if down && self.menu_keys.contains_key(&key) {
            return Some(Output::Consume(Vec::new()));
        }
        let menu = self.active_menu()?;
        let leader = self.gate.holding.as_ref().map(|holding| holding.key);
        if self.gate.swallowed.contains(&key) || [self.hyper.source, leader].contains(&Some(key)) {
            return None;
        }
        if !down {
            return Some(Output::Native(Decision::Pass, None));
        }
        if pressed(key) {
            return Some(Output::Consume(Vec::new()));
        }
        let is_down = |key: VIRTUAL_KEY| {
            (unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
                || self.menu_keys.values().any(|event| {
                    event.vkCode == u32::from(key.0)
                        || matches!(
                            (key, event.vkCode),
                            (VK_SHIFT, 0xa0 | 0xa1)
                                | (VK_CONTROL, 0xa2 | 0xa3)
                                | (VK_MENU, 0xa4 | 0xa5)
                        )
                })
        };
        let alt_tab =
            event.vkCode == 0x09 && is_down(VK_MENU) && !(is_down(VK_RMENU) && is_down(VK_CONTROL));
        if alt_tab || matches!(event.vkCode, 0x5b | 0x5c) {
            self.driver.close_menu(menu.id);
            let mut modifiers = Vec::new();
            self.menu_keys.retain(|_, press| {
                if matches!(press.vkCode, 0xa0..=0xa5) {
                    modifiers.push(*press);
                    false
                } else {
                    true
                }
            });
            modifiers.sort_by_key(|press| press.time);
            if modifiers.is_empty() {
                return Some(Output::Native(Decision::Pass, None));
            }
            modifiers.push(event);
            return Some(Output::Consume(modifiers.into_iter().map(input).collect()));
        }
        if event.vkCode == u32::from(VK_ESCAPE.0) {
            self.driver.close_menu(menu.id);
        } else if let Some((text, accent)) = menu_key(event, is_down) {
            (self.driver.menu_input)(
                menu.id,
                MenuInput::Key {
                    key: text,
                    latin: latin_letter(event.vkCode),
                    accent,
                },
            );
        }
        self.menu_keys.insert(key, event);
        Some(Output::Consume(Vec::new()))
    }

    fn event(&mut self, event: KBDLLHOOKSTRUCT, is_down: impl Fn(u32) -> bool) -> Output {
        let down = !event.flags.contains(LLKHF_UP);
        let key = encoded(event);
        if self.hyper.swallowed.contains(&key) {
            if !down {
                self.hyper.swallowed.remove(&key);
            }
            return Output::Consume(Vec::new());
        }
        if let Some(result) = self.menu_event(event, &is_down) {
            return result;
        }
        if !down {
            self.hyper.chords.retain(|press| encoded(*press) != key);
        }
        if let Some(config) = self.driver.hyper_config() {
            let hyper_vk = hyper_key(config.key);
            let source = self.hyper.source == Some(key)
                || (down && event.vkCode == u32::from(hyper_vk.0) && !is_down(key));
            if source || self.hyper.source.is_some() {
                let (response, generation) = self.driver.hyper_event(
                    &mut self.hyper.gate,
                    source,
                    down,
                    self.hyper.source == Some(key),
                    Some(self.generation),
                );
                match response {
                    HyperResponse::Consume { tap } => {
                        self.hyper.source = down.then_some(key);
                        let mut replay = Vec::new();
                        if down
                            && self.gate.pending.take().is_some()
                            && let Some(press) = self.deferred.take()
                        {
                            replay.push(input(press));
                        }
                        match tap {
                            HyperTap::None => {}
                            HyperTap::OpenLeader(path) => self.driver.open(Some(path), generation),
                            HyperTap::SendEscape => {
                                replay.extend([
                                    virtual_input(VK_ESCAPE, true),
                                    virtual_input(VK_ESCAPE, false),
                                ]);
                            }
                            HyperTap::ToggleCapsLock => {
                                replay.extend([
                                    virtual_input(VK_CAPITAL, true),
                                    virtual_input(VK_CAPITAL, false),
                                ]);
                            }
                        }
                        return Output::Consume(replay);
                    }
                    HyperResponse::Chord { include_shift, .. }
                        if down
                            && !MODIFIER_PAIRS.iter().any(|&(left, right)| {
                                [left, right]
                                    .into_iter()
                                    .any(|key| u32::from(key.0) == event.vkCode)
                            }) =>
                    {
                        return Output::Chord {
                            include_shift,
                            source: hyper_vk,
                        };
                    }
                    HyperResponse::Chord { .. } => {
                        return Output::Native(Decision::Pass, None);
                    }
                    HyperResponse::Pass => {}
                }
            }
        }
        if down {
            self.gate.reconcile_down(is_down);
        }
        let text = (down && (self.gate.pending.is_some() || self.gate.holding.is_some()))
            .then(|| typed(event))
            .flatten();
        let pressed = code(event.vkCode).filter(|code| match code {
            Code::CapsLock => false,
            Code::Insert => event.flags.contains(LLKHF_EXTENDED),
            _ => true,
        });
        let (response, generation) = self.driver.event(
            &mut self.gate,
            KeyEvent {
                key,
                kind: kind(event.vkCode),
                code: pressed,
                down,
                repeat: false,
                injected: false,
                modified: down && pressed.is_some() && modified(),
                text,
                modified_text: None,
            },
        );
        self.driver.open(response.open, generation);
        let deferred = self
            .gate
            .update_deferred(response.decision, &mut self.deferred, || event);
        Output::Native(response.decision, deferred)
    }
}

fn menu_point(menu: Menu, mut point: POINT) -> Option<(f64, f64)> {
    let window = HWND(menu.window as *mut _);
    let mut client = RECT::default();
    unsafe {
        let hit = WindowFromPoint(point);
        if hit.is_invalid() || GetAncestor(hit, GA_ROOT) != window {
            return None;
        }
        GetClientRect(window, &mut client).ok()?;
        if !ScreenToClient(window, &mut point).as_bool() {
            return None;
        }
    }
    (point.x >= 0 && point.y >= 0 && point.x < client.right && point.y < client.bottom).then(|| {
        (
            f64::from(point.x) / f64::from(client.right),
            f64::from(point.y) / f64::from(client.bottom),
        )
    })
}

unsafe extern "system" fn mouse_callback(action: i32, message: WPARAM, details: LPARAM) -> LRESULT {
    if action == HC_ACTION as i32 {
        let event = unsafe { *(details.0 as *const MSLLHOOKSTRUCT) };
        let press = HOOK.with_borrow_mut(|slot| slot.as_mut()?.pointer_used(message.0 as u32));
        send_to_the_app(press.as_slice());
        if HOOK.with_borrow_mut(|slot| {
            slot.as_mut()
                .is_some_and(|hook| hook.mouse(message.0 as u32, event))
        }) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, action, message, details) }
}

fn accepts(event: &KBDLLHOOKSTRUCT) -> bool {
    event.dwExtraInfo != REPLAY_TAG
        && (cfg!(feature = "simulated-keys") || !event.flags.contains(LLKHF_INJECTED))
}

unsafe extern "system" fn callback(action: i32, message: WPARAM, details: LPARAM) -> LRESULT {
    if action == HC_ACTION as i32 {
        let event = unsafe { *(details.0 as *const KBDLLHOOKSTRUCT) };
        let down = !event.flags.contains(LLKHF_UP);
        let for_menu =
            HOOK.with_borrow(|slot| slot.as_ref().is_some_and(|hook| hook.menu_takes(event)));
        if !for_menu && event.dwExtraInfo != REPLAY_TAG && event.scanCode == ALTGR_CONTROL_SCAN {
            if HOOK.with_borrow_mut(|slot| {
                slot.as_mut()
                    .is_some_and(|hook| hook.altgr_control(down, key_is_down))
            }) {
                return LRESULT(1);
            }
            if !event.flags.contains(LLKHF_INJECTED) && has_to_wait(event) {
                return LRESULT(1);
            }
        } else if accepts(&event) || for_menu {
            let behind = let_go_of_held();
            let (_, releases) =
                HOOK.with_borrow_mut(|slot| slot.as_mut().map(Hook::sync).unwrap_or_default());
            release_chords(&releases);
            let output = HOOK
                .with_borrow_mut(|slot| slot.as_mut().map(|hook| hook.event(event, key_is_down)));
            match output {
                Some(Output::Consume(replay)) => {
                    send_to_the_app(&replay);
                    return LRESULT(1);
                }
                Some(Output::Chord {
                    include_shift,
                    source,
                }) => {
                    let modifiers = modifier_keys(include_shift, |key| {
                        key != u32::from(source.0) && key_is_down(key)
                    });
                    if send_chord(event, &modifiers) {
                        HOOK.with_borrow_mut(|slot| {
                            if let Some(hook) = slot.as_mut() {
                                hook.hyper.track_chord(event);
                            }
                        });
                        return LRESULT(1);
                    }
                }
                Some(Output::Native(Decision::Consume | Decision::Defer, _)) => return LRESULT(1),
                Some(Output::Native(Decision::Replay, Some(press)))
                    if send_to_the_app(&[input(press), input(event)]) == 2 =>
                {
                    return LRESULT(1);
                }
                _ if behind => {
                    if !has_to_wait(event) {
                        send(&[as_pressed(event)]);
                    }
                    return LRESULT(1);
                }
                _ if has_to_wait(event) => return LRESULT(1),
                _ => {}
            }
        }
    }
    unsafe { CallNextHookEx(None, action, message, details) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::leader::hyper::QuickPress;
    use crate::leader::input::typing::Typing;
    use crate::leader::input::{HyperRuntime, NativeInput};
    use crate::leader::lock;
    use crate::leader::model::{LeaderTrigger, TriggerMode};
    use std::sync::{Arc, mpsc};

    fn test_hook(
        hyper: Option<HyperRuntime>,
        triggers: &[LeaderTrigger],
    ) -> (Hook, mpsc::Receiver<Vec<String>>) {
        let input = NativeInput::default();
        input.configure(triggers);
        input.set_hyper(hyper);
        let (send, receive) = mpsc::channel();
        let mut hook = Hook::new(Driver {
            input,
            activate: Arc::new(move |path, _, _| {
                let _ = send.send(path);
            }),
            choose: Arc::new(|_, _, _| {}),
            notify: Arc::new(|| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
        });
        hook.sync();
        (hook, receive)
    }

    fn hyper_config(key: HyperKey, quick_press: QuickPress) -> Option<HyperRuntime> {
        Some(HyperRuntime {
            key,
            quick_press,
            include_shift: true,
            secure_input: false,
        })
    }

    fn key_press(key: VIRTUAL_KEY, scan_code: u32) -> KBDLLHOOKSTRUCT {
        KBDLLHOOKSTRUCT {
            vkCode: u32::from(key.0),
            scanCode: scan_code,
            ..KBDLLHOOKSTRUCT::default()
        }
    }

    fn key_release(mut event: KBDLLHOOKSTRUCT) -> KBDLLHOOKSTRUCT {
        event.flags |= LLKHF_UP;
        event
    }

    fn tap_trigger(path: &str, key: &str) -> LeaderTrigger {
        LeaderTrigger {
            path: vec![path.into()],
            key: key.into(),
            mode: TriggerMode::Tap,
            hold_ms: 0,
        }
    }

    fn assert_swallowed(output: Output) {
        assert!(matches!(output, Output::Consume(replay) if replay.is_empty()));
    }

    #[test]
    fn a_key_that_waited_reaches_the_app_as_the_key_that_was_pressed() {
        for (vk, scan, flags, sent_scan) in [
            (VK_RSHIFT, 0x36, LLKHF_EXTENDED | LLKHF_UP, 0x36),
            (VK_LCONTROL, ALTGR_CONTROL_SCAN, LLKHF_UP, 0x1d),
            (VIRTUAL_KEY(0x53), 0x1f, KBDLLHOOKSTRUCT_FLAGS(0), 0x1f),
        ] {
            let event = KBDLLHOOKSTRUCT {
                flags,
                ..key_press(vk, scan)
            };
            let sent = unsafe { Waiting::key(event).input.Anonymous.ki };
            assert_eq!((sent.wVk, sent.wScan), (vk, sent_scan));
            assert!(!sent.dwFlags.contains(KEYEVENTF_SCANCODE));
            assert_eq!(
                sent.dwFlags.contains(KEYEVENTF_KEYUP),
                flags.contains(LLKHF_UP)
            );
            assert_eq!(sent.dwExtraInfo, REPLAY_TAG);
        }
    }

    #[test]
    fn the_user_s_own_paste_is_told_from_other_keys() {
        const V: VIRTUAL_KEY = VIRTUAL_KEY(0x56);
        const INSERT: VIRTUAL_KEY = VIRTUAL_KEY(0x2d);
        for (key, modifier, expected) in [
            (V, VK_LCONTROL, true),
            (V, VK_RCONTROL, true),
            (V, VK_LWIN, true),
            (V, VK_LSHIFT, false),
            (INSERT, VK_LSHIFT, true),
            (INSERT, VK_LCONTROL, false),
            (VIRTUAL_KEY(0x43), VK_LCONTROL, false),
        ] {
            let press = key_press(key, 0);
            let typing = Typing::default();
            let none = Held::default();
            assert_eq!(pastes(press, &none, |down| down == modifier), expected);
            assert!(!pastes(press, &none, |_| false));
            assert!(!pastes(key_release(press), &none, |_| true));
            let mut held = Held::default();
            held.keep(&typing, Waiting::key(key_press(modifier, 0)), false);
            assert_eq!(pastes(press, &held, |_| false), expected);
        }
    }

    #[test]
    fn a_click_or_wheel_gives_a_waiting_leader_key_back_to_the_app() {
        const WM_MOUSEMOVE: u32 = 0x0200;
        for message in [WM_LBUTTONDOWN, WM_XBUTTONDOWN, WM_MOUSEWHEEL] {
            let (mut hook, opened) = test_hook(None, &[tap_trigger("main", "F9")]);
            assert!(hook.pointer_used(message).is_none());
            let press = key_press(VIRTUAL_KEY(0x78), 0x43);
            hook.event(press, |_| false);
            assert!(hook.gate.pending.is_some());
            assert!(hook.pointer_used(WM_MOUSEMOVE).is_none());
            assert!(hook.pointer_used(message).is_some());
            let release = hook.event(key_release(press), |_| false);
            assert!(matches!(release, Output::Native(Decision::Pass, None)));
            assert!(opened.try_recv().is_err());
        }
    }

    #[test]
    fn a_switch_that_leaves_no_window_in_front_for_a_moment_keeps_hyper_held() {
        let start = Instant::now();
        let mut frontless = Frontless::default();
        assert!(!frontless.lasts(true, start));
        assert!(!frontless.lasts(true, start + FRONTLESS / 2));
        assert!(!frontless.lasts(false, start + FRONTLESS));
        assert!(!frontless.lasts(true, start + FRONTLESS * 2));
        assert!(frontless.lasts(true, start + FRONTLESS * 3));
    }

    #[test]
    fn only_a_test_build_accepts_simulated_keys() {
        let key = |flags, extra| KBDLLHOOKSTRUCT {
            flags,
            dwExtraInfo: extra,
            ..KBDLLHOOKSTRUCT::default()
        };
        let pressed = KBDLLHOOKSTRUCT_FLAGS::default();
        assert!(accepts(&key(pressed, 0)));
        assert_eq!(
            accepts(&key(LLKHF_INJECTED, 0)),
            cfg!(feature = "simulated-keys")
        );
        assert!(!accepts(&key(LLKHF_INJECTED, REPLAY_TAG)));
    }

    #[test]
    fn hook_captures_a_new_hyper_press_and_consumes_its_repeats() {
        let (mut hook, _) = test_hook(hyper_config(HyperKey::CapsLock, QuickPress::None), &[]);
        let caps = key_press(VK_CAPITAL, 0x3a);
        assert!(matches!(
            hook.event(caps, |_| true),
            Output::Native(Decision::Pass, None)
        ));
        assert_eq!(hook.hyper.source, None);
        assert!(matches!(
            hook.event(key_release(caps), |_| false),
            Output::Native(Decision::Pass, None)
        ));

        assert_swallowed(hook.event(caps, |_| false));
        assert_eq!(hook.hyper.source, Some(encoded(caps)));
        let pressed_at = hook.hyper.gate.pressed_at;
        assert!(pressed_at.is_some());
        assert_swallowed(hook.event(caps, |_| true));
        assert_eq!(hook.hyper.gate.pressed_at, pressed_at);
        assert_swallowed(hook.event(key_release(caps), |_| false));
        assert_eq!(hook.hyper.source, None);
    }

    #[test]
    fn hook_replays_the_quick_press_key_and_leaves_the_caps_lock_leader_closed() {
        for (quick_press, replay_key) in [
            (QuickPress::Escape, VK_ESCAPE),
            (QuickPress::CapsLock, VK_CAPITAL),
        ] {
            let (mut hook, activated) = test_hook(
                hyper_config(HyperKey::CapsLock, quick_press),
                &[tap_trigger("caps", "CapsLock")],
            );
            let caps = key_press(VK_CAPITAL, 0x3a);
            assert_swallowed(hook.event(caps, |_| false));
            let Output::Consume(replay) = hook.event(key_release(caps), |_| false) else {
                panic!("a Hyper tap should consume the physical release");
            };
            assert_eq!(replay.len(), 2);
            for (event, flags) in replay
                .iter()
                .zip([KEYBD_EVENT_FLAGS::default(), KEYEVENTF_KEYUP])
            {
                assert_eq!(event.r#type, INPUT_KEYBOARD);
                let key = unsafe { event.Anonymous.ki };
                assert_eq!(key.wVk, replay_key);
                assert_eq!(key.dwFlags, flags);
                assert_eq!(key.dwExtraInfo, REPLAY_TAG);
            }
            assert_eq!(activated.try_recv(), Err(mpsc::TryRecvError::Empty));
        }
    }

    #[test]
    fn hook_opens_a_caps_lock_tap_leader_on_solo_hyper_release() {
        let (mut hook, activated) = test_hook(
            hyper_config(HyperKey::CapsLock, QuickPress::None),
            &[tap_trigger("caps", "CapsLock")],
        );
        let caps = key_press(VK_CAPITAL, 0x3a);
        assert_swallowed(hook.event(caps, |_| false));
        assert_eq!(activated.try_recv(), Err(mpsc::TryRecvError::Empty));
        assert_swallowed(hook.event(key_release(caps), |_| false));
        assert_eq!(activated.try_recv().unwrap(), ["caps".to_string()]);
    }

    #[test]
    fn hook_passes_the_chord_release_without_hyper_modifiers() {
        let (mut hook, activated) = test_hook(
            hyper_config(HyperKey::CapsLock, QuickPress::None),
            &[tap_trigger("caps", "CapsLock")],
        );
        let caps = key_press(VK_CAPITAL, 0x3a);
        let chord = key_press(VIRTUAL_KEY(0x4b), 0x25);
        assert_swallowed(hook.event(caps, |_| false));
        assert!(matches!(
            hook.event(chord, |_| false),
            Output::Chord {
                include_shift: true,
                source: VK_CAPITAL
            }
        ));
        hook.hyper.track_chord(chord);
        assert!(matches!(
            hook.event(key_release(chord), |_| false),
            Output::Native(Decision::Pass, None)
        ));
        assert!(hook.hyper.chords.is_empty());
        assert_swallowed(hook.event(key_release(caps), |_| false));
        assert_eq!(activated.try_recv(), Err(mpsc::TryRecvError::Empty));
    }

    #[test]
    fn hook_swallows_cancelled_keys_until_their_physical_releases() {
        let (mut hook, activated) =
            test_hook(hyper_config(HyperKey::CapsLock, QuickPress::Escape), &[]);
        let caps = key_press(VK_CAPITAL, 0x3a);
        let chord = key_press(VIRTUAL_KEY(0x4b), 0x25);
        assert_swallowed(hook.event(caps, |_| false));
        assert!(matches!(hook.event(chord, |_| false), Output::Chord { .. }));
        hook.hyper.track_chord(chord);
        hook.driver.input.set_hyper(None);
        let (_, releases) = hook.sync();
        assert_eq!(
            releases.into_iter().map(encoded).collect::<Vec<_>>(),
            [encoded(chord)]
        );

        assert_swallowed(hook.event(chord, |_| true));
        assert_swallowed(hook.event(key_release(caps), |_| false));
        assert_swallowed(hook.event(key_release(chord), |_| false));
        assert!(hook.hyper.swallowed.is_empty());
        assert_eq!(activated.try_recv(), Err(mpsc::TryRecvError::Empty));
        assert!(matches!(
            hook.event(chord, |_| false),
            Output::Native(Decision::Pass, None)
        ));
    }

    fn open_menu(hook: &Hook) -> u64 {
        let foreground = unsafe { GetForegroundWindow() }.0 as usize;
        let menu = &hook.driver.input.desktop_menu;
        menu.open(1, Capture::Active { foreground })
    }

    #[test]
    fn hyper_held_through_a_menu_adds_its_modifiers_again_once_the_menu_closes() {
        let (mut hook, _) = test_hook(hyper_config(HyperKey::CapsLock, QuickPress::Escape), &[]);
        let caps = key_press(VK_CAPITAL, 0x3a);
        let opens = key_press(VIRTUAL_KEY(0x47), 0x22);
        let cut = key_press(VIRTUAL_KEY(0x4e), 0x31);
        assert_swallowed(hook.event(caps, |_| false));
        assert!(matches!(hook.event(opens, |_| false), Output::Chord { .. }));
        hook.hyper.track_chord(opens);

        hook.driver.input.menu(true);
        open_menu(&hook);
        let (_, releases) = hook.sync();
        assert_eq!(
            releases.into_iter().map(encoded).collect::<Vec<_>>(),
            [encoded(opens)]
        );
        assert_swallowed(hook.event(opens, |_| false));
        assert_swallowed(hook.event(key_release(opens), |_| false));
        assert_swallowed(hook.event(caps, |_| false));
        assert_swallowed(hook.event(cut, |_| false));
        assert_swallowed(hook.event(key_release(cut), |_| false));

        hook.driver.input.menu(false);
        hook.sync();
        assert!(matches!(hook.event(cut, |_| false), Output::Chord { .. }));
        let Output::Consume(replay) = hook.event(key_release(caps), |_| false) else {
            panic!("the Hyper release should not reach the app");
        };
        assert!(replay.is_empty());
        assert_eq!(hook.hyper.source, None);
        assert!(matches!(
            hook.event(cut, |_| false),
            Output::Native(Decision::Pass, None)
        ));
    }

    #[test]
    fn a_leader_held_through_its_menu_runs_cut_after_cut_once_the_menu_closes() {
        let trigger = LeaderTrigger {
            mode: TriggerMode::Hold,
            ..tap_trigger("main", "F9")
        };
        let (mut hook, _) = test_hook(None, &[trigger]);
        let (send, chosen) = mpsc::channel();
        hook.driver.choose = Arc::new(move |path, key, _| {
            let _ = send.send((path, key));
        });
        lock(&hook.driver.input.rules)
            .chords
            .insert(vec!["main".into()], HashSet::from(["n".into()]));
        let leader = key_press(VIRTUAL_KEY(0x78), 0x43);
        let cut = key_press(VIRTUAL_KEY(0x4e), 0x31);
        let leader_down = |key| key == encoded(leader);
        assert!(matches!(
            hook.event(leader, |_| false),
            Output::Native(Decision::Defer, None)
        ));
        hook.driver.expire(&mut hook.gate);

        hook.driver.input.menu(true);
        open_menu(&hook);
        hook.sync();
        assert!(matches!(
            hook.event(leader, leader_down),
            Output::Native(Decision::Consume, None)
        ));
        assert_swallowed(hook.event(cut, leader_down));
        assert_swallowed(hook.event(key_release(cut), leader_down));
        assert_eq!(chosen.try_recv(), Err(mpsc::TryRecvError::Empty));

        hook.driver.input.menu(false);
        hook.driver.input.desktop_menu.clear();
        hook.sync();
        for _ in 0..2 {
            for event in [cut, key_release(cut)] {
                assert!(matches!(
                    hook.event(event, leader_down),
                    Output::Native(Decision::Consume, None)
                ));
            }
            assert_eq!(
                chosen.try_recv().unwrap(),
                (vec!["main".to_string()], "n".to_string())
            );
        }
        assert!(matches!(
            hook.event(key_release(leader), |_| false),
            Output::Native(Decision::Consume, None)
        ));
        assert!(matches!(
            hook.event(cut, |_| false),
            Output::Native(Decision::Pass, None)
        ));
    }

    #[test]
    fn an_injected_key_released_after_its_menu_closes_works_in_the_next_menu() {
        let (mut hook, _) = test_hook(None, &[]);
        let mut escape = key_press(VK_ESCAPE, 0x01);
        escape.flags |= LLKHF_INJECTED;
        for _ in 0..2 {
            open_menu(&hook);
            assert!(hook.menu_takes(escape));
            assert_swallowed(hook.event(escape, |_| false));
            assert!(hook.active_menu().is_none());
            hook.driver.input.desktop_menu.clear();
            assert!(hook.menu_takes(key_release(escape)));
            assert_swallowed(hook.event(key_release(escape), |_| false));
            assert!(!hook.menu_takes(escape));
        }
    }

    #[test]
    fn a_key_held_since_before_the_menu_opened_does_not_choose_from_it() {
        let (mut hook, _) = test_hook(None, &[]);
        let (send, chosen) = mpsc::channel();
        hook.driver.menu_input = Arc::new(move |_, input| {
            if let MenuInput::Key { key, .. } = input {
                let _ = send.send(key);
            }
        });
        open_menu(&hook);
        let space = key_press(VIRTUAL_KEY(0x20), 0x39);
        assert_swallowed(hook.event(space, |_| true));
        assert_eq!(chosen.try_recv(), Err(mpsc::TryRecvError::Empty));
        assert!(matches!(
            hook.event(key_release(space), |_| true),
            Output::Native(Decision::Pass, None)
        ));
        assert_swallowed(hook.event(space, |_| false));
        assert_eq!(chosen.try_recv().unwrap(), "Space");
        assert_swallowed(hook.event(key_release(space), |_| false));
    }

    #[test]
    fn an_administrator_window_ends_key_capture_once_when_it_comes_to_the_front() {
        let mut unheard = Unheard::default();
        assert!(!unheard.begins(1, false, || true));
        assert!(unheard.begins(2, false, || false));
        assert!(!unheard.begins(2, false, || panic!("the same window was checked again")));
        assert!(!unheard.begins(1, false, || true));
        assert!(!unheard.begins(0, false, || false));
        assert!(unheard.begins(0, true, || false));
        assert!(!unheard.begins(0, true, || false));
    }

    #[test]
    fn waking_and_unlocking_renew_the_hooks_and_let_go_of_hyper() {
        for (message, parameter) in [
            (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC),
            (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK),
        ] {
            let (mut hook, _) = test_hook(hyper_config(HyperKey::CapsLock, QuickPress::None), &[]);
            assert_swallowed(hook.event(key_press(VK_CAPITAL, 0x3a), |_| false));
            hook.session_changed(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK);
            assert!(!hook.renew);
            assert!(hook.hyper.source.is_some());

            hook.session_changed(message, parameter);
            hook.tick();

            assert!(hook.renew);
            assert!(matches!(
                hook.event(key_press(VIRTUAL_KEY(0x4b), 0x25), |_| false),
                Output::Native(Decision::Pass, None)
            ));
        }
    }

    #[test]
    fn keys_released_where_the_hook_cannot_hear_them_work_again_at_once() {
        let (mut hook, activated) = test_hook(
            hyper_config(HyperKey::CapsLock, QuickPress::None),
            &[tap_trigger("pause", "Pause")],
        );
        let caps = key_press(VK_CAPITAL, 0x3a);
        let pause = key_press(VIRTUAL_KEY(0x13), 0x45);
        let letter = key_press(VIRTUAL_KEY(0x4b), 0x25);
        open_menu(&hook);
        assert_swallowed(hook.event(letter, |_| false));
        hook.driver.input.desktop_menu.clear();
        hook.gate.swallowed.insert(encoded(pause));
        assert_swallowed(hook.event(caps, |_| false));

        assert!(hook.forget_held().is_empty());

        assert!(matches!(
            hook.event(letter, |_| false),
            Output::Native(Decision::Pass, None)
        ));
        hook.event(key_release(letter), |_| false);
        hook.event(pause, |_| false);
        hook.event(key_release(pause), |_| false);
        assert_eq!(activated.try_recv().unwrap(), ["pause".to_string()]);
    }

    #[test]
    fn altgr_released_after_its_menu_closes_leaves_no_control_key_down() {
        let (mut hook, _) = test_hook(None, &[]);
        let control = key_press(VK_LCONTROL, ALTGR_CONTROL_SCAN);
        open_menu(&hook);
        assert_swallowed(hook.event(control, |_| false));
        hook.driver.input.desktop_menu.clear();
        assert!(hook.menu_takes(key_release(control)));
        assert_swallowed(hook.event(key_release(control), |_| false));
        assert!(hook.menu_keys.is_empty());
    }

    #[test]
    fn altgr_companion_tracks_the_right_alt_capture_through_release() {
        let right_alt = || {
            let mut press = key_press(VK_RMENU, 0x38);
            press.flags |= LLKHF_EXTENDED;
            press
        };
        let (mut hyper, _) = test_hook(hyper_config(HyperKey::RightOption, QuickPress::None), &[]);
        assert!(!hyper.altgr_control(true, |key| key == u32::from(VK_RMENU.0)));
        assert!(hyper.altgr_control(true, |_| false));
        assert_swallowed(hyper.event(right_alt(), |_| false));
        assert!(hyper.altgr_control(true, |_| true));
        hyper.driver.input.set_hyper(None);
        hyper.sync();
        assert!(hyper.altgr_control(false, |_| false));
        assert_swallowed(hyper.event(key_release(right_alt()), |_| false));
        assert!(!hyper.altgr_control(true, |_| false));

        let (mut leader, _) = test_hook(None, &[tap_trigger("alt", "AltRight")]);
        assert!(leader.altgr_control(true, |_| false));
        assert!(leader.altgr_control(false, |_| false));
        leader.driver.input.pause(true);
        assert!(!leader.altgr_control(true, |_| false));
    }

    #[test]
    fn key_table_covers_all_non_macos_native_keys() {
        let codes: HashSet<_> = (0..=255).filter_map(code).collect();
        assert_eq!(
            codes,
            super::super::super::model::NATIVE_CODES
                .iter()
                .copied()
                .collect()
        );
        assert_eq!(code(0x5c), Some(Code::MetaRight));
        assert_eq!(code(0xa5), Some(Code::AltRight));
        assert_eq!(code(0xa3), Some(Code::ControlRight));
    }

    #[test]
    fn menu_translation_ignores_caps_lock_and_keeps_shift_and_num_lock() {
        let letter = VIRTUAL_KEY(0x41);
        let state = menu_key_state(
            u32::from(letter.0),
            |key| matches!(key, VK_SHIFT | VK_LSHIFT),
            |key| matches!(key, VK_CAPITAL | VK_NUMLOCK),
        )
        .unwrap();

        for key in [letter, VK_SHIFT, VK_LSHIFT] {
            assert_eq!(state[usize::from(key.0)], 0x80);
        }
        assert_eq!(state[usize::from(VK_CAPITAL.0)], 0);
        assert_eq!(state[usize::from(VK_NUMLOCK.0)], 1);
    }

    #[test]
    fn tab_says_when_shift_is_held() {
        let tab = key_press(VIRTUAL_KEY(0x09), 0x0f);
        assert_eq!(menu_key(tab, |_| false), Some(("Tab".into(), false)));
        assert_eq!(
            menu_key(tab, |key| key == VK_SHIFT),
            Some(("Shift+Tab".into(), false))
        );
    }

    #[test]
    fn a_letter_key_names_its_latin_letter_in_every_layout() {
        assert_eq!(latin_letter(0x53), Some('S'));
        assert_eq!(latin_letter(0x31), None);
        assert_eq!(latin_letter(0x70), None);
    }

    #[test]
    fn reads_one_printable_unicode_character_and_what_an_accent_key_types() {
        assert_eq!(typed_char(&[b'f' as u16, 0], 1), Some('f'));
        assert_eq!(typed_char(&[0x00e9], 1), Some('é'));
        assert_eq!(typed_char(&[0xd83d, 0xde00], 2), Some('😀'));
        assert_eq!(typed_char(&[0x00b4], -1), Some('´'));
        assert_eq!(typed_char(&[0x0027], -1), Some('\''));
        assert_eq!(typed_char(&[0x0008], 1), None);
        assert_eq!(typed_char(&[0xd83d], 1), None);
        assert_eq!(typed_char(&[0x0061, 0x0062], 2), None);
        assert_eq!(typed_char(&[0], 0), None);
    }

    #[test]
    fn hyper_wraps_the_original_edge_and_keeps_physical_modifiers_down() {
        let modifiers = modifier_keys(true, |key| key == u32::from(VK_RCONTROL.0));
        assert_eq!(modifiers, [VK_LMENU, VK_LWIN, VK_LSHIFT]);
        assert_eq!(
            modifier_keys(false, |_| false),
            [VK_LCONTROL, VK_LMENU, VK_LWIN]
        );
        let chord = KBDLLHOOKSTRUCT {
            vkCode: 0x4b,
            scanCode: 0x25,
            ..KBDLLHOOKSTRUCT::default()
        };
        let events: Vec<_> = chord_inputs(chord, &modifiers)
            .iter()
            .map(|event| unsafe { event.Anonymous.ki })
            .collect();
        assert_eq!(
            events.iter().map(|event| event.wVk).collect::<Vec<_>>(),
            [
                VK_LMENU,
                VK_LWIN,
                VK_LSHIFT,
                VIRTUAL_KEY(0),
                VK_LSHIFT,
                VK_LWIN,
                VK_LMENU,
            ]
        );
        assert_eq!(events[3].wScan, chord.scanCode as u16);
        assert!(events.iter().all(|event| event.dwExtraInfo == REPLAY_TAG));
        assert!(
            events[..4]
                .iter()
                .all(|event| !event.dwFlags.contains(KEYEVENTF_KEYUP))
        );
        assert!(
            events[4..]
                .iter()
                .all(|event| event.dwFlags.contains(KEYEVENTF_KEYUP))
        );
    }

    #[test]
    fn cancel_releases_every_delivered_key_and_swallows_the_physical_releases() {
        let first = KBDLLHOOKSTRUCT {
            vkCode: 0x4b,
            scanCode: 0x25,
            ..KBDLLHOOKSTRUCT::default()
        };
        let second = KBDLLHOOKSTRUCT {
            vkCode: 0x47,
            scanCode: 0x22,
            ..KBDLLHOOKSTRUCT::default()
        };
        let mut hyper = Hyper {
            source: Some(u32::from(VK_CAPITAL.0)),
            ..Hyper::default()
        };
        hyper.track_chord(first);
        hyper.track_chord(first);
        hyper.track_chord(second);
        let releases = hyper.cancel();
        assert_eq!(
            releases.iter().copied().map(encoded).collect::<Vec<_>>(),
            [encoded(second), encoded(first)]
        );
        assert!(
            releases
                .into_iter()
                .map(released)
                .all(|event| unsafe { event.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP) })
        );
        assert_eq!(hyper.source, None);
        assert!(hyper.swallowed.contains(&u32::from(VK_CAPITAL.0)));
        assert!(hyper.swallowed.contains(&encoded(first)));
        assert!(hyper.swallowed.contains(&encoded(second)));
        assert!(hyper.cancel().is_empty());
    }

    #[test]
    fn maps_virtual_keys_and_tags_replayed_inputs() {
        assert_eq!(code(0x09), Some(Code::Tab));
        assert_eq!(code(0x20), Some(Code::Space));
        assert_eq!(code(0x70), Some(Code::F1));
        assert_eq!(code(0x7b), Some(Code::F12));
        assert_eq!(code(0x41), None);

        let raw = KBDLLHOOKSTRUCT {
            vkCode: 0x09,
            scanCode: 0x0f,
            flags: LLKHF_UP | LLKHF_EXTENDED,
            time: 0,
            dwExtraInfo: 0,
        };
        let built = input(raw);
        let kb = unsafe { built.Anonymous.ki };
        assert_eq!(kb.dwExtraInfo, REPLAY_TAG);
        assert_eq!(kb.wScan, 0x0f);
        assert!(kb.dwFlags.contains(KEYEVENTF_SCANCODE));
        assert!(kb.dwFlags.contains(KEYEVENTF_KEYUP));
        assert!(kb.dwFlags.contains(KEYEVENTF_EXTENDEDKEY));
    }
}
