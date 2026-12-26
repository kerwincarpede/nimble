use tauri::{AppHandle, Runtime, plugin::TauriPlugin};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
#[cfg(not(target_os = "linux"))]
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use super::model::{LeaderTrigger, TriggerMode, native_code};

pub fn suggestions() -> Vec<&'static str> {
    if cfg!(target_os = "macos") {
        vec!["Alt+Space", "Super+Shift+Space", "Control+Alt+Space"]
    } else {
        vec![
            "Control+Alt+Space",
            "Control+Shift+Space",
            "Alt+Shift+Space",
        ]
    }
}

pub fn parse(text: &str) -> Result<Shortcut, String> {
    expand_hyper(text)
        .parse::<Shortcut>()
        .map_err(|_| format!("\"{text}\" is not a shortcut Nimble can register."))
}

pub fn expand_hyper(text: &str) -> String {
    text.split('+')
        .map(|part| {
            if part.eq_ignore_ascii_case("hyper") {
                "Control+Alt+Shift+Super"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn shortcut_of(trigger: &LeaderTrigger) -> Result<Shortcut, String> {
    #[cfg(target_os = "macos")]
    let place = crate::runtime::key_layout::macos::cut_place;
    #[cfg(not(target_os = "macos"))]
    let place = |_: &str| None;
    shortcut_at(trigger, place)
}

fn shortcut_at(
    trigger: &LeaderTrigger,
    place: impl Fn(&str) -> Option<&'static str>,
) -> Result<Shortcut, String> {
    let shortcut = parse(&trigger.key)?;
    if trigger.path.len() < 2 {
        return Ok(shortcut);
    }
    let code = shortcut.key.to_string();
    let name = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))
        .unwrap_or(&code);
    let moved = place(name).and_then(|place| {
        ["Key", "Digit", ""]
            .into_iter()
            .find_map(|kind| format!("{kind}{place}").parse::<Code>().ok())
    });
    Ok(moved.map_or(shortcut, |key| Shortcut::new(Some(shortcut.mods), key)))
}

pub(super) fn bindings(
    triggers: &[LeaderTrigger],
) -> Result<Vec<(Shortcut, &LeaderTrigger)>, String> {
    triggers
        .iter()
        .filter(|trigger| trigger.mode == TriggerMode::Shortcut)
        .map(|trigger| Ok((shortcut_of(trigger)?, trigger)))
        .collect()
}

#[cfg(test)]
#[derive(Default)]
pub(super) struct FakeKeys(std::sync::Mutex<std::collections::HashMap<u32, bool>>);

#[cfg(test)]
impl FakeKeys {
    pub(super) fn take(&self, key: &str) {
        self.0
            .lock()
            .unwrap()
            .insert(parse(key).unwrap().id(), false);
    }

    pub(super) fn free(&self, key: &str) {
        self.0.lock().unwrap().remove(&parse(key).unwrap().id());
    }

    pub(super) fn holds(&self, key: &str) -> bool {
        self.0.lock().unwrap().get(&parse(key).unwrap().id()) == Some(&true)
    }

    fn change(&self, key: Shortcut, hold: bool) -> Result<(), String> {
        let mut keys = self.0.lock().unwrap();
        match (keys.get(&key.id()).copied(), hold) {
            (None, true) => keys.insert(key.id(), true),
            (Some(true), false) => keys.remove(&key.id()),
            _ => return Err("taken".into()),
        };
        Ok(())
    }
}

fn hold<R: Runtime>(app: &AppHandle<R>, shortcut: Shortcut, hold: bool) -> Result<(), String> {
    #[cfg(test)]
    if let Some(keys) = tauri::Manager::try_state::<FakeKeys>(app) {
        return keys.change(shortcut, hold);
    }
    if hold {
        register(app, shortcut)
    } else {
        unregister(app, shortcut)
    }
}

pub fn replace<R: Runtime>(
    app: &AppHandle<R>,
    old: &[Shortcut],
    new: &[Shortcut],
) -> Result<(), String> {
    let register = |app, shortcut| hold(app, shortcut, true);
    let unregister = |app, shortcut| hold(app, shortcut, false);
    let mut added = Vec::new();
    for &shortcut in new.iter().filter(|key| !old.contains(key)) {
        if let Err(error) = register(app, shortcut) {
            for registered in added {
                let _ = unregister(app, registered);
            }
            return Err(format!(
                "Could not use {shortcut}. Choose another shortcut or check your desktop settings. ({error})"
            ));
        }
        added.push(shortcut);
    }
    let mut removed = Vec::new();
    for &shortcut in old.iter().filter(|key| !new.contains(key)) {
        if let Err(error) = unregister(app, shortcut) {
            for key in removed {
                let _ = register(app, key);
            }
            for key in added {
                let _ = unregister(app, key);
            }
            return Err(error);
        }
        removed.push(shortcut);
    }
    Ok(())
}

pub(super) type Refused = (Shortcut, String);

pub(super) fn add_each(
    mut held: Vec<Shortcut>,
    wanted: impl IntoIterator<Item = Shortcut>,
    mut set: impl FnMut(&[Shortcut]) -> Result<(), String>,
) -> Vec<Refused> {
    let mut refused = Vec::new();
    for shortcut in wanted {
        if held.contains(&shortcut) {
            continue;
        }
        held.push(shortcut);
        if let Err(error) = set(&held) {
            held.pop();
            refused.push((shortcut, error));
        }
    }
    refused
}

fn trigger_key(trigger: &LeaderTrigger) -> Option<Shortcut> {
    if trigger.mode == TriggerMode::Shortcut {
        shortcut_of(trigger).ok()
    } else {
        native_code(&trigger.key).map(|code| Shortcut::new(None, code))
    }
}

fn names_any(trigger: &LeaderTrigger, refused: &[Refused]) -> bool {
    trigger_key(trigger).is_some_and(|key| refused.iter().any(|(refused, _)| *refused == key))
}

pub(super) fn newly_refused(refused: &[Refused], before: &[LeaderTrigger]) -> Vec<Refused> {
    refused
        .iter()
        .filter(|&key| {
            !before
                .iter()
                .any(|trigger| names_any(trigger, std::slice::from_ref(key)))
        })
        .cloned()
        .collect()
}

pub(super) fn refused_leaders(refused: &[Refused], triggers: &[LeaderTrigger]) -> Vec<String> {
    let mut leaders: Vec<_> = triggers
        .iter()
        .filter(|trigger| names_any(trigger, refused))
        .filter_map(|trigger| trigger.path.first().cloned())
        .collect();
    leaders.dedup();
    leaders
}

pub(super) fn refusal(refused: &[Refused]) -> Option<String> {
    match refused {
        [] => None,
        [(_, error)] => Some(error.clone()),
        _ => {
            let keys: Vec<_> = refused.iter().map(|(key, _)| key.to_string()).collect();
            Some(format!(
                "Could not use {}. Choose other shortcuts or check your desktop settings.",
                keys.join(", ")
            ))
        }
    }
}

#[cfg(any(target_os = "windows", test))]
fn opens_menu_alone(modifiers: Modifiers) -> bool {
    modifiers.intersects(Modifiers::ALT | Modifiers::SUPER)
        && !modifiers.contains(Modifiers::CONTROL)
}

#[cfg(target_os = "linux")]
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("global-shortcut").build()
}

#[cfg(not(target_os = "linux"))]
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                #[cfg(target_os = "windows")]
                if opens_menu_alone(shortcut.mods) {
                    crate::foreground::keep_menu_closed(super::input::REPLAY_TAG);
                }
                super::activate_shortcut(app, shortcut.id());
            }
        })
        .build()
}

#[cfg(target_os = "linux")]
fn register<R: Runtime>(app: &AppHandle<R>, shortcut: Shortcut) -> Result<(), String> {
    let app = app.clone();
    crate::x11_shortcuts::shortcuts()
        .register(shortcut, move |pressed| {
            if pressed {
                super::activate_shortcut(&app, shortcut.id());
            }
        })
        .map_err(|error| error.to_string())
}

#[cfg(not(target_os = "linux"))]
fn register<R: Runtime>(app: &AppHandle<R>, shortcut: Shortcut) -> Result<(), String> {
    app.global_shortcut()
        .register(shortcut)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "linux")]
fn unregister<R: Runtime>(_app: &AppHandle<R>, shortcut: Shortcut) -> Result<(), String> {
    crate::x11_shortcuts::shortcuts().unregister(shortcut)
}

#[cfg(not(target_os = "linux"))]
fn unregister<R: Runtime>(app: &AppHandle<R>, shortcut: Shortcut) -> Result<(), String> {
    app.global_shortcut()
        .unregister(shortcut)
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecureHyperBinding {
    pub key: Code,
    pub extra_shift: bool,
    pub path: Vec<String>,
}

fn secure_extra_shift(modifiers: Modifiers, include_shift: bool) -> Option<bool> {
    let base = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if modifiers == base | Modifiers::SHIFT {
        Some(!include_shift)
    } else {
        (modifiers == base && !include_shift).then_some(false)
    }
}

pub fn secure_hyper_bindings(
    triggers: &[LeaderTrigger],
    include_shift: bool,
) -> Vec<SecureHyperBinding> {
    triggers
        .iter()
        .filter(|trigger| trigger.mode == TriggerMode::Shortcut)
        .filter_map(|trigger| {
            let parsed = shortcut_of(trigger).ok()?;
            Some(SecureHyperBinding {
                key: parsed.key,
                extra_shift: secure_extra_shift(parsed.mods, include_shift)?,
                path: trigger.path.clone(),
            })
        })
        .collect()
}

#[cfg(target_os = "macos")]
pub fn sync_secure_hotkeys<R: Runtime>(
    app: &AppHandle<R>,
    entries: Vec<SecureHyperBinding>,
    include_shift: Option<bool>,
) {
    macos_secure::set_entries(app, entries, include_shift);
}

#[cfg(target_os = "macos")]
pub fn set_secure_window_key<R: Runtime>(
    app: &AppHandle<R>,
    key: Shortcut,
    press: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
) {
    macos_secure::set_window_key(app, key, press);
}

#[cfg(not(target_os = "macos"))]
pub fn sync_secure_hotkeys<R: Runtime>(
    _app: &AppHandle<R>,
    _entries: Vec<SecureHyperBinding>,
    _include_shift: Option<bool>,
) {
}

#[cfg(target_os = "macos")]
pub fn set_secure_input_active<R: Runtime>(app: &AppHandle<R>, active: bool) {
    macos_secure::set_active(app, active);
}

#[cfg(not(target_os = "macos"))]
pub fn set_secure_input_active<R: Runtime>(_app: &AppHandle<R>, _active: bool) {}

#[cfg(target_os = "macos")]
mod macos_secure {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::{Arc, Mutex, OnceLock};

    use tauri::{AppHandle, Runtime};
    use tauri_plugin_global_shortcut::{Code, Shortcut};

    use super::{SecureHyperBinding, secure_extra_shift};

    const SIGNATURE: u32 = u32::from_be_bytes(*b"GMBH");
    const EVENT_CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    const EVENT_HOT_KEY_PRESSED: u32 = 5;
    const EVENT_PARAM_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    const TYPE_EVENT_HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    const EVENT_NOT_HANDLED_ERR: i32 = -9874;
    const SHIFT_KEY_MASK: u32 = 0x0200;
    const CONTROL_KEY_MASK: u32 = 0x1000;
    const COMBINED_SESSION_STATE: i32 = 0;
    const HID_SYSTEM_STATE: i32 = 1;
    const MODIFIER_STATE: i32 = if cfg!(feature = "simulated-keys") {
        COMBINED_SESSION_STATE
    } else {
        HID_SYSTEM_STATE
    };
    const RIGHT_CONTROL_FLAG: u64 = 0x2000;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventTypeSpec {
        event_class: u32,
        event_kind: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventHotKeyID {
        signature: u32,
        id: u32,
    }

    type EventHandlerCallRef = *mut c_void;
    type EventRef = *mut c_void;
    type EventTargetRef = *mut c_void;
    type EventHandlerRef = *mut c_void;
    type EventHotKeyRef = *mut c_void;
    type EventHandlerProc = extern "C" fn(EventHandlerCallRef, EventRef, *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> EventTargetRef;
        fn InstallEventHandler(
            in_target: EventTargetRef,
            in_handler: EventHandlerProc,
            in_num_types: u32,
            in_list: *const EventTypeSpec,
            in_user_data: *mut c_void,
            out_ref: *mut EventHandlerRef,
        ) -> i32;
        fn GetEventParameter(
            in_event: EventRef,
            in_name: u32,
            in_desired_type: u32,
            out_actual_type: *mut u32,
            in_buffer_size: usize,
            out_actual_size: *mut usize,
            out_data: *mut c_void,
        ) -> i32;
        fn RegisterEventHotKey(
            in_hot_key_code: u32,
            in_hot_key_modifiers: u32,
            in_hot_key_id: EventHotKeyID,
            in_target: EventTargetRef,
            in_options: u32,
            out_ref: *mut EventHotKeyRef,
        ) -> i32;
        fn UnregisterEventHotKey(in_hot_key: EventHotKeyRef) -> i32;
        fn IsSecureEventInputEnabled() -> bool;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state_id: i32) -> u64;
    }

    struct RegisteredHotKey(EventHotKeyRef);
    unsafe impl Send for RegisteredHotKey {}

    type FireCallback = Box<dyn Fn(Vec<String>) + Send + Sync>;

    type Press = Arc<dyn Fn() + Send + Sync>;

    #[derive(Clone)]
    enum Pressed {
        Cut(Vec<String>),
        WindowKey(Press),
    }

    struct SecureState {
        handler_installed: bool,
        next_id: u32,
        active: bool,
        desired: Vec<SecureHyperBinding>,
        include_shift: Option<bool>,
        window_keys: Vec<(Shortcut, Press)>,
        hotkeys: Vec<RegisteredHotKey>,
        pressed: HashMap<u32, Pressed>,
        fire: Option<FireCallback>,
    }

    static STATE: OnceLock<Mutex<SecureState>> = OnceLock::new();

    fn state() -> &'static Mutex<SecureState> {
        STATE.get_or_init(|| {
            Mutex::new(SecureState {
                handler_installed: false,
                next_id: 1,
                active: false,
                desired: Vec::new(),
                include_shift: None,
                window_keys: Vec::new(),
                hotkeys: Vec::new(),
                pressed: HashMap::new(),
                fire: None,
            })
        })
    }

    extern "C" fn on_hotkey(
        _next: EventHandlerCallRef,
        event: EventRef,
        _user_data: *mut c_void,
    ) -> i32 {
        let mut hotkey_id = EventHotKeyID::default();
        let status = unsafe {
            GetEventParameter(
                event,
                EVENT_PARAM_DIRECT_OBJECT,
                TYPE_EVENT_HOT_KEY_ID,
                ptr::null_mut(),
                std::mem::size_of::<EventHotKeyID>(),
                ptr::null_mut(),
                (&mut hotkey_id as *mut EventHotKeyID).cast(),
            )
        };
        if status != 0 || hotkey_id.signature != SIGNATURE {
            return EVENT_NOT_HANDLED_ERR;
        }
        let right_ctrl_in_secure = unsafe {
            IsSecureEventInputEnabled()
                && (CGEventSourceFlagsState(MODIFIER_STATE) & RIGHT_CONTROL_FLAG) != 0
        };
        if !right_ctrl_in_secure {
            return EVENT_NOT_HANDLED_ERR;
        }
        let pressed = {
            let guard = state().lock().unwrap_or_else(|p| p.into_inner());
            guard.pressed.get(&hotkey_id.id).cloned()
        };
        match pressed {
            Some(Pressed::Cut(path)) => {
                let guard = state().lock().unwrap_or_else(|p| p.into_inner());
                if let Some(fire) = &guard.fire {
                    fire(path);
                }
            }
            Some(Pressed::WindowKey(press)) => press(),
            None => return EVENT_NOT_HANDLED_ERR,
        }
        0
    }

    impl SecureState {
        fn wanted(&self) -> Vec<(Code, bool, Pressed)> {
            let cuts = self.desired.iter().map(|entry| {
                (
                    entry.key,
                    entry.extra_shift,
                    Pressed::Cut(entry.path.clone()),
                )
            });
            let window_keys = self.window_keys.iter().filter_map(|(key, press)| {
                let extra_shift = secure_extra_shift(key.mods, self.include_shift?)?;
                Some((key.key, extra_shift, Pressed::WindowKey(press.clone())))
            });
            cuts.chain(window_keys).collect()
        }
    }

    pub(super) fn set_window_key<R: Runtime>(
        app: &AppHandle<R>,
        key: Shortcut,
        press: Option<Press>,
    ) {
        let should_apply = {
            let mut guard = state().lock().unwrap_or_else(|p| p.into_inner());
            guard.window_keys.retain(|(held, _)| *held != key);
            guard.window_keys.extend(press.map(|press| (key, press)));
            guard.active && guard.include_shift.is_some()
        };
        if should_apply {
            apply_on_main(app);
        }
    }

    pub(super) fn set_entries<R: Runtime>(
        app: &AppHandle<R>,
        entries: Vec<SecureHyperBinding>,
        include_shift: Option<bool>,
    ) {
        let should_apply = {
            let mut guard = state().lock().unwrap_or_else(|p| p.into_inner());
            if guard.desired == entries && guard.include_shift == include_shift {
                return;
            }
            guard.desired = entries;
            guard.include_shift = include_shift;
            guard.active || !guard.hotkeys.is_empty()
        };
        if should_apply {
            apply_on_main(app);
        }
    }

    pub(super) fn set_active<R: Runtime>(app: &AppHandle<R>, active: bool) {
        let should_apply = {
            let mut guard = state().lock().unwrap_or_else(|p| p.into_inner());
            if guard.active == active {
                return;
            }
            guard.active = active;
            guard.include_shift.is_some() || !guard.hotkeys.is_empty()
        };
        if should_apply {
            apply_on_main(app);
        }
    }

    fn apply_on_main<R: Runtime>(app: &AppHandle<R>) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let mut guard = state().lock().unwrap_or_else(|p| p.into_inner());
            for hk in guard.hotkeys.drain(..) {
                if !hk.0.is_null() {
                    let _ = unsafe { UnregisterEventHotKey(hk.0) };
                }
            }
            guard.pressed.clear();
            let wanted = guard.wanted();
            if !guard.active || wanted.is_empty() {
                return;
            }
            if guard.fire.is_none() {
                let app = handle.clone();
                guard.fire = Some(Box::new(move |path| {
                    super::super::activate_secure_path(&app, &path);
                }));
            }
            if !guard.handler_installed {
                let spec = EventTypeSpec {
                    event_class: EVENT_CLASS_KEYBOARD,
                    event_kind: EVENT_HOT_KEY_PRESSED,
                };
                let mut handler_ref: EventHandlerRef = ptr::null_mut();
                let err = unsafe {
                    InstallEventHandler(
                        GetApplicationEventTarget(),
                        on_hotkey,
                        1,
                        &spec,
                        ptr::null_mut(),
                        &mut handler_ref,
                    )
                };
                if err == 0 {
                    guard.handler_installed = true;
                } else {
                    return;
                }
            }
            for (key, extra_shift, pressed) in wanted {
                let Some(vk) = code_to_vk(key) else {
                    continue;
                };
                let id = guard.next_id;
                guard.next_id = guard.next_id.wrapping_add(1).max(1);
                let mods = CONTROL_KEY_MASK | if extra_shift { SHIFT_KEY_MASK } else { 0 };
                let mut hk_ref: EventHotKeyRef = ptr::null_mut();
                let err = unsafe {
                    RegisterEventHotKey(
                        vk,
                        mods,
                        EventHotKeyID {
                            signature: SIGNATURE,
                            id,
                        },
                        GetApplicationEventTarget(),
                        0,
                        &mut hk_ref,
                    )
                };
                if err == 0 && !hk_ref.is_null() {
                    guard.hotkeys.push(RegisteredHotKey(hk_ref));
                    guard.pressed.insert(id, pressed);
                }
            }
        });
    }

    pub(super) fn code_to_vk(code: Code) -> Option<u32> {
        Some(match code {
            Code::KeyA => 0x00,
            Code::KeyS => 0x01,
            Code::KeyD => 0x02,
            Code::KeyF => 0x03,
            Code::KeyH => 0x04,
            Code::KeyG => 0x05,
            Code::KeyZ => 0x06,
            Code::KeyX => 0x07,
            Code::KeyC => 0x08,
            Code::KeyV => 0x09,
            Code::KeyB => 0x0B,
            Code::KeyQ => 0x0C,
            Code::KeyW => 0x0D,
            Code::KeyE => 0x0E,
            Code::KeyR => 0x0F,
            Code::KeyY => 0x10,
            Code::KeyT => 0x11,
            Code::Digit1 => 0x12,
            Code::Digit2 => 0x13,
            Code::Digit3 => 0x14,
            Code::Digit4 => 0x15,
            Code::Digit6 => 0x16,
            Code::Digit5 => 0x17,
            Code::Equal => 0x18,
            Code::Digit9 => 0x19,
            Code::Digit7 => 0x1A,
            Code::Minus => 0x1B,
            Code::Digit8 => 0x1C,
            Code::Digit0 => 0x1D,
            Code::BracketRight => 0x1E,
            Code::KeyO => 0x1F,
            Code::KeyU => 0x20,
            Code::BracketLeft => 0x21,
            Code::KeyI => 0x22,
            Code::KeyP => 0x23,
            Code::Enter => 0x24,
            Code::KeyL => 0x25,
            Code::KeyJ => 0x26,
            Code::Quote => 0x27,
            Code::KeyK => 0x28,
            Code::Semicolon => 0x29,
            Code::Backslash => 0x2A,
            Code::Comma => 0x2B,
            Code::Slash => 0x2C,
            Code::KeyN => 0x2D,
            Code::KeyM => 0x2E,
            Code::Period => 0x2F,
            Code::Tab => 0x30,
            Code::Space => 0x31,
            Code::Backquote => 0x32,
            Code::Backspace => 0x33,
            Code::Escape => 0x35,
            Code::F1 => 0x7A,
            Code::F2 => 0x78,
            Code::F3 => 0x63,
            Code::F4 => 0x76,
            Code::F5 => 0x60,
            Code::F6 => 0x61,
            Code::F7 => 0x62,
            Code::F8 => 0x64,
            Code::F9 => 0x65,
            Code::F10 => 0x6D,
            Code::F11 => 0x67,
            Code::F12 => 0x6F,
            Code::F13 => 0x69,
            Code::F14 => 0x6B,
            Code::F15 => 0x71,
            Code::F16 => 0x6A,
            Code::F17 => 0x40,
            Code::F18 => 0x4F,
            Code::F19 => 0x50,
            Code::F20 => 0x5A,
            Code::Insert => 0x72,
            Code::Home => 0x73,
            Code::PageUp => 0x74,
            Code::Delete => 0x75,
            Code::End => 0x77,
            Code::PageDown => 0x79,
            Code::NumpadDecimal => 0x41,
            Code::NumpadMultiply => 0x43,
            Code::NumpadAdd => 0x45,
            Code::NumpadDivide => 0x4B,
            Code::NumpadEnter => 0x4C,
            Code::NumpadSubtract => 0x4E,
            Code::NumpadEqual => 0x51,
            Code::Numpad0 => 0x52,
            Code::Numpad1 => 0x53,
            Code::Numpad2 => 0x54,
            Code::Numpad3 => 0x55,
            Code::Numpad4 => 0x56,
            Code::Numpad5 => 0x57,
            Code::Numpad6 => 0x58,
            Code::Numpad7 => 0x59,
            Code::Numpad8 => 0x5B,
            Code::Numpad9 => 0x5C,
            Code::ArrowLeft => 0x7B,
            Code::ArrowRight => 0x7C,
            Code::ArrowDown => 0x7D,
            Code::ArrowUp => 0x7E,
            _ => return None,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn window_keys_on_hyper_work_in_password_fields_too() {
            let press: Press = Arc::new(|| {});
            let key = |chord: &str| (super::super::parse(chord).unwrap(), press.clone());
            let mut secure = SecureState {
                handler_installed: false,
                next_id: 1,
                active: false,
                desired: vec![SecureHyperBinding {
                    key: Code::KeyA,
                    extra_shift: false,
                    path: vec!["hyper".into(), "a".into()],
                }],
                include_shift: Some(true),
                window_keys: vec![
                    key("Hyper+KeyH"),
                    key("Control+Alt+Super+KeyJ"),
                    key("Alt+KeyK"),
                ],
                hotkeys: Vec::new(),
                pressed: HashMap::new(),
                fire: None,
            };
            let keys = |secure: &SecureState| -> Vec<_> {
                let wanted = secure.wanted().into_iter();
                wanted.map(|(key, shift, _)| (key, shift)).collect()
            };
            assert_eq!(keys(&secure), [(Code::KeyA, false), (Code::KeyH, false)]);
            secure.include_shift = Some(false);
            let without_shift = [(Code::KeyA, false), (Code::KeyH, true), (Code::KeyJ, false)];
            assert_eq!(keys(&secure), without_shift);
            secure.include_shift = None;
            assert_eq!(keys(&secure), [(Code::KeyA, false)]);
        }

        #[test]
        fn every_named_cut_key_a_mac_keyboard_has_works_in_password_fields() {
            for name in crate::leader::model::MENU_KEY_NAMES {
                let key = super::super::parse(&format!("Hyper+{name}")).unwrap().key;
                let past_f20 = matches!(key, Code::F21 | Code::F22 | Code::F23 | Code::F24);
                assert_eq!(code_to_vk(key).is_none(), past_f20, "{name}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_alt_or_windows_without_control_can_open_a_menu() {
        assert!(opens_menu_alone(Modifiers::ALT));
        assert!(opens_menu_alone(Modifiers::ALT | Modifiers::SHIFT));
        assert!(opens_menu_alone(Modifiers::SUPER));
        assert!(!opens_menu_alone(Modifiers::ALT | Modifiers::CONTROL));
        assert!(!opens_menu_alone(Modifiers::SHIFT));
    }

    fn trigger(key: &str, mode: TriggerMode) -> LeaderTrigger {
        LeaderTrigger {
            path: vec![key.into()],
            key: key.into(),
            mode,
            hold_ms: 300,
        }
    }

    #[test]
    fn a_shortcut_another_app_owns_leaves_the_other_leaders_working() {
        let taken = [
            parse("Hyper+KeyW").unwrap(),
            parse("Control+Alt+KeyT").unwrap(),
        ];
        let mut registered = vec![parse("Control+Alt+KeyA").unwrap()];
        let wanted = [
            "Control+Alt+KeyA",
            "Hyper+KeyW",
            "Control+Alt+KeyB",
            "Control+Alt+KeyT",
        ]
        .map(|key| parse(key).unwrap());
        let refused = add_each(registered.clone(), wanted, |keys| {
            if let Some(key) = keys.iter().find(|key| taken.contains(key)) {
                return Err(format!("Could not use {key}."));
            }
            registered = keys.to_vec();
            Ok(())
        });

        assert_eq!(
            registered,
            [
                parse("Control+Alt+KeyA").unwrap(),
                parse("Control+Alt+KeyB").unwrap()
            ]
        );
        assert_eq!(
            refused.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            taken
        );
        let both = refusal(&refused).unwrap();
        assert!(taken.iter().all(|key| both.contains(&key.to_string())));
        assert_eq!(refusal(&refused[..1]), Some(refused[0].1.clone()));
        assert_eq!(refusal(&[]), None);
    }

    #[test]
    fn a_refused_shortcut_names_only_the_leader_it_belongs_to() {
        let owned = |leader: &str, key: &str, mode| LeaderTrigger {
            path: vec![leader.into(), key.into()],
            ..trigger(key, mode)
        };
        let triggers = [
            owned("main", "Control+Alt+KeyA", TriggerMode::Shortcut),
            owned("hyper", "Hyper+KeyW", TriggerMode::Shortcut),
            owned("hyper", "Hyper+KeyT", TriggerMode::Shortcut),
            owned("tap", "Tab", TriggerMode::Tap),
        ];
        let refused = [
            (parse("Hyper+KeyW").unwrap(), "taken".to_owned()),
            (parse("Hyper+KeyT").unwrap(), "taken".to_owned()),
        ];
        assert_eq!(refused_leaders(&refused, &triggers), ["hyper"]);
        let tap = [(parse("Tab").unwrap(), "taken".to_owned())];
        assert_eq!(refused_leaders(&tap, &triggers), ["tap"]);
        assert!(refused_leaders(&[], &triggers).is_empty());
    }

    #[test]
    fn saving_is_refused_only_for_a_shortcut_that_was_not_already_refused() {
        let refused = |key: &str| (parse(key).unwrap(), "taken".to_owned());
        let both = [refused("Hyper+KeyW"), refused("Control+Alt+KeyT")];
        let before = [
            trigger("Hyper+KeyW", TriggerMode::Shortcut),
            trigger("Tab", TriggerMode::Tap),
        ];
        assert_eq!(newly_refused(&both, &before), both[1..]);
        assert!(newly_refused(&both[..1], &before).is_empty());
    }

    #[test]
    fn every_suggestion_parses() {
        for text in suggestions() {
            assert!(parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn recording_and_legacy_spellings_share_an_identity() {
        assert_eq!(
            parse("Control+Alt+KeyK").unwrap().id(),
            parse("Option+Ctrl+K").unwrap().id()
        );
    }

    #[test]
    fn hyper_is_all_four_modifiers() {
        assert_eq!(expand_hyper("Hyper+KeyK"), "Control+Alt+Shift+Super+KeyK");
        assert_eq!(
            parse("Hyper+KeyK").unwrap().id(),
            parse("Control+Alt+Shift+Super+KeyK").unwrap().id()
        );
        assert_ne!(
            parse("Hyper+KeyK").unwrap().id(),
            parse("Control+Alt+Shift+KeyK").unwrap().id()
        );
    }

    #[test]
    fn secure_hyper_bindings_match_active_modifier_set() {
        let triggers = vec![
            LeaderTrigger {
                key: "Hyper+KeyK".into(),
                mode: TriggerMode::Shortcut,
                path: vec!["hyper-k".into()],
                hold_ms: 300,
            },
            LeaderTrigger {
                key: "Control+Alt+Super+KeyJ".into(),
                mode: TriggerMode::Shortcut,
                path: vec!["meh-j".into()],
                hold_ms: 300,
            },
            LeaderTrigger {
                key: "Alt+Space".into(),
                mode: TriggerMode::Shortcut,
                path: vec!["alt-space".into()],
                hold_ms: 300,
            },
        ];
        assert_eq!(
            secure_hyper_bindings(&triggers, true),
            vec![SecureHyperBinding {
                key: Code::KeyK,
                extra_shift: false,
                path: vec!["hyper-k".into()],
            }]
        );
        assert_eq!(
            secure_hyper_bindings(&triggers, false),
            vec![
                SecureHyperBinding {
                    key: Code::KeyK,
                    extra_shift: true,
                    path: vec!["hyper-k".into()],
                },
                SecureHyperBinding {
                    key: Code::KeyJ,
                    extra_shift: false,
                    path: vec!["meh-j".into()],
                },
            ]
        );
    }

    #[test]
    fn a_hyper_cut_uses_the_key_that_types_it_and_a_recorded_shortcut_stays_put() {
        let french = |name: &str| match name {
            "A" => Some("Q"),
            "M" => Some("Semicolon"),
            _ => None,
        };
        let cut = |key: &str| LeaderTrigger {
            path: vec!["hyper".into(), "a".into()],
            ..trigger(key, TriggerMode::Shortcut)
        };
        for (key, registered) in [
            ("Hyper+KeyA", "Hyper+KeyQ"),
            ("Control+Alt+Super+KeyM", "Control+Alt+Super+Semicolon"),
            ("Hyper+KeyE", "Hyper+KeyE"),
            ("Hyper+Digit1", "Hyper+Digit1"),
            ("Hyper+F5", "Hyper+F5"),
        ] {
            assert_eq!(shortcut_at(&cut(key), french), parse(registered), "{key}");
        }
        let recorded = trigger("Control+Alt+KeyA", TriggerMode::Shortcut);
        assert_eq!(shortcut_at(&recorded, french), parse(&recorded.key));
    }

    #[test]
    fn nonsense_is_refused_with_a_message() {
        assert!(parse("Banana+").unwrap_err().contains("Banana+"));
    }
}
