#[cfg(any(target_os = "linux", target_os = "windows"))]
mod desktop;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::REPLAY_TAG;
#[cfg(any(test, target_os = "macos", target_os = "windows"))]
mod typing;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::REPLAY_TAG;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
pub(crate) use wayland::{helper_connected, helper_keys};
#[cfg(target_os = "linux")]
pub(crate) use x11::{enable_detectable_repeat, watch_keymap};

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::Code;
#[cfg(target_os = "linux")]
use tauri_plugin_global_shortcut::Shortcut;

use super::model::{LeaderTrigger, TriggerMode, native_code};
use super::{LeaderState, TRIGGER_STATUS_EVENT, activate_native, choose_native, lock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Hold {
    #[default]
    Nothing,
    FromAPaste,
    Everything,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    Macos,
    Windows,
    X11,
    Wayland,
}

pub fn session_from(wayland: bool) -> Session {
    if cfg!(target_os = "macos") {
        Session::Macos
    } else if cfg!(target_os = "windows") {
        Session::Windows
    } else if wayland {
        Session::Wayland
    } else {
        Session::X11
    }
}

pub fn session() -> Session {
    static SESSION: std::sync::OnceLock<Session> = std::sync::OnceLock::new();
    *SESSION.get_or_init(|| session_from(crate::wayland::wayland_session()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HyperRuntime {
    pub key: super::hyper::HyperKey,
    pub quick_press: super::hyper::QuickPress,
    pub include_shift: bool,
    pub secure_input: bool,
}

#[derive(Default)]
struct Rules {
    bindings: HashMap<Code, LeaderTrigger>,
    chords: ChordMenus,
    version: u64,
    cancelled: u64,
    menu_changes: u64,
    paused: bool,
    menu_open: bool,
    hyper: Option<HyperRuntime>,
}

impl Rules {
    fn hold_generation(&self) -> u64 {
        self.cancelled - self.menu_changes
    }

    fn hyper_generation(&self) -> u64 {
        if cfg!(target_os = "linux") {
            self.cancelled
        } else {
            self.hold_generation()
        }
    }
}

#[derive(Clone, Default)]
pub struct NativeInput {
    rules: Arc<Mutex<Rules>>,
    capability: Arc<Mutex<Capability>>,
    caps_recorder: Arc<std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>>,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    typing: Arc<typing::Typing>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    desktop_menu: Arc<desktop::DesktopMenu>,
    #[cfg(target_os = "macos")]
    macos_waker: Arc<Mutex<Option<macos::RunLoopWaker>>>,
    #[cfg(target_os = "linux")]
    x11_applied: Arc<X11Applied>,
    #[cfg(target_os = "linux")]
    x11_waker: Arc<x11::Waker>,
    #[cfg(target_os = "linux")]
    x11_menu_keys: Arc<X11Keys>,
    #[cfg(target_os = "linux")]
    x11_hyper_keys: Arc<X11Keys>,
    #[cfg(target_os = "linux")]
    screen_locked: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(target_os = "windows")]
    windows_applied: Arc<WindowsApplied>,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct X11Applied {
    status: Mutex<X11Status>,
    changed: std::sync::Condvar,
}

#[cfg(target_os = "linux")]
#[derive(Clone, Default)]
struct X11Status {
    version: u64,
    refused: Vec<Code>,
    hyper_error: Option<String>,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct X11Keys {
    taken: Mutex<bool>,
    changed: std::sync::Condvar,
}

#[cfg(target_os = "linux")]
impl X11Keys {
    fn set(&self, taken: bool) {
        *lock(&self.taken) = taken;
        self.changed.notify_all();
    }

    fn given_back(&self, limit: Duration) -> bool {
        let (taken, _) = self
            .changed
            .wait_timeout_while(lock(&self.taken), limit, |taken| *taken)
            .unwrap_or_else(|p| p.into_inner());
        !*taken
    }
}

#[cfg(target_os = "linux")]
pub(super) struct Paused<'a>(Option<&'a NativeInput>);

#[cfg(target_os = "linux")]
impl Drop for Paused<'_> {
    fn drop(&mut self) {
        if let Some(input) = self.0 {
            input.pause(false);
        }
    }
}

#[cfg(target_os = "windows")]
#[derive(Default)]
struct WindowsApplied {
    menu_ready: std::sync::atomic::AtomicBool,
    #[cfg(feature = "desktop-tests")]
    simulated_unavailable: std::sync::atomic::AtomicBool,
    #[cfg(feature = "desktop-tests")]
    session_window: std::sync::atomic::AtomicUsize,
    version: Mutex<u64>,
    changed: std::sync::Condvar,
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Capability {
    pub available: bool,
    pub error: Option<String>,
}

impl NativeInput {
    pub(super) fn capability(&self) -> Capability {
        lock(&self.capability).clone()
    }

    pub(super) fn is_current(&self, generation: u64) -> bool {
        lock(&self.rules).cancelled == generation
    }

    pub(super) fn hold_is_current(&self, generation: u64) -> bool {
        lock(&self.rules).hold_generation() == generation
    }

    pub(super) fn triggers(&self) -> Vec<LeaderTrigger> {
        lock(&self.rules).bindings.values().cloned().collect()
    }

    pub(super) fn apply(&self, triggers: &[LeaderTrigger]) -> Result<(), String> {
        self.configure(triggers);
        #[cfg(target_os = "linux")]
        if session() == Session::X11 && self.capability().available {
            let (version, paused) = {
                let rules = lock(&self.rules);
                (rules.version, rules.paused)
            };
            if !paused {
                self.wait_for_x11(version)?;
            }
        }
        Ok(())
    }

    pub(super) fn refused(&self) -> Vec<super::shortcut::Refused> {
        #[cfg(target_os = "linux")]
        if self.capability().available {
            return lock(&self.x11_applied.status)
                .refused
                .iter()
                .map(|&code| {
                    let error = format!(
                        "Could not capture {code}. Check for a desktop binding or choose a shortcut."
                    );
                    (Shortcut::new(None, code), error)
                })
                .collect();
        }
        Vec::new()
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn refuse_in_x11(&self, keys: &[Code]) {
        lock(&self.capability).available = true;
        *lock(&self.x11_applied.status) = X11Status {
            version: u64::MAX,
            refused: keys.to_vec(),
            hyper_error: None,
        };
    }

    #[cfg(target_os = "linux")]
    fn wait_for_x11(&self, version: u64) -> Result<X11Status, String> {
        let applied = &self.x11_applied;
        let (status, _) = applied
            .changed
            .wait_timeout_while(lock(&applied.status), Duration::from_secs(1), |status| {
                status.version < version
            })
            .unwrap_or_else(|p| p.into_inner());
        if status.version < version {
            return Err("X11 did not finish updating keyboard capture.".into());
        }
        Ok(status.clone())
    }

    fn wake_native(&self) {
        #[cfg(target_os = "macos")]
        if let Some(waker) = lock(&self.macos_waker).as_ref() {
            waker.wake();
        }
        #[cfg(target_os = "linux")]
        self.x11_waker.wake();
    }

    pub(super) fn configure(&self, triggers: &[LeaderTrigger]) {
        let bindings = triggers
            .iter()
            .filter(|trigger| trigger.mode != TriggerMode::Shortcut)
            .filter_map(|trigger| Some((native_code(&trigger.key)?, trigger.clone())))
            .collect();
        let changed = {
            let mut rules = lock(&self.rules);
            if rules.bindings != bindings {
                rules.bindings = bindings;
                rules.version += 1;
                rules.cancelled += 1;
                true
            } else {
                false
            }
        };
        if changed {
            self.wake_native();
        }
    }

    pub(super) fn set_chords(&self, chords: ChordMenus) {
        lock(&self.rules).chords = chords;
    }

    pub(super) fn pause(&self, paused: bool) {
        let changed = {
            let mut rules = lock(&self.rules);
            if paused != rules.paused {
                rules.paused = paused;
                rules.version += 1;
                rules.cancelled += 1;
                true
            } else {
                false
            }
        };
        if changed {
            self.wake_native();
        }
    }

    #[cfg(target_os = "linux")]
    pub(super) fn paused_on_x11(&self) -> Paused<'_> {
        if lock(&self.rules).paused {
            return Paused(None);
        }
        self.pause(true);
        let version = lock(&self.rules).version;
        let _ = self.wait_for_x11(version);
        Paused(Some(self))
    }

    #[cfg(target_os = "linux")]
    pub(super) fn end_hold_on_x11(&self) {
        if !self.capability().available {
            return;
        }
        let version = {
            let mut rules = lock(&self.rules);
            rules.version += 1;
            rules.cancelled += 1;
            rules.version
        };
        self.wake_native();
        let _ = self.wait_for_x11(version);
    }

    #[cfg(target_os = "linux")]
    pub(super) fn menu_keys_given_back(&self, limit: Duration) -> bool {
        self.x11_menu_keys.given_back(limit)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn hyper_let_go(&self, limit: Duration) -> bool {
        self.x11_hyper_keys.given_back(limit)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn left_shift_is_hyper(&self) -> bool {
        lock(&self.rules)
            .hyper
            .is_some_and(|hyper| hyper.key == super::hyper::HyperKey::LeftShift)
    }

    pub(super) fn set_hyper(&self, config: Option<HyperRuntime>) -> u64 {
        let (version, changed) = {
            let mut rules = lock(&self.rules);
            if rules.hyper != config {
                rules.hyper = config;
                rules.version += 1;
                rules.cancelled += 1;
                (rules.version, true)
            } else {
                (rules.version, false)
            }
        };
        if changed {
            self.wake_native();
        }
        version
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn apply_hyper(&self, config: Option<HyperRuntime>) -> Result<(), String> {
        let _version = self.set_hyper(config);
        #[cfg(target_os = "linux")]
        if session() == Session::X11
            && self.capability().available
            && let Some(error) = self.wait_for_x11(_version)?.hyper_error
        {
            return Err(error);
        }
        #[cfg(target_os = "windows")]
        if self.capability().available {
            let applied = &self.windows_applied;
            let (version, _) = applied
                .changed
                .wait_timeout_while(lock(&applied.version), Duration::from_secs(1), |version| {
                    *version < _version
                })
                .unwrap_or_else(|p| p.into_inner());
            if *version < _version {
                return Err("Windows did not finish updating keyboard capture.".into());
            }
        }
        Ok(())
    }

    /// Opens the menu with its capture, or with `None` when it has to take focus.
    /// X11 opens it later, on the main thread, once the keyboard is free.
    pub(super) fn capture_menu<R: tauri::Runtime>(
        &self,
        overlay: &tauri::WebviewWindow<R>,
        open: impl FnOnce(Option<u64>) + Send + 'static,
    ) {
        #[cfg(target_os = "linux")]
        if session() == Session::X11
            && self.capability().available
            && let Some(window) = x11::menu_window(overlay)
        {
            x11::capture_menu(self, overlay.app_handle().clone(), window, open);
            return;
        }
        #[cfg(target_os = "windows")]
        let capture = self
            .capability()
            .available
            .then(|| windows::capture_menu(self, overlay))
            .flatten();
        #[cfg(not(target_os = "windows"))]
        let (_, capture) = (overlay, None);
        open(capture);
    }

    /// A captured menu swallows every key, so a shortcut that arrives while one is
    /// open or waiting is an auto-repeat. Some virtual displays repeat a held key by
    /// releasing it, which makes X11 report its shortcut again.
    pub(super) fn repeats_shortcut(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.desktop_menu
                .current()
                .is_some_and(|menu| menu.capture != desktop::Capture::Closing)
        }
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// Whether the keys of the saved leaders are captured by now.
    #[cfg(all(
        any(target_os = "linux", target_os = "windows"),
        feature = "desktop-tests"
    ))]
    pub(super) fn ready(&self) -> bool {
        let version = {
            let rules = lock(&self.rules);
            if rules.bindings.is_empty() {
                return false;
            }
            rules.version
        };
        #[cfg(target_os = "linux")]
        let applied = lock(&self.x11_applied.status).version;
        #[cfg(target_os = "windows")]
        let applied = *lock(&self.windows_applied.version);
        self.capability().available && applied >= version
    }

    pub(super) fn capture_active(&self, id: u64) -> bool {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        {
            self.desktop_menu.current().is_some_and(|menu| {
                menu.id == id && matches!(menu.capture, desktop::Capture::Active { .. })
            })
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = id;
            false
        }
    }

    #[cfg(all(target_os = "windows", feature = "desktop-tests"))]
    pub(crate) fn simulate_session_change(&self, locked: bool) -> Result<(), String> {
        windows::simulate_session_change(self, locked)
    }

    #[cfg(all(target_os = "windows", feature = "desktop-tests"))]
    pub(super) fn simulate_capture_unavailable(&self) {
        windows::simulate_capture_unavailable(self);
    }

    #[cfg(all(
        any(target_os = "linux", target_os = "windows"),
        feature = "desktop-tests"
    ))]
    pub(super) fn capture_state(&self) -> serde_json::Value {
        serde_json::json!(self.desktop_menu.current().map(|menu| format!("{menu:?}")))
    }

    pub(super) fn close_capture(&self, id: u64) -> Option<usize> {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        {
            self.desktop_menu.close(id)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = id;
            None
        }
    }

    pub(super) fn has_desktop_menu(&self) -> bool {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        {
            self.desktop_menu.current().is_some()
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        false
    }

    pub(super) fn menu(&self, open: bool) {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if !open {
            self.desktop_menu.clear();
        }
        {
            let mut rules = lock(&self.rules);
            rules.menu_open = open;
            rules.cancelled += 1;
            rules.menu_changes += 1;
        }
        self.wake_native();
    }

    /// Drops a menu that is still waiting for the keyboard. An open one stays.
    pub(super) fn drop_waiting_menu(&self) {
        #[cfg(target_os = "linux")]
        if self
            .desktop_menu
            .current()
            .is_some_and(|menu| menu.capture == desktop::Capture::Pending)
        {
            self.menu(false);
        }
    }

    #[cfg(target_os = "linux")]
    fn request_desktop_menu(&self, window: usize, opening: desktop::Opening) -> u64 {
        let id = self.desktop_menu.request(window, opening);
        self.x11_waker.wake();
        id
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn request_menu(&self) {
        self.request_desktop_menu(1, Box::new(|_| {}));
    }

    pub(super) fn open_held_menu(&self) {
        lock(&self.rules).menu_open = true;
    }

    pub(super) fn menu_is_open(&self) -> bool {
        lock(&self.rules).menu_open
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn hold_typing(app: &AppHandle, hold: Hold) -> bool {
    let input = &app.state::<LeaderState>().native;
    if hold != Hold::Nothing && !input.capability().available {
        return false;
    }
    input.typing.set(hold, Instant::now());
    input.wake_native();
    true
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn a_paste_waits(app: &AppHandle) -> bool {
    app.state::<LeaderState>().native.typing.paste_waits()
}

#[derive(Clone)]
struct Driver {
    input: NativeInput,
    activate: Arc<dyn Fn(Vec<String>, u64, bool) + Send + Sync>,
    choose: Arc<dyn Fn(Vec<String>, String, u64) + Send + Sync>,
    notify: Arc<dyn Fn() + Send + Sync>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    menu_input: Arc<dyn Fn(u64, desktop::MenuInput) + Send + Sync>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    menu_close: Arc<dyn Fn(u64) + Send + Sync>,
    #[cfg(target_os = "macos")]
    secure_input: Arc<dyn Fn(bool) + Send + Sync>,
}

impl Driver {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn close_menu(&self, id: u64) {
        if self.input.desktop_menu.close(id).is_some() {
            (self.menu_close)(id);
        }
    }

    fn capability(&self, available: bool, error: Option<String>) {
        let next = Capability { available, error };
        let changed = {
            let mut current = lock(&self.input.capability);
            if *current == next {
                false
            } else {
                *current = next;
                true
            }
        };
        if changed {
            (self.notify)();
        }
    }

    fn event(&self, gate: &mut InputGate, event: KeyEvent) -> (Response, u64) {
        let rules = lock(&self.input.rules);
        gate.sync(&rules);
        let binding = if rules.paused || rules.menu_open {
            None
        } else {
            event.code.and_then(|code| rules.bindings.get(&code))
        };
        let response = gate.decide_with(event, binding, &rules.chords, Instant::now());
        let generation = rules.cancelled;
        let hold_generation = rules.hold_generation();
        drop(rules);
        if let Some((path, key)) = gate.chosen.take() {
            (self.choose)(path, key, hold_generation);
        }
        (response, generation)
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn hyper_config(&self) -> Option<HyperRuntime> {
        lock(&self.input.rules).hyper
    }

    #[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn hyper_event(
        &self,
        gate: &mut HyperGate,
        hyper_key: bool,
        down: bool,
        repeat: bool,
        expected_generation: Option<u64>,
    ) -> (HyperResponse, u64) {
        let rules = lock(&self.input.rules);
        gate.sync_cancel(rules.hyper_generation());
        gate.sync_menu(rules.menu_changes, rules.menu_open);
        if expected_generation.is_some_and(|expected| expected != rules.hyper_generation()) {
            return (HyperResponse::Pass, rules.cancelled);
        }
        let Some(config) = rules.hyper else {
            return (HyperResponse::Pass, rules.cancelled);
        };
        let binding = if rules.paused || rules.menu_open {
            None
        } else {
            rules
                .bindings
                .get(&Code::CapsLock)
                .filter(|trigger| trigger.mode == TriggerMode::Tap)
        };
        if rules.paused
            && hyper_key
            && !down
            && config.key == super::hyper::HyperKey::CapsLock
            && gate.end_solo()
        {
            let generation = rules.cancelled;
            drop(rules);
            if let Some(record) = self.input.caps_recorder.get() {
                record();
            }
            return (
                HyperResponse::Consume {
                    tap: HyperTap::None,
                },
                generation,
            );
        }
        (
            gate.decide_at(hyper_key, down, repeat, binding, config, Instant::now()),
            rules.cancelled,
        )
    }

    fn expire(&self, gate: &mut InputGate) -> (Option<Vec<String>>, u64) {
        let generation = {
            let rules = lock(&self.input.rules);
            gate.sync(&rules);
            rules.cancelled
        };
        (gate.expire(Instant::now()), generation)
    }

    #[cfg(any(test, target_os = "macos", target_os = "windows"))]
    fn tick(&self, gate: &mut InputGate) {
        let (path, generation) = self.expire(gate);
        if let Some(path) = path {
            (self.activate)(path, generation, cfg!(target_os = "macos"));
        }
    }

    fn open(&self, path: Option<Vec<String>>, generation: u64) {
        if let Some(path) = path {
            (self.activate)(path, generation, false);
        }
    }
}

pub fn start(app: &AppHandle) {
    let input = app.state::<LeaderState>().native.clone();
    let on_caps_lock = app.clone();
    let _ = input.caps_recorder.set(Box::new(move || {
        let _ = on_caps_lock.emit(super::CAPS_LOCK_EVENT, ());
    }));
    let on_activate = app.clone();
    let on_change = app.clone();
    let on_choose = app.clone();
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let on_menu_input = app.clone();
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let on_menu_close = app.clone();
    #[cfg(target_os = "macos")]
    let on_secure = app.clone();
    let driver = Driver {
        input,
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        menu_input: Arc::new(move |id, event| {
            let app = on_menu_input.clone();
            let _ = on_menu_input.run_on_main_thread(move || {
                let input = &app.state::<LeaderState>().native;
                if input.capture_active(id)
                    && let Some(overlay) = app.get_webview_window(super::OVERLAY)
                {
                    let key = matches!(event, desktop::MenuInput::Key { .. });
                    let event = super::lock(&app.state::<LeaderState>().opened)
                        .as_mut()
                        .map_or_else(
                            || serde_json::json!({ "capture": id, "input": event }),
                            |opened| opened.record(id, &event, key),
                        );
                    let _ = overlay.emit(super::NATIVE_INPUT_EVENT, event);
                }
            });
        }),
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        menu_close: Arc::new(move |id| {
            let app = on_menu_close.clone();
            let _ = on_menu_close.run_on_main_thread(move || {
                if app
                    .state::<LeaderState>()
                    .native
                    .desktop_menu
                    .is_closing(id)
                {
                    super::dismiss_now(&app);
                }
            });
        }),
        activate: Arc::new(move |path, generation, held| {
            let app = on_activate.clone();
            let _ = on_activate
                .run_on_main_thread(move || activate_native(&app, &path, generation, held));
        }),
        choose: Arc::new(move |path, key, generation| {
            let app = on_choose.clone();
            let _ =
                on_choose.run_on_main_thread(move || choose_native(&app, path, key, generation));
        }),
        notify: Arc::new(move || {
            let _ = on_change.emit(TRIGGER_STATUS_EVENT, ());
        }),
        #[cfg(target_os = "macos")]
        secure_input: Arc::new(move |active| {
            super::shortcut::set_secure_input_active(&on_secure, active);
        }),
    };
    #[cfg(target_os = "linux")]
    if session() == Session::Wayland {
        let main_thread = app.clone();
        let heartbeat = wayland::Heartbeat::new(move |beat| {
            let _ = main_thread.run_on_main_thread(beat);
        });
        wayland::start(driver, heartbeat);
    } else {
        x11::start(driver);
    }
    #[cfg(target_os = "macos")]
    macos::start(driver);
    #[cfg(target_os = "windows")]
    windows::start(driver);
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    driver.capability(
        false,
        Some("This system does not support native key capture.".into()),
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    Key,
    Shift,
    Modifier,
}

#[derive(Debug, Clone, Copy)]
struct KeyEvent {
    key: u32,
    kind: KeyKind,
    code: Option<Code>,
    down: bool,
    repeat: bool,
    injected: bool,
    modified: bool,
    text: Option<char>,
    modified_text: Option<char>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    Pass,
    Defer,
    Consume,
    Replay,
}

#[derive(Debug, PartialEq, Eq)]
struct Response {
    decision: Decision,
    open: Option<Vec<String>>,
}

impl From<Decision> for Response {
    fn from(decision: Decision) -> Self {
        Self {
            decision,
            open: None,
        }
    }
}

pub(super) type ChordMenus = HashMap<Vec<String>, HashSet<String>>;

struct Pending {
    key: u32,
    deadline: Option<Instant>,
    opens_on_tap: bool,
    types: bool,
    shifted: bool,
    pointer_used: bool,
    app_has_key: bool,
    path: Vec<String>,
}

impl Pending {
    fn held_long_enough(&self, now: Instant) -> bool {
        self.deadline.is_none_or(|deadline| now >= deadline)
    }

    fn takes_cuts(&self, now: Instant) -> bool {
        !self.types || self.held_long_enough(now)
    }
}

struct Holding {
    key: u32,
    app_has_key: bool,
    root: Vec<String>,
    path: Vec<String>,
    in_menu: bool,
    yielded: bool,
}

impl Holding {
    fn new(pending: Pending, in_menu: bool) -> Self {
        Self {
            key: pending.key,
            app_has_key: pending.app_has_key,
            root: pending.path.clone(),
            path: pending.path,
            in_menu,
            yielded: false,
        }
    }

    fn choose(&mut self, menus: &ChordMenus, key: String) -> (Vec<String>, String) {
        let mut next = self.path.clone();
        next.push(key.clone());
        let path = if menus.contains_key(&next) {
            self.in_menu = true;
            std::mem::replace(&mut self.path, next)
        } else {
            std::mem::replace(&mut self.path, self.root.clone())
        };
        (path, key)
    }
}

#[derive(Default)]
struct InputGate {
    pending: Option<Pending>,
    down: HashSet<u32>,
    swallowed: HashSet<u32>,
    holding: Option<Holding>,
    chosen: Option<(Vec<String>, String)>,
    menu_keys: HashSet<u32>,
    menu_open: bool,
    menu_changes: u64,
    cancelled: u64,
}

fn chord_key(menus: &ChordMenus, path: &[String], event: KeyEvent) -> Option<String> {
    let keys = menus.get(path)?;
    [event.text, event.modified_text]
        .into_iter()
        .flatten()
        .map(|key| key.to_string())
        .find(|key| keys.contains(key))
}

impl InputGate {
    #[cfg(test)]
    fn decide(
        &mut self,
        event: KeyEvent,
        binding: Option<&LeaderTrigger>,
        now: Instant,
    ) -> Response {
        self.decide_with(event, binding, &ChordMenus::new(), now)
    }

    fn decide_with(
        &mut self,
        event: KeyEvent,
        binding: Option<&LeaderTrigger>,
        menus: &ChordMenus,
        now: Instant,
    ) -> Response {
        use Decision::{Consume, Defer, Pass, Replay};
        if event.injected {
            return Pass.into();
        }
        if let Some(holding) = &mut self.holding {
            if holding.key == event.key {
                let decision = if holding.app_has_key { Pass } else { Consume };
                if !event.down {
                    self.down.remove(&event.key);
                    self.holding = None;
                }
                return decision.into();
            }
            let fresh = event.down
                && !event.repeat
                && !self.down.contains(&event.key)
                && !self.swallowed.contains(&event.key);
            if fresh
                && !holding.yielded
                && let Some(key) = chord_key(menus, &holding.path, event)
            {
                self.down.insert(event.key);
                self.swallowed.insert(event.key);
                self.chosen = Some(holding.choose(menus, key));
                return Consume.into();
            }
            if holding.in_menu && fresh && event.kind != KeyKind::Shift {
                holding.yielded = true;
            }
        }
        if self.menu_keys.contains(&event.key) {
            if !event.repeat {
                self.menu_keys.remove(&event.key);
            }
            if !self.menu_open && (event.repeat || !event.down) {
                self.down.remove(&event.key);
                return Consume.into();
            }
        }

        let alone = self.down.is_empty() && self.swallowed.is_empty();
        let repeat = if event.down {
            !self.down.insert(event.key) || event.repeat
        } else {
            self.down.remove(&event.key);
            false
        };
        if self.swallowed.contains(&event.key) {
            if !event.down {
                self.swallowed.remove(&event.key);
            }
            return Consume.into();
        }
        if let Some(pending) = &mut self.pending {
            if pending.key == event.key {
                if event.down {
                    return if pending.app_has_key { Pass } else { Consume }.into();
                }
                let Some(pending) = self.pending.take() else {
                    return Pass.into();
                };
                if pending.app_has_key {
                    return Pass.into();
                }
                let opens = pending.opens_on_tap || pending.held_long_enough(now);
                return if opens && !pending.shifted && !pending.pointer_used {
                    Response {
                        decision: Consume,
                        open: Some(pending.path),
                    }
                } else {
                    Replay.into()
                };
            }
            if event.kind == KeyKind::Shift && !pending.types {
                if event.down {
                    pending.shifted = true;
                    pending.deadline = None;
                    return Pass.into();
                }
                if pending.shifted && !pending.app_has_key {
                    self.pending = None;
                    return Replay.into();
                }
            }
            if event.down && !repeat {
                if pending.takes_cuts(now)
                    && let Some(key) = chord_key(menus, &pending.path, event)
                {
                    let Some(pending) = self.pending.take() else {
                        return Pass.into();
                    };
                    self.swallowed.insert(event.key);
                    let mut holding = Holding::new(pending, false);
                    self.chosen = Some(holding.choose(menus, key));
                    self.holding = Some(holding);
                    return Consume.into();
                }
                let app_has_key = pending.app_has_key;
                self.pending = None;
                return if app_has_key { Pass } else { Replay }.into();
            }
        }
        if self.menu_open && event.down && !repeat && event.kind == KeyKind::Key {
            self.menu_keys.insert(event.key);
        }
        if !event.down || repeat || event.modified {
            return Pass.into();
        }
        let modifier = binding.is_some_and(LeaderTrigger::on_right_modifier);
        if let Some(binding) = binding.filter(|_| alone || modifier) {
            let deadline = (binding.mode == TriggerMode::Hold)
                .then(|| now + Duration::from_millis(binding.hold_ms));
            self.pending = Some(Pending {
                key: event.key,
                deadline,
                opens_on_tap: modifier,
                types: binding.on_typing_key(),
                shifted: false,
                pointer_used: false,
                app_has_key: false,
                path: binding.path.clone(),
            });
            return Defer.into();
        }
        Pass.into()
    }

    #[cfg(any(test, target_os = "macos"))]
    fn reads_text(&self, down: bool, repeat: bool) -> bool {
        down && !repeat && (self.pending.is_some() || self.holding.is_some())
    }

    #[cfg(any(test, target_os = "macos", target_os = "windows"))]
    fn reconcile_down(&mut self, mut is_down: impl FnMut(u32) -> bool) {
        if self.pending.is_none() && !self.down.is_empty() {
            self.down.retain(|&key| is_down(key));
        }
    }

    #[cfg(target_os = "macos")]
    fn resume(&mut self, is_down: impl Fn(u32) -> bool) -> bool {
        self.down.retain(|&key| is_down(key));
        self.reconcile_taken(&is_down);
        self.pending
            .take_if(|pending| !is_down(pending.key))
            .is_some()
    }

    #[cfg(target_os = "macos")]
    fn reconcile_taken(&mut self, is_down: impl Fn(u32) -> bool) {
        self.swallowed.retain(|&key| is_down(key));
        self.holding.take_if(|holding| !is_down(holding.key));
    }

    #[cfg(any(test, target_os = "macos", target_os = "windows"))]
    fn update_deferred<E>(
        &self,
        decision: Decision,
        deferred: &mut Option<E>,
        original: impl FnOnce() -> E,
    ) -> Option<E> {
        match decision {
            Decision::Defer => *deferred = Some(original()),
            Decision::Replay => return deferred.take(),
            Decision::Pass | Decision::Consume if self.pending.is_none() => *deferred = None,
            Decision::Pass | Decision::Consume => {}
        }
        None
    }

    #[cfg(target_os = "macos")]
    fn next_deadline(&self) -> Option<Instant> {
        self.opening()?.deadline
    }

    fn opening(&self) -> Option<&Pending> {
        self.pending
            .as_ref()
            .filter(|pending| !pending.pointer_used)
    }

    #[cfg(any(test, target_os = "macos", target_os = "windows"))]
    fn pointer_used(&mut self) -> bool {
        self.pending.as_mut().is_some_and(|pending| {
            pending.pointer_used = true;
            !std::mem::replace(&mut pending.app_has_key, true)
        })
    }

    #[cfg(any(test, target_os = "linux"))]
    fn pointer_used_with_keyboard_held(&mut self) -> bool {
        if let Some(pending) = &mut self.pending {
            pending.pointer_used = true;
        }
        self.pending.take_if(|pending| pending.types).is_some()
    }

    fn expire(&mut self, now: Instant) -> Option<Vec<String>> {
        let deadline = self.opening()?.deadline?;
        if now < deadline {
            return None;
        }
        let pending = self.pending.take()?;
        let path = pending.path.clone();
        self.holding = Some(Holding::new(pending, true));
        Some(path)
    }

    fn sync(&mut self, rules: &Rules) {
        self.sync_cancel(rules.hold_generation());
        self.sync_menu(rules.menu_changes, rules.menu_open);
    }

    fn sync_menu(&mut self, changes: u64, open: bool) {
        self.menu_open = cfg!(target_os = "macos") && open;
        if self.menu_changes == changes {
            return;
        }
        self.menu_changes = changes;
        self.down.clear();
        if let Some(holding) = &mut self.holding {
            holding.path = holding.root.clone();
            holding.in_menu = open;
            holding.yielded = open;
        }
        self.drop_pending();
    }

    fn sync_cancel(&mut self, version: u64) {
        if self.cancelled != version {
            self.cancelled = version;
            self.down.clear();
            self.chosen = None;
            if let Some(holding) = self.holding.take()
                && !holding.app_has_key
            {
                self.swallowed.insert(holding.key);
            }
            self.drop_pending();
        }
    }

    fn drop_pending(&mut self) {
        if let Some(pending) = self.pending.take()
            && !pending.app_has_key
        {
            self.swallowed.insert(pending.key);
        }
    }
}

#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
const QUICK_PRESS_MAX: Duration = Duration::from_millis(300);

#[derive(Debug, PartialEq, Eq)]
#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
enum HyperTap {
    None,
    OpenLeader(Vec<String>),
    SendEscape,
    ToggleCapsLock,
}

#[derive(Debug, PartialEq, Eq)]
#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
enum HyperResponse {
    Pass,
    Consume {
        tap: HyperTap,
    },
    Chord {
        include_shift: bool,
        strip_right_control: bool,
    },
}

#[derive(Default)]
#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
struct HyperGate {
    held: bool,
    chorded: bool,
    yielded: bool,
    stale: bool,
    pressed_at: Option<Instant>,
    menu_changes: u64,
    cancelled: u64,
}

#[cfg(any(test, target_os = "macos", target_os = "windows", target_os = "linux"))]
impl HyperGate {
    fn decide_at(
        &mut self,
        hyper_key: bool,
        down: bool,
        repeat: bool,
        binding: Option<&LeaderTrigger>,
        config: HyperRuntime,
        now: Instant,
    ) -> HyperResponse {
        use super::hyper::{HyperKey, QuickPress};
        if !hyper_key {
            if self.held && !self.yielded && (self.chorded || (down && !repeat)) {
                self.chorded = true;
                return HyperResponse::Chord {
                    include_shift: config.include_shift,
                    strip_right_control: config.secure_input,
                };
            }
            return HyperResponse::Pass;
        }
        if down {
            if !repeat && !self.held {
                self.held = true;
                self.chorded = false;
                self.yielded = false;
                self.stale = false;
                self.pressed_at = Some(now);
            }
            return HyperResponse::Consume {
                tap: HyperTap::None,
            };
        }
        let solo = self.held && !self.chorded && !self.stale;
        let quick = self
            .pressed_at
            .is_some_and(|at| now.saturating_duration_since(at) <= QUICK_PRESS_MAX);
        self.held = false;
        self.chorded = false;
        self.stale = false;
        self.pressed_at = None;
        let tap = if !solo {
            HyperTap::None
        } else {
            match config.quick_press {
                QuickPress::Escape if quick => HyperTap::SendEscape,
                QuickPress::CapsLock if quick => HyperTap::ToggleCapsLock,
                QuickPress::None if quick && config.key == HyperKey::CapsLock => binding
                    .map(|trigger| HyperTap::OpenLeader(trigger.path.clone()))
                    .unwrap_or(HyperTap::None),
                _ => HyperTap::None,
            }
        };
        HyperResponse::Consume { tap }
    }

    fn end_solo(&mut self) -> bool {
        let solo = self.held && !self.chorded && !self.stale;
        if solo {
            self.held = false;
            self.pressed_at = None;
        }
        solo
    }

    #[cfg(any(test, target_os = "macos", target_os = "linux"))]
    fn reconcile_held(&mut self, still_down: bool) {
        if self.held && !still_down {
            self.held = false;
            self.chorded = false;
            self.stale = false;
            self.pressed_at = None;
        }
    }

    fn sync_menu(&mut self, changes: u64, open: bool) {
        if self.menu_changes != changes {
            self.menu_changes = changes;
            self.chorded = self.held;
            self.yielded = self.held && open;
        }
    }

    fn sync_cancel(&mut self, version: u64) {
        if self.cancelled != version {
            self.cancelled = version;
            if self.held {
                self.held = false;
                self.stale = true;
                self.pressed_at = None;
            }
        }
    }
}

#[cfg(all(unix, any(test, target_os = "linux")))]
pub(crate) fn wait_readable<const N: usize>(fds: [std::os::fd::RawFd; N], limit: Duration) -> bool {
    let mut waited = fds.map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    let limit = i32::try_from(limit.as_millis()).unwrap_or(i32::MAX);
    (unsafe { libc::poll(waited.as_mut_ptr(), N as libc::nfds_t, limit) }) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_wait_on_a_socket_ends_when_it_can_be_read_or_at_its_limit() {
        use std::io::Write;
        use std::os::fd::AsRawFd;

        let (mut sender, receiver) = std::os::unix::net::UnixStream::pair().unwrap();
        let limit = Duration::from_millis(40);
        let started = Instant::now();
        assert!(!wait_readable([receiver.as_raw_fd()], limit));
        assert!(started.elapsed() >= limit);

        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            sender.write_all(b"k").unwrap();
            sender
        });
        let started = Instant::now();
        assert!(wait_readable(
            [receiver.as_raw_fd()],
            Duration::from_secs(5)
        ));
        assert!(started.elapsed() < Duration::from_secs(4));
        drop(writer.join().unwrap());
        assert!(wait_readable([receiver.as_raw_fd()], Duration::ZERO));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn every_request_wakes_the_idle_x11_capture_thread() {
        let input = NativeInput::default();
        let woken = || {
            let woken = wait_readable([input.x11_waker.fd()], Duration::ZERO);
            input.x11_waker.clear();
            assert!(!wait_readable([input.x11_waker.fd()], Duration::ZERO));
            woken
        };
        let hyper = HyperRuntime {
            key: super::super::hyper::HyperKey::CapsLock,
            quick_press: super::super::hyper::QuickPress::None,
            include_shift: false,
            secure_input: false,
        };
        assert!(!woken());

        input.configure(&[trigger(TriggerMode::Tap)]);
        assert!(woken());
        input.configure(&[trigger(TriggerMode::Tap)]);
        assert!(!woken());
        input.pause(true);
        assert!(woken());
        input.set_hyper(Some(hyper));
        assert!(woken());
        input.menu(true);
        assert!(woken());
        input.request_desktop_menu(1, Box::new(|_| {}));
        assert!(woken());
        input.menu(false);
        input.menu(false);
        assert!(woken());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn wayland_is_told_apart_from_x11() {
        let session = |variables: &[(&str, &str)]| {
            session_from(crate::wayland::wayland_session_from(|name| {
                variables
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_owned())
            }))
        };
        assert_eq!(
            session(&[("WAYLAND_DISPLAY", "wayland-0")]),
            Session::Wayland
        );
        assert_eq!(
            session(&[("XDG_SESSION_TYPE", "wayland")]),
            Session::Wayland
        );
        assert_eq!(session(&[("WAYLAND_SOCKET", "0")]), Session::Wayland);
        assert_eq!(session(&[("XDG_SESSION_TYPE", "x11")]), Session::X11);
        assert_eq!(session(&[("WAYLAND_DISPLAY", "")]), Session::X11);
        assert_eq!(session(&[("WAYLAND_SOCKET", "")]), Session::X11);
    }

    fn key(key: u32, down: bool) -> KeyEvent {
        KeyEvent {
            key,
            kind: KeyKind::Key,
            code: Some(Code::Tab),
            down,
            repeat: false,
            injected: false,
            modified: false,
            text: None,
            modified_text: None,
        }
    }

    fn trigger(mode: TriggerMode) -> LeaderTrigger {
        LeaderTrigger {
            key: "Tab".into(),
            mode,
            path: vec!["a".into()],
            hold_ms: 300,
        }
    }

    fn typing(key: u32, down: bool, text: char) -> KeyEvent {
        KeyEvent {
            code: None,
            modified: true,
            text: Some(text),
            ..super::tests::key(key, down)
        }
    }

    #[test]
    fn a_menu_key_pressed_while_the_trigger_is_held_chooses_it() {
        use Decision::{Consume, Defer, Pass, Replay};
        let mut gate = InputGate::default();
        let now = Instant::now();
        let tap = trigger(TriggerMode::Tap);
        let menus = [(tap.path.clone(), ["1".into(), "2".into()].into())].into();
        let decide =
            |gate: &mut InputGate, event| gate.decide_with(event, Some(&tap), &menus, now).decision;
        assert_eq!(decide(&mut gate, key(0, true)), Defer);
        assert_eq!(decide(&mut gate, typing(18, true, '1')), Consume);
        assert_eq!(gate.chosen.take(), Some((vec!["a".into()], "1".into())));
        assert_eq!(decide(&mut gate, typing(18, false, '1')), Consume);
        assert_eq!(decide(&mut gate, typing(19, true, '2')), Consume);
        assert_eq!(gate.chosen.take(), Some((vec!["a".into()], "2".into())));
        assert_eq!(decide(&mut gate, typing(19, false, '2')), Consume);
        assert_eq!(decide(&mut gate, typing(8, true, 'c')), Pass);
        assert_eq!(decide(&mut gate, typing(8, false, 'c')), Pass);
        let up = gate.decide_with(key(0, false), Some(&tap), &menus, now);
        assert_eq!(up, Consume.into());
        assert!(gate.holding.is_none() && gate.chosen.is_none());

        assert_eq!(decide(&mut gate, key(0, true)), Defer);
        assert_eq!(decide(&mut gate, typing(8, true, 'c')), Replay);
        assert!(gate.chosen.is_none());
    }

    #[test]
    fn a_held_space_or_tab_types_with_the_next_letter_until_its_hold_time_has_passed() {
        use Decision::{Consume, Defer, Pass, Replay};
        let start = Instant::now();
        let after = |millis| start + Duration::from_millis(millis);
        for name in ["Space", "Tab"] {
            let hold = LeaderTrigger {
                key: name.into(),
                ..trigger(TriggerMode::Hold)
            };
            let menus = [(hold.path.clone(), ["w".into()].into())].into();
            let mut gate = InputGate::default();
            for (event, millis, expected) in [
                (key(0, true), 0, Defer),
                (typing(13, true, 'w'), 40, Replay),
                (key(0, false), 60, Pass),
                (typing(13, false, 'w'), 90, Pass),
            ] {
                let response = gate.decide_with(event, Some(&hold), &menus, after(millis));
                assert_eq!(response, expected.into(), "{name} at {millis} ms");
                assert!(gate.chosen.is_none(), "{name} at {millis} ms");
            }

            let mut gate = InputGate::default();
            gate.decide_with(key(0, true), Some(&hold), &menus, start);
            let late = gate.decide_with(typing(13, true, 'w'), Some(&hold), &menus, after(300));
            assert_eq!(late, Consume.into(), "{name}");
            assert_eq!(gate.chosen, Some((hold.path.clone(), "w".into())), "{name}");
        }
    }

    #[test]
    fn a_held_key_that_types_nothing_runs_a_cut_straight_away() {
        let now = Instant::now();
        for name in ["F8", "MetaRight"] {
            let hold = LeaderTrigger {
                key: name.into(),
                ..trigger(TriggerMode::Hold)
            };
            let menus = [(hold.path.clone(), ["w".into()].into())].into();
            let mut gate = InputGate::default();
            gate.decide_with(key(0, true), Some(&hold), &menus, now);
            let response = gate.decide_with(typing(13, true, 'w'), Some(&hold), &menus, now);
            assert_eq!(response, Decision::Consume.into(), "{name}");
            assert_eq!(gate.chosen, Some((hold.path.clone(), "w".into())), "{name}");
        }
    }

    #[test]
    fn a_click_or_scroll_while_a_leader_waits_leaves_its_key_to_the_app() {
        let now = Instant::now();
        let late = now + Duration::from_secs(1);
        for mode in [TriggerMode::Tap, TriggerMode::Hold] {
            let leader = LeaderTrigger {
                mode,
                ..held_right_command()
            };
            let mut gate = InputGate::default();
            assert!(!gate.pointer_used());
            gate.decide(right_command(true), Some(&leader), now);
            assert!(gate.pointer_used());
            assert!(!gate.pointer_used());
            assert!(gate.expire(late).is_none());
            #[cfg(target_os = "macos")]
            assert_eq!(gate.next_deadline(), None);
            let up = gate.decide(right_command(false), Some(&leader), late);
            assert_eq!(up, Decision::Pass.into(), "{mode:?}");
            let next = gate.decide(right_command(true), Some(&leader), late);
            assert_eq!(next, Decision::Defer.into(), "{mode:?}");
        }
    }

    #[test]
    fn a_scroll_while_a_leader_is_held_keeps_its_cuts_running() {
        use Decision::{Consume, Pass, Replay};
        let now = Instant::now();
        let late = now + Duration::from_secs(1);
        for mode in [TriggerMode::Tap, TriggerMode::Hold] {
            let leader = LeaderTrigger {
                mode,
                ..held_right_command()
            };
            let menus = [(leader.path.clone(), ["q".into()].into())].into();
            for keeps_keyboard in [false, true] {
                let mut gate = InputGate::default();
                let scrolls = |gate: &mut InputGate| {
                    if keeps_keyboard {
                        gate.pointer_used_with_keyboard_held()
                    } else {
                        gate.pointer_used()
                    }
                };
                let decide = |gate: &mut InputGate, event| {
                    gate.decide_with(event, Some(&leader), &menus, late)
                };
                decide(&mut gate, right_command(true));
                assert_eq!(scrolls(&mut gate), !keeps_keyboard);
                assert!(gate.expire(late + Duration::from_secs(1)).is_none());
                let cut = decide(&mut gate, typing(12, true, 'q'));
                assert_eq!(cut, Consume.into(), "{mode:?}");
                assert_eq!(gate.chosen.take().unwrap().1, "q");
                assert_eq!(decide(&mut gate, typing(12, false, 'q')), Consume.into());
                let up = if keeps_keyboard { Consume } else { Pass };
                assert_eq!(decide(&mut gate, right_command(false)), up.into());

                decide(&mut gate, right_command(true));
                scrolls(&mut gate);
                let up = if keeps_keyboard { Replay } else { Pass };
                assert_eq!(decide(&mut gate, right_command(false)), up.into());

                decide(&mut gate, right_command(true));
                scrolls(&mut gate);
                gate.sync_cancel(7);
                assert_eq!(gate.swallowed.is_empty(), !keeps_keyboard);
            }
        }
    }

    #[test]
    fn a_key_that_types_two_characters_runs_the_cut_on_its_own_one_first() {
        let leader = held_right_command();
        let now = Instant::now();
        let press = KeyEvent {
            modified_text: Some('w'),
            ..typing(13, true, 'ц')
        };
        for (cuts, expected) in [
            (vec!["w", "ц"], Some("ц")),
            (vec!["w"], Some("w")),
            (vec!["q"], None),
        ] {
            let menus = [(
                leader.path.clone(),
                cuts.into_iter().map(str::to_owned).collect(),
            )]
            .into();
            let mut gate = InputGate::default();
            gate.decide_with(right_command(true), Some(&leader), &menus, now);
            gate.decide_with(press, None, &menus, now);
            let chosen = gate.chosen.map(|(_, key)| key);
            assert_eq!(chosen.as_deref(), expected);
        }
    }

    #[test]
    fn shift_picks_the_capital_cut_while_the_leader_is_held() {
        use Decision::{Consume, Defer, Pass, Replay};
        let start = Instant::now();
        let late = start + Duration::from_secs(1);
        let shift = |down| KeyEvent {
            kind: KeyKind::Shift,
            ..key(56, down)
        };
        for mode in [TriggerMode::Tap, TriggerMode::Hold] {
            let leader = LeaderTrigger {
                mode,
                ..held_right_command()
            };
            let menus = [(
                leader.path.clone(),
                ["1".into(), "a".into(), "A".into()].into(),
            )]
            .into();
            let mut gate = InputGate::default();
            let mut decide = |event, binding, expected| {
                let response = gate.decide_with(event, binding, &menus, start);
                assert_eq!(response, Response::from(expected), "{mode:?} {event:?}");
                gate.chosen.take().map(|(_, key)| key)
            };
            decide(right_command(true), Some(&leader), Defer);
            decide(shift(true), None, Pass);
            let capital = decide(typing(1, true, 'A'), None, Consume);
            assert_eq!(capital.as_deref(), Some("A"));
            decide(typing(1, false, 'A'), None, Consume);
            decide(shift(false), None, Pass);
            let digit = decide(typing(18, true, '1'), None, Consume);
            assert_eq!(digit.as_deref(), Some("1"));
            decide(right_command(false), None, Consume);
            decide(typing(18, false, '1'), None, Consume);

            decide(right_command(true), Some(&leader), Defer);
            decide(shift(true), None, Pass);
            assert!(gate.expire(late).is_none());
            let up = gate.decide_with(right_command(false), None, &menus, late);
            assert_eq!(up, Replay.into());
            gate.decide_with(shift(false), None, &menus, late);

            let mut decide = |event| {
                gate.decide_with(event, Some(&leader), &menus, late)
                    .decision
            };
            assert_eq!(decide(right_command(true)), Defer);
            assert_eq!(decide(shift(true)), Pass);
            assert_eq!(decide(shift(false)), Replay);
            assert_eq!(decide(right_command(false)), Pass);
        }
    }

    #[test]
    fn a_key_s_text_only_matters_for_a_fresh_press_while_a_leader_key_waits_or_is_held() {
        let now = Instant::now();
        let tap = trigger(TriggerMode::Tap);
        let menus: ChordMenus = [(tap.path.clone(), ["1".into(), "2".into()].into())].into();
        let repeated = |event: KeyEvent| KeyEvent {
            repeat: true,
            ..event
        };
        let events = [
            typing(18, true, '1'),
            typing(18, false, '1'),
            key(0, true),
            repeated(key(0, true)),
            repeated(typing(20, true, '2')),
            typing(20, false, '2'),
            typing(18, true, '1'),
            typing(18, false, '1'),
            repeated(typing(19, true, '2')),
            typing(19, false, '2'),
            typing(19, true, '2'),
            typing(19, false, '2'),
            typing(8, true, 'c'),
            typing(8, false, 'c'),
            key(0, false),
            typing(19, true, '2'),
            typing(19, false, '2'),
            key(0, true),
            typing(8, true, 'c'),
        ];
        let decided = |always_typed: bool| {
            let mut gate = InputGate::default();
            events
                .iter()
                .map(|&event| {
                    let reads = gate.reads_text(event.down, event.repeat);
                    let event = KeyEvent {
                        text: event.text.filter(|_| reads || always_typed),
                        ..event
                    };
                    let response = gate.decide_with(event, Some(&tap), &menus, now);
                    (response, gate.chosen.take(), reads)
                })
                .collect::<Vec<_>>()
        };
        let gated = decided(false);
        assert_eq!(gated, decided(true));
        let chosen: Vec<_> = gated.iter().filter_map(|(_, key, _)| key.clone()).collect();
        assert_eq!(
            chosen,
            [
                (vec!["a".into()], "1".to_owned()),
                (vec!["a".into()], "2".to_owned())
            ]
        );
        assert_eq!(gated.last().unwrap().0, Decision::Replay.into());
        let read: Vec<usize> = gated
            .iter()
            .enumerate()
            .filter_map(|(at, (.., reads))| reads.then_some(at))
            .collect();
        assert_eq!(read, [6, 10, 12, 18]);
    }

    #[test]
    fn cancelling_while_held_swallows_the_trigger_release() {
        let mut gate = InputGate::default();
        let now = Instant::now();
        let tap = trigger(TriggerMode::Tap);
        let menus = [(tap.path.clone(), ["a".into()].into())].into();
        gate.decide_with(key(0, true), Some(&tap), &menus, now);
        gate.decide_with(typing(1, true, 'a'), Some(&tap), &menus, now);
        gate.sync_cancel(1);
        assert!(gate.holding.is_none() && gate.chosen.is_none());
        let up = gate.decide_with(key(0, false), Some(&tap), &menus, now);
        assert_eq!(up.decision, Decision::Consume);
    }

    #[test]
    fn a_short_hold_replays_the_press_and_release_together() {
        let mut gate = InputGate::default();
        let start = Instant::now();
        let hold = trigger(TriggerMode::Hold);
        assert_eq!(
            gate.decide(key(0, true), Some(&hold), start).decision,
            Decision::Defer
        );
        assert_eq!(
            gate.decide(
                key(0, false),
                Some(&hold),
                start + Duration::from_millis(299)
            )
            .decision,
            Decision::Replay
        );
        assert!(gate.expire(start + Duration::from_millis(300)).is_none());
    }

    fn right_command(down: bool) -> KeyEvent {
        KeyEvent {
            code: Some(Code::MetaRight),
            ..key(54, down)
        }
    }

    fn held_right_command() -> LeaderTrigger {
        LeaderTrigger {
            key: "MetaRight".into(),
            ..trigger(TriggerMode::Hold)
        }
    }

    #[test]
    fn a_quick_tap_of_a_held_right_modifier_opens_its_leader() {
        let mut gate = InputGate::default();
        let start = Instant::now();
        let hold = held_right_command();
        assert_eq!(
            gate.decide(right_command(true), Some(&hold), start)
                .decision,
            Decision::Defer
        );
        assert_eq!(
            gate.decide(
                right_command(false),
                Some(&hold),
                start + Duration::from_millis(120)
            ),
            Response {
                decision: Decision::Consume,
                open: Some(hold.path.clone()),
            }
        );
        assert!(gate.expire(start + Duration::from_millis(300)).is_none());
    }

    #[test]
    fn a_right_modifier_pressed_before_the_last_typed_key_lifts_still_opens() {
        let start = Instant::now();
        for mode in [TriggerMode::Tap, TriggerMode::Hold] {
            let leader = LeaderTrigger {
                mode,
                ..held_right_command()
            };
            let mut gate = InputGate::default();
            assert_eq!(
                gate.decide(typing(2, true, 'd'), None, start).decision,
                Decision::Pass
            );
            assert_eq!(
                gate.decide(right_command(true), Some(&leader), start)
                    .decision,
                Decision::Defer
            );
            assert_eq!(
                gate.decide(typing(2, false, 'd'), None, start).decision,
                Decision::Pass
            );
            let opened = if mode == TriggerMode::Hold {
                gate.expire(start + Duration::from_millis(300))
            } else {
                gate.decide(right_command(false), Some(&leader), start).open
            };
            assert_eq!(opened, Some(leader.path.clone()), "{mode:?}");
        }
    }

    #[test]
    fn a_typing_key_still_down_keeps_space_and_tab_typing() {
        let mut gate = InputGate::default();
        let start = Instant::now();
        let hold = trigger(TriggerMode::Hold);
        gate.decide(typing(2, true, 'd'), None, start);
        assert_eq!(
            gate.decide(key(0, true), Some(&hold), start).decision,
            Decision::Pass
        );
    }

    #[test]
    fn a_repeat_keeps_the_original_os_edge_for_short_hold_replay() {
        let mut gate = InputGate::default();
        let mut deferred = None;
        let start = Instant::now();
        let mut hold = trigger(TriggerMode::Hold);
        hold.hold_ms = 1_000;
        let events = [
            (key(0, true), 0, "press", Decision::Defer),
            (key(0, true), 500, "repeat", Decision::Consume),
            (
                KeyEvent {
                    injected: true,
                    ..key(1, true)
                },
                600,
                "injected",
                Decision::Pass,
            ),
            (key(0, false), 800, "release", Decision::Replay),
        ];
        for (event, millis, edge, expected) in events {
            let result = gate.decide(event, Some(&hold), start + Duration::from_millis(millis));
            assert_eq!(result.decision, expected);
            let replay = gate.update_deferred(result.decision, &mut deferred, || edge);
            assert_eq!(replay, (expected == Decision::Replay).then_some("press"));
        }
        assert!(deferred.is_none());
    }

    #[test]
    fn hold_fires_only_once_and_swallows_repeats_and_release() {
        let mut gate = InputGate::default();
        let start = Instant::now();
        let hold = trigger(TriggerMode::Hold);
        gate.decide(key(0, true), Some(&hold), start);
        assert!(gate.expire(start + Duration::from_millis(299)).is_none());
        assert_eq!(
            gate.expire(start + Duration::from_millis(300)),
            Some(hold.path.clone())
        );
        assert!(gate.expire(start + Duration::from_millis(301)).is_none());
        assert_eq!(
            gate.decide(key(0, true), Some(&hold), start).decision,
            Decision::Consume
        );
        assert_eq!(
            gate.decide(key(0, false), Some(&hold), start).decision,
            Decision::Consume
        );
    }

    #[test]
    fn release_at_the_boundary_activates_if_the_timer_has_not_run() {
        let mut gate = InputGate::default();
        let start = Instant::now();
        let hold = trigger(TriggerMode::Hold);
        gate.decide(key(0, true), Some(&hold), start);
        assert_eq!(
            gate.decide(
                key(0, false),
                Some(&hold),
                start + Duration::from_millis(300)
            )
            .open,
            Some(hold.path)
        );
    }

    #[test]
    fn modifiers_before_or_after_a_trigger_preserve_the_chord() {
        let mut gate = InputGate::default();
        let at = Instant::now();
        let tap = trigger(TriggerMode::Tap);
        let mut tab = key(0, true);
        tab.modified = true;
        assert_eq!(gate.decide(tab, Some(&tap), at).decision, Decision::Pass);
        gate.decide(key(0, false), None, at);
        assert_eq!(
            gate.decide(key(0, true), Some(&tap), at).decision,
            Decision::Defer
        );
        assert_eq!(
            gate.decide(key(1, true), None, at).decision,
            Decision::Replay
        );
        assert_eq!(
            gate.decide(key(0, false), Some(&tap), at).decision,
            Decision::Pass
        );
        assert_eq!(
            gate.decide(key(1, false), None, at).decision,
            Decision::Pass
        );
        gate.decide(key(0, true), Some(&tap), at);
        assert_eq!(
            gate.decide(key(0, false), Some(&tap), at).open,
            Some(tap.path)
        );
    }

    #[test]
    fn replayed_events_pass_and_cancellation_releases_the_gate() {
        let mut gate = InputGate::default();
        let at = Instant::now();
        let hold = trigger(TriggerMode::Hold);
        let mut tab = key(0, true);
        tab.injected = true;
        assert_eq!(gate.decide(tab, Some(&hold), at).decision, Decision::Pass);
        assert_eq!(
            gate.decide(key(0, true), Some(&hold), at).decision,
            Decision::Defer
        );
        gate.sync_cancel(1);
        assert!(gate.expire(at + Duration::from_secs(1)).is_none());
        assert_eq!(
            gate.decide(key(0, false), Some(&hold), at).decision,
            Decision::Consume
        );
        assert_eq!(
            gate.decide(key(0, true), Some(&hold), at).decision,
            Decision::Defer
        );
    }

    #[test]
    fn custom_hold_thresholds_and_rollover_chords_behave_cleanly() {
        let mut gate = InputGate::default();
        let start = Instant::now();
        let mut fast = trigger(TriggerMode::Hold);
        fast.hold_ms = 50;

        assert_eq!(
            gate.decide(key(0, true), Some(&fast), start).decision,
            Decision::Defer
        );
        let mut letter = key(1, true);
        letter.code = None;
        assert_eq!(
            gate.decide(letter, None, start + Duration::from_millis(20))
                .decision,
            Decision::Replay
        );
        let release = gate.decide(
            key(0, false),
            Some(&fast),
            start + Duration::from_millis(60),
        );
        assert_eq!(
            release,
            Response {
                decision: Decision::Pass,
                open: None
            }
        );
        let mut letter_up = key(1, false);
        letter_up.code = None;
        assert_eq!(
            gate.decide(letter_up, None, start + Duration::from_millis(65))
                .decision,
            Decision::Pass
        );

        assert_eq!(
            gate.decide(letter, None, start + Duration::from_millis(70))
                .decision,
            Decision::Pass
        );
        assert_eq!(
            gate.decide(key(0, true), Some(&fast), start + Duration::from_millis(75))
                .decision,
            Decision::Pass
        );
        gate.decide(
            key(0, false),
            Some(&fast),
            start + Duration::from_millis(80),
        );
        gate.decide(letter_up, None, start + Duration::from_millis(85));

        assert_eq!(
            gate.decide(
                key(0, true),
                Some(&fast),
                start + Duration::from_millis(100)
            )
            .decision,
            Decision::Defer
        );
        assert!(gate.expire(start + Duration::from_millis(149)).is_none());
        assert_eq!(
            gate.expire(start + Duration::from_millis(150)),
            Some(fast.path)
        );
    }

    #[test]
    fn cancel_clears_down_keys_so_subsequent_triggers_still_work() {
        let mut gate = InputGate::default();
        let at = Instant::now();
        let tap = trigger(TriggerMode::Tap);
        let mut other = key(9, true);
        other.code = None;
        assert_eq!(gate.decide(other, None, at).decision, Decision::Pass);
        gate.sync_cancel(1);
        assert_eq!(
            gate.decide(key(0, true), Some(&tap), at).decision,
            Decision::Defer
        );
        assert_eq!(
            gate.decide(key(0, false), Some(&tap), at).open,
            Some(tap.path)
        );
    }

    #[test]
    fn a_held_choice_reaches_the_driver_after_the_rules_are_unlocked() {
        let input = NativeInput::default();
        let chosen = Arc::new(Mutex::new(Vec::new()));
        let driver = Driver {
            input: input.clone(),
            activate: Arc::new(|_, _, _| {}),
            choose: {
                let input = input.clone();
                let chosen = chosen.clone();
                Arc::new(move |path, key, generation| {
                    let unlocked = input.rules.try_lock().is_ok();
                    lock(&chosen).push((path, key, generation, unlocked));
                })
            },
            notify: Arc::new(|| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
            #[cfg(target_os = "macos")]
            secure_input: Arc::new(|_| {}),
        };
        input.configure(&[trigger(TriggerMode::Tap)]);
        input.set_chords([(vec!["a".to_owned()], ["1".to_owned()].into())].into());
        let generation = lock(&input.rules).cancelled;
        let mut gate = InputGate::default();
        driver.event(&mut gate, key(0, true));
        let (response, _) = driver.event(&mut gate, typing(18, true, '1'));
        assert_eq!(response.decision, Decision::Consume);
        assert_eq!(
            *lock(&chosen),
            [(vec!["a".to_owned()], "1".to_owned(), generation, true)]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_held_right_command_routes_submenu_keys_before_the_window_receives_keys() {
        for after_hold_threshold in [false, true] {
            let input = NativeInput::default();
            let chosen = Arc::new(Mutex::new(Vec::new()));
            let driver = Driver {
                input: input.clone(),
                activate: {
                    let input = input.clone();
                    Arc::new(move |_, generation, held| {
                        assert!(held && input.is_current(generation));
                        input.open_held_menu();
                    })
                },
                choose: {
                    let input = input.clone();
                    let chosen = chosen.clone();
                    Arc::new(move |path, key, generation| {
                        assert!(input.hold_is_current(generation));
                        lock(&chosen).push((path, key));
                    })
                },
                notify: Arc::new(|| {}),
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                menu_input: Arc::new(|_, _| {}),
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                menu_close: Arc::new(|_| {}),
                secure_input: Arc::new(|_| {}),
            };
            let mut hold = trigger(TriggerMode::Hold);
            hold.key = "MetaRight".into();
            let root = hold.path.clone();
            let submenu = vec!["a".into(), "b".into()];
            input.set_chords(
                [
                    (root.clone(), ["b".into()].into()),
                    (submenu.clone(), ["d".into()].into()),
                ]
                .into(),
            );
            input.configure(&[hold]);
            let mut gate = InputGate::default();
            let command = KeyEvent {
                code: Some(Code::MetaRight),
                ..key(0, true)
            };
            assert_eq!(driver.event(&mut gate, command).0.decision, Decision::Defer);
            if after_hold_threshold {
                gate.pending.as_mut().unwrap().deadline = Some(Instant::now());
                driver.tick(&mut gate);
                assert!(input.menu_is_open());
            }
            for event in [
                typing(1, true, 'b'),
                typing(2, true, 'd'),
                typing(1, false, 'b'),
                typing(2, false, 'd'),
                KeyEvent {
                    down: false,
                    ..command
                },
            ] {
                assert_eq!(driver.event(&mut gate, event).0.decision, Decision::Consume);
            }
            assert_eq!(
                *lock(&chosen),
                [(root.clone(), "b".into()), (submenu, "d".into())]
            );
            assert!(gate.holding.is_none() && gate.swallowed.is_empty());

            input.menu(false);
            assert_eq!(driver.event(&mut gate, command).0.decision, Decision::Defer);
            assert_eq!(
                driver.event(&mut gate, typing(1, true, 'b')).0.decision,
                Decision::Consume
            );
            assert!(!input.menu_is_open());
            assert_eq!(
                driver.event(&mut gate, key(3, true)).0.decision,
                Decision::Pass
            );
            assert_eq!(
                driver.event(&mut gate, typing(2, true, 'd')).0.decision,
                Decision::Pass
            );
            let release = KeyEvent {
                down: false,
                ..command
            };
            assert_eq!(
                driver.event(&mut gate, release).0.decision,
                Decision::Consume
            );
            assert_eq!(lock(&chosen).last(), Some(&(root, "b".into())));
        }
    }

    #[cfg(target_os = "macos")]
    type Chosen = Arc<Mutex<Vec<(Vec<String>, String)>>>;

    #[cfg(target_os = "macos")]
    fn menu_driver(chosen: Chosen) -> Driver {
        let input = NativeInput::default();
        input.set_chords(
            [
                (vec!["a".into()], ["w".into(), "g".into()].into()),
                (
                    vec!["a".into(), "g".into()],
                    ["n".into(), "N".into()].into(),
                ),
            ]
            .into(),
        );
        input.configure(&[held_right_command()]);
        Driver {
            input: input.clone(),
            activate: {
                let input = input.clone();
                Arc::new(move |_, _, held| {
                    assert!(held);
                    input.open_held_menu();
                })
            },
            choose: Arc::new(move |path, key, generation| {
                assert!(input.hold_is_current(generation));
                if key == "g" {
                    input.open_held_menu();
                } else if input.menu_is_open() {
                    input.menu(false);
                }
                lock(&chosen).push((path, key));
            }),
            notify: Arc::new(|| {}),
            secure_input: Arc::new(|_| {}),
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_leader_still_held_after_its_menu_closes_runs_the_next_cut() {
        use Decision::{Consume, Defer, Pass};
        for opened_by_holding in [false, true] {
            let chosen = Arc::new(Mutex::new(Vec::new()));
            let driver = menu_driver(chosen.clone());
            let mut gate = InputGate::default();
            let mut decide = |event| driver.event(&mut gate, event).0.decision;
            assert_eq!(decide(right_command(true)), Defer);
            if opened_by_holding {
                gate.pending.as_mut().unwrap().deadline = Some(Instant::now());
                driver.tick(&mut gate);
            }
            let mut decide = |event| driver.event(&mut gate, event).0.decision;
            for (code, text) in [(1, 'w'), (2, 'g'), (3, 'n'), (1, 'w')] {
                assert_eq!(decide(typing(code, true, text)), Consume, "{text}");
                assert_eq!(decide(typing(code, false, text)), Consume, "{text}");
            }
            let shift = |down| KeyEvent {
                kind: KeyKind::Shift,
                ..key(56, down)
            };
            assert_eq!(decide(typing(2, true, 'g')), Consume);
            assert_eq!(decide(typing(2, false, 'g')), Consume);
            assert_eq!(decide(shift(true)), Pass);
            assert_eq!(decide(typing(4, true, 'N')), Consume);
            assert_eq!(decide(typing(4, false, 'N')), Consume);
            assert_eq!(decide(shift(false)), Pass);
            assert_eq!(decide(typing(2, true, 'g')), Consume);
            assert_eq!(decide(typing(2, false, 'g')), Consume);
            assert_eq!(decide(typing(9, true, 'x')), Pass);
            assert_eq!(decide(typing(9, false, 'x')), Pass);
            assert_eq!(decide(typing(3, true, 'n')), Pass);
            assert_eq!(decide(typing(3, false, 'n')), Pass);
            driver.input.menu(false);
            assert_eq!(decide(typing(1, true, 'w')), Consume);
            assert_eq!(decide(typing(1, false, 'w')), Consume);
            assert_eq!(decide(right_command(false)), Consume);
            let root = || vec!["a".to_owned()];
            assert_eq!(
                *lock(&chosen),
                [
                    (root(), "w".to_owned()),
                    (root(), "g".to_owned()),
                    (vec!["a".to_owned(), "g".to_owned()], "n".to_owned()),
                    (root(), "w".to_owned()),
                    (root(), "g".to_owned()),
                    (vec!["a".to_owned(), "g".to_owned()], "N".to_owned()),
                    (root(), "g".to_owned()),
                    (root(), "w".to_owned()),
                ]
            );
        }
    }

    #[test]
    fn a_held_leader_runs_cut_after_cut_once_its_menu_has_opened() {
        use Decision::{Consume, Defer, Pass};
        let input = NativeInput::default();
        input.configure(&[trigger(TriggerMode::Hold)]);
        input.set_chords([(vec!["a".to_owned()], ["m".to_owned()].into())].into());
        let chosen: Arc<Mutex<Vec<_>>> = Arc::default();
        let driver = Driver {
            input: input.clone(),
            activate: {
                let input = input.clone();
                Arc::new(move |_, _, _| input.menu(true))
            },
            choose: {
                let (input, chosen) = (input.clone(), chosen.clone());
                Arc::new(move |path, key, generation| {
                    assert!(input.hold_is_current(generation));
                    lock(&chosen).push((path, key));
                })
            },
            notify: Arc::new(|| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
            #[cfg(target_os = "macos")]
            secure_input: Arc::new(|_| {}),
        };
        let mut gate = InputGate::default();
        let decide = |gate: &mut InputGate, event: KeyEvent| driver.event(gate, event).0.decision;
        assert_eq!(decide(&mut gate, key(0, true)), Defer);
        gate.pending.as_mut().unwrap().deadline = Some(Instant::now());
        let (path, generation) = driver.expire(&mut gate);
        driver.open(path, generation);
        assert!(input.menu_is_open());
        for text in ['m', 'x'] {
            assert_eq!(decide(&mut gate, typing(1, true, text)), Pass, "{text}");
            decide(&mut gate, typing(1, false, text));
        }
        input.menu(false);
        for _ in 0..3 {
            assert_eq!(decide(&mut gate, typing(1, true, 'm')), Consume);
            assert_eq!(decide(&mut gate, typing(1, false, 'm')), Consume);
        }
        assert_eq!(
            *lock(&chosen),
            vec![(vec!["a".to_owned()], "m".to_owned()); 3]
        );
        assert_eq!(decide(&mut gate, typing(2, true, 'x')), Pass);
        decide(&mut gate, typing(2, false, 'x'));
        input.pause(true);
        assert_eq!(decide(&mut gate, typing(1, true, 'm')), Pass);
        assert_eq!(decide(&mut gate, key(0, false)), Consume);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn letters_typed_into_a_list_of_snippets_run_no_cut_while_the_leader_is_held() {
        use Decision::{Consume, Defer, Pass};
        for opened_by_holding in [false, true] {
            let chosen: Chosen = Arc::default();
            let driver = menu_driver(chosen.clone());
            lock(&driver.input.rules)
                .chords
                .insert(vec!["a".into(), "g".into()], HashSet::new());
            let mut gate = InputGate::default();
            assert_eq!(
                driver.event(&mut gate, right_command(true)).0.decision,
                Defer
            );
            if opened_by_holding {
                gate.pending.as_mut().unwrap().deadline = Some(Instant::now());
                driver.tick(&mut gate);
            }
            let mut decide = |event| driver.event(&mut gate, event).0.decision;
            let mut press = |code, text| {
                let down = decide(typing(code, true, text));
                assert_eq!(decide(typing(code, false, text)), down);
                down
            };
            assert_eq!(press(2, 'g'), Consume, "the list opens");
            for (code, text) in [(1, 'w'), (2, 'g'), (1, 'w')] {
                assert_eq!(press(code, text), Pass, "{text} goes to the list");
            }
            assert_eq!(lock(&chosen).len(), 1);
            driver.input.menu(false);
            assert_eq!(press(1, 'w'), Consume, "the next cut runs");
            assert_eq!(lock(&chosen).len(), 2);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_key_the_menu_took_stays_away_from_the_app_until_it_comes_up() {
        use Decision::{Consume, Pass};
        let driver = menu_driver(Arc::default());
        let mut gate = InputGate::default();
        let mut decide = |event| driver.event(&mut gate, event).0.decision;
        let repeat = KeyEvent {
            repeat: true,
            ..typing(1, true, 'w')
        };
        let shift = |down| KeyEvent {
            kind: KeyKind::Shift,
            ..key(56, down)
        };
        driver.input.menu(true);
        assert_eq!(decide(shift(true)), Pass);
        assert_eq!(decide(typing(1, true, 'w')), Pass);
        assert_eq!(decide(repeat), Pass);
        driver.input.menu(false);
        assert_eq!(decide(repeat), Consume);
        assert_eq!(decide(typing(1, false, 'w')), Consume);
        assert_eq!(decide(shift(false)), Pass);
        assert_eq!(decide(typing(1, true, 'w')), Pass);
        assert_eq!(decide(repeat), Pass);
        assert_eq!(decide(typing(1, false, 'w')), Pass);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn hyper_still_held_after_a_menu_closes_adds_its_modifiers_again() {
        let driver = menu_driver(Arc::default());
        let mut gate = HyperGate::default();
        driver.input.set_hyper(Some(HyperRuntime {
            quick_press: super::super::hyper::QuickPress::Escape,
            ..default_hyper()
        }));
        let mut decide = |hyper_key, down| {
            driver
                .hyper_event(&mut gate, hyper_key, down, false, None)
                .0
        };
        let chord = HyperResponse::Chord {
            include_shift: true,
            strip_right_control: false,
        };
        decide(true, true);
        assert_eq!(decide(false, true), chord);
        driver.input.menu(true);
        assert_eq!(decide(false, false), HyperResponse::Pass);
        assert_eq!(decide(false, true), HyperResponse::Pass);
        driver.input.menu(false);
        assert_eq!(decide(false, true), chord);
        assert_eq!(
            decide(true, false),
            HyperResponse::Consume {
                tap: HyperTap::None
            }
        );
        driver.input.menu(true);
        decide(true, true);
        assert_eq!(decide(false, true), chord);
    }

    #[test]
    fn caps_lock_on_its_own_reaches_the_recorder_while_it_is_the_hyper_key() {
        let driver = Driver {
            input: NativeInput::default(),
            activate: Arc::new(|_, _, _| {}),
            choose: Arc::new(|_, _, _| {}),
            notify: Arc::new(|| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
            #[cfg(target_os = "macos")]
            secure_input: Arc::new(|_| {}),
        };
        let taps = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = taps.clone();
        assert!(
            driver
                .input
                .caps_recorder
                .set(Box::new(move || {
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }))
                .is_ok()
        );
        let recorded = || taps.load(std::sync::atomic::Ordering::SeqCst);
        let caps = HyperRuntime {
            key: super::super::hyper::HyperKey::CapsLock,
            quick_press: super::super::hyper::QuickPress::Escape,
            ..default_hyper()
        };
        driver.input.set_hyper(Some(caps));
        let mut gate = HyperGate::default();
        let mut press = |keys: &[(bool, bool)]| {
            keys.iter().fold(None, |_, &(hyper_key, down)| {
                Some(
                    driver
                        .hyper_event(&mut gate, hyper_key, down, false, None)
                        .0,
                )
            })
        };
        let quiet = Some(HyperResponse::Consume {
            tap: HyperTap::None,
        });
        press(&[(true, true), (true, false)]);
        assert_eq!(recorded(), 0);

        driver.input.pause(true);
        assert_eq!(press(&[(true, true), (true, false)]), quiet);
        assert_eq!(recorded(), 1);
        press(&[(true, true), (false, true), (false, false), (true, false)]);
        assert_eq!(recorded(), 1);

        driver.input.set_hyper(Some(HyperRuntime {
            key: super::super::hyper::HyperKey::RightOption,
            ..caps
        }));
        press(&[(true, true), (true, false)]);
        assert_eq!(recorded(), 1);
    }

    #[test]
    fn native_input_driver_tracks_capabilities_pause_and_menu_state() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let input = NativeInput::default();
        let activated = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
        let notifications = Arc::new(AtomicUsize::new(0));
        let driver = Driver {
            input: input.clone(),
            activate: {
                let activated = activated.clone();
                Arc::new(move |path, _, _| lock(&activated).push(path))
            },
            choose: Arc::new(|_, _, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
            notify: {
                let notifications = notifications.clone();
                Arc::new(move || {
                    notifications.fetch_add(1, Ordering::SeqCst);
                })
            },
            #[cfg(target_os = "macos")]
            secure_input: Arc::new(|_| {}),
        };

        driver.capability(false, Some("Permission denied".into()));
        assert_eq!(notifications.load(Ordering::SeqCst), 1);
        driver.capability(false, Some("Permission denied".into()));
        assert_eq!(notifications.load(Ordering::SeqCst), 1);
        driver.capability(true, None);
        assert_eq!(notifications.load(Ordering::SeqCst), 2);
        assert!(input.capability().available);

        input.configure(&[
            LeaderTrigger {
                key: "Control+Alt+Space".into(),
                mode: TriggerMode::Shortcut,
                path: vec![],
                hold_ms: 300,
            },
            LeaderTrigger {
                key: "Tab".into(),
                mode: TriggerMode::Tap,
                path: vec!["w".into()],
                hold_ms: 300,
            },
        ]);
        let mut gate = InputGate::default();
        assert_eq!(
            driver.event(&mut gate, key(0, true)).0.decision,
            Decision::Defer
        );

        input.pause(true);
        assert_eq!(
            driver.event(&mut gate, key(0, false)).0.decision,
            Decision::Consume
        );
        assert_eq!(
            driver.event(&mut gate, key(0, true)).0.decision,
            Decision::Pass
        );
        driver.event(&mut gate, key(0, false));

        input.pause(false);
        assert_eq!(
            driver.event(&mut gate, key(0, true)).0.decision,
            Decision::Defer
        );
        let (up, generation) = driver.event(&mut gate, key(0, false));
        assert!(input.is_current(generation));
        driver.open(up.open, generation);
        assert_eq!(*lock(&activated), vec![vec!["w".to_string()]]);

        input.menu(true);
        assert!(!input.is_current(generation));
        assert_eq!(
            driver.event(&mut gate, key(0, true)).0.decision,
            Decision::Pass
        );
        input.menu(false);
        driver.tick(&mut gate);
        assert_eq!(
            driver.event(&mut gate, key(0, true)).0.decision,
            Decision::Defer
        );
    }

    #[test]
    fn a_saved_hold_tab_leader_passes_short_taps_and_opens_when_held() {
        let saved: super::super::model::LeaderConfig = serde_json::from_value(serde_json::json!({
            "leaders": [{
                "id": "tab",
                "name": "Workspaces",
                "trigger": { "key": "Tab", "mode": "hold", "holdMs": 300 },
                "helpMode": "delayed",
                "helpDelayMs": 2000,
                "items": []
            }]
        }))
        .unwrap();
        saved.validate_bindings().unwrap();

        let input = NativeInput::default();
        input.pause(true);
        input.configure(&saved.bindings(true));
        input.pause(false);
        let binding = lock(&input.rules).bindings.get(&Code::Tab).cloned();
        assert_eq!(
            binding.as_ref().map(|trigger| trigger.path.clone()),
            Some(vec!["tab".to_string()])
        );
        let binding = binding.as_ref();

        let mut gate = InputGate::default();
        let start = Instant::now();
        assert_eq!(
            gate.decide(key(0, true), binding, start).decision,
            Decision::Defer
        );
        assert_eq!(
            gate.decide(key(0, false), binding, start + Duration::from_millis(120))
                .decision,
            Decision::Replay
        );

        let held = start + Duration::from_millis(500);
        assert_eq!(
            gate.decide(key(0, true), binding, held).decision,
            Decision::Defer
        );
        assert!(gate.expire(held + Duration::from_millis(299)).is_none());
        assert_eq!(
            gate.expire(held + Duration::from_millis(300)),
            Some(vec!["tab".to_string()])
        );
        assert_eq!(
            gate.decide(key(0, false), binding, held + Duration::from_millis(400))
                .decision,
            Decision::Consume
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn keys_let_go_in_a_password_prompt_are_typed_again() {
        use Decision::{Consume, Defer, Pass};
        let chosen = Arc::new(Mutex::new(Vec::new()));
        let driver = menu_driver(chosen.clone());
        let mut gate = InputGate::default();
        let decide = |gate: &mut InputGate, event| driver.event(gate, event).0.decision;
        assert_eq!(decide(&mut gate, right_command(true)), Defer);
        assert_eq!(decide(&mut gate, typing(1, true, 'w')), Consume);
        gate.reconcile_taken(|_| true);
        assert_eq!(decide(&mut gate, typing(1, false, 'w')), Consume);
        assert_eq!(decide(&mut gate, typing(1, true, 'w')), Consume);
        assert_eq!(lock(&chosen).len(), 2);

        gate.reconcile_down(|_| false);
        gate.reconcile_taken(|_| false);
        assert_eq!(decide(&mut gate, typing(1, true, 'w')), Pass);
        assert_eq!(decide(&mut gate, typing(1, false, 'w')), Pass);
        assert_eq!(lock(&chosen).len(), 2);
        assert_eq!(decide(&mut gate, right_command(true)), Defer);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_leader_held_while_macos_pauses_capture_still_opens() {
        let tap = trigger(TriggerMode::Tap);
        let at = Instant::now();
        let mut gate = InputGate::default();
        gate.decide(key(0, true), Some(&tap), at);
        assert!(!gate.resume(|held| held == 0));
        assert_eq!(
            gate.decide(key(0, false), Some(&tap), at).open,
            Some(tap.path.clone())
        );

        gate.decide(key(0, true), Some(&tap), at);
        assert!(gate.resume(|_| false));
        assert_eq!(
            gate.decide(typing(9, true, 'x'), None, at).decision,
            Decision::Pass
        );
    }

    #[test]
    fn reconcile_down_prunes_stale_keys_without_breaking_held_rollover() {
        let mut gate = InputGate::default();
        let at = Instant::now();
        let tap = trigger(TriggerMode::Tap);
        let mut other = key(9, true);
        other.code = None;
        assert_eq!(gate.decide(other, None, at).decision, Decision::Pass);

        gate.reconcile_down(|held| held == 9);
        assert_eq!(
            gate.decide(key(0, true), Some(&tap), at).decision,
            Decision::Pass
        );
        gate.decide(key(0, false), Some(&tap), at);

        gate.reconcile_down(|_| false);
        assert_eq!(
            gate.decide(key(0, true), Some(&tap), at).decision,
            Decision::Defer
        );
        gate.reconcile_down(|_| false);
        assert_eq!(
            gate.decide(key(0, false), Some(&tap), at).open,
            Some(tap.path)
        );
    }

    fn caps(path: &str) -> LeaderTrigger {
        LeaderTrigger {
            key: "CapsLock".into(),
            mode: TriggerMode::Tap,
            path: vec![path.into()],
            hold_ms: 300,
        }
    }

    fn default_hyper() -> HyperRuntime {
        HyperRuntime {
            key: super::super::hyper::HyperKey::CapsLock,
            quick_press: super::super::hyper::QuickPress::None,
            include_shift: true,
            secure_input: false,
        }
    }

    #[test]
    fn a_solo_caps_lock_tap_opens_its_leader_and_a_chord_does_not() {
        let mut gate = HyperGate::default();
        let leader = caps("caps");
        let cfg = default_hyper();
        let start = Instant::now();
        let consume = |tap: HyperTap| HyperResponse::Consume { tap };
        let chord = HyperResponse::Chord {
            include_shift: true,
            strip_right_control: false,
        };
        assert_eq!(
            gate.decide_at(true, true, false, Some(&leader), cfg, start),
            consume(HyperTap::None)
        );
        assert_eq!(
            gate.decide_at(true, true, true, Some(&leader), cfg, start),
            consume(HyperTap::None)
        );
        assert_eq!(
            gate.decide_at(true, false, false, Some(&leader), cfg, start),
            consume(HyperTap::OpenLeader(vec!["caps".into()]))
        );

        assert_eq!(
            gate.decide_at(true, true, false, Some(&leader), cfg, start),
            consume(HyperTap::None)
        );
        assert_eq!(gate.decide_at(false, true, false, None, cfg, start), chord);
        assert_eq!(gate.decide_at(false, false, false, None, cfg, start), chord);
        assert_eq!(
            gate.decide_at(true, false, false, Some(&leader), cfg, start),
            consume(HyperTap::None)
        );

        gate.decide_at(true, true, false, Some(&leader), cfg, start);
        assert_eq!(gate.decide_at(false, true, false, None, cfg, start), chord);
        assert_eq!(
            gate.decide_at(true, false, false, Some(&leader), cfg, start),
            consume(HyperTap::None)
        );
        assert_eq!(
            gate.decide_at(false, false, false, None, cfg, start),
            HyperResponse::Pass
        );

        gate.decide_at(true, true, false, Some(&leader), cfg, start);
        assert_eq!(
            gate.decide_at(
                true,
                false,
                false,
                Some(&leader),
                cfg,
                start + QUICK_PRESS_MAX + Duration::from_millis(1)
            ),
            consume(HyperTap::None)
        );

        gate.decide_at(true, true, false, None, cfg, start);
        assert_eq!(
            gate.decide_at(true, false, false, None, cfg, start),
            consume(HyperTap::None)
        );
    }

    #[test]
    fn quick_press_options_include_shift_and_secure_input_are_respected() {
        let mut gate = HyperGate::default();
        let start = Instant::now();
        let esc_cfg = HyperRuntime {
            quick_press: super::super::hyper::QuickPress::Escape,
            include_shift: false,
            secure_input: true,
            ..default_hyper()
        };
        gate.decide_at(true, true, false, None, esc_cfg, start);
        assert_eq!(
            gate.decide_at(
                true,
                false,
                false,
                None,
                esc_cfg,
                start + Duration::from_millis(120)
            ),
            HyperResponse::Consume {
                tap: HyperTap::SendEscape
            }
        );
        gate.decide_at(true, true, false, None, esc_cfg, start);
        assert_eq!(
            gate.decide_at(
                true,
                false,
                false,
                None,
                esc_cfg,
                start + Duration::from_millis(450)
            ),
            HyperResponse::Consume {
                tap: HyperTap::None
            }
        );
        gate.decide_at(true, true, false, None, esc_cfg, start);
        assert_eq!(
            gate.decide_at(false, true, false, None, esc_cfg, start),
            HyperResponse::Chord {
                include_shift: false,
                strip_right_control: true
            }
        );
        assert_eq!(
            gate.decide_at(true, false, false, None, esc_cfg, start),
            HyperResponse::Consume {
                tap: HyperTap::None
            }
        );
        let caps_cfg = HyperRuntime {
            quick_press: super::super::hyper::QuickPress::CapsLock,
            ..default_hyper()
        };
        gate.decide_at(true, true, false, None, caps_cfg, start);
        assert_eq!(
            gate.decide_at(
                true,
                false,
                false,
                None,
                caps_cfg,
                start + Duration::from_millis(100)
            ),
            HyperResponse::Consume {
                tap: HyperTap::ToggleCapsLock
            }
        );
        gate.decide_at(true, true, false, None, caps_cfg, start);
        gate.reconcile_held(false);
        assert_eq!(
            gate.decide_at(false, true, false, None, caps_cfg, start),
            HyperResponse::Pass
        );
    }

    #[test]
    fn a_letter_still_down_when_hyper_is_tapped_does_not_count_as_a_chord() {
        let start = Instant::now();
        let config = HyperRuntime {
            quick_press: super::super::hyper::QuickPress::Escape,
            ..default_hyper()
        };
        let mut gate = HyperGate::default();
        let mut decide =
            |hyper_key, down, repeat| gate.decide_at(hyper_key, down, repeat, None, config, start);
        assert_eq!(decide(false, true, false), HyperResponse::Pass);
        decide(true, true, false);
        assert_eq!(decide(false, true, true), HyperResponse::Pass);
        assert_eq!(decide(false, false, false), HyperResponse::Pass);
        assert_eq!(
            decide(true, false, false),
            HyperResponse::Consume {
                tap: HyperTap::SendEscape
            }
        );
    }

    #[test]
    fn only_a_held_hyper_key_is_checked_against_the_keyboard() {
        let start = Instant::now();
        let mut gate = HyperGate::default();
        gate.decide_at(true, true, false, None, default_hyper(), start);
        assert!(gate.held);
        gate.sync_cancel(1);
        assert!(!gate.held && gate.stale);
        for still_down in [false, true] {
            gate.reconcile_held(still_down);
            assert!(!gate.held && gate.stale);
        }
        gate.decide_at(true, true, false, None, default_hyper(), start);
        gate.reconcile_held(true);
        assert!(gate.held);
        gate.reconcile_held(false);
        assert!(!gate.held && !gate.stale);
    }

    #[test]
    fn cancelling_a_hyper_hold_drops_modifiers_and_opens_nothing() {
        let mut gate = HyperGate::default();
        let leader = caps("caps");
        let cfg = default_hyper();
        let start = Instant::now();
        gate.decide_at(true, true, false, Some(&leader), cfg, start);
        gate.sync_cancel(1);
        assert_eq!(
            gate.decide_at(false, true, false, None, cfg, start),
            HyperResponse::Pass
        );
        assert_eq!(
            gate.decide_at(true, false, false, Some(&leader), cfg, start),
            HyperResponse::Consume {
                tap: HyperTap::None
            }
        );
        let mut fresh = HyperGate::default();
        assert_eq!(
            fresh.decide_at(true, false, false, Some(&leader), cfg, start),
            HyperResponse::Consume {
                tap: HyperTap::None
            }
        );
    }

    #[test]
    fn hyper_only_runs_while_the_remap_is_on() {
        let input = NativeInput::default();
        let activated = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
        let driver = Driver {
            input: input.clone(),
            activate: {
                let activated = activated.clone();
                Arc::new(move |path, _, _| lock(&activated).push(path))
            },
            choose: Arc::new(|_, _, _| {}),
            notify: Arc::new(|| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_input: Arc::new(|_, _| {}),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            menu_close: Arc::new(|_| {}),
            #[cfg(target_os = "macos")]
            secure_input: Arc::new(|_| {}),
        };
        input.configure(&[caps("caps")]);
        let mut gate = HyperGate::default();
        assert_eq!(
            driver.hyper_event(&mut gate, true, true, false, None).0,
            HyperResponse::Pass
        );
        driver.hyper_event(&mut gate, true, false, false, None);

        input.set_hyper(Some(default_hyper()));
        driver.hyper_event(&mut gate, true, true, false, None);
        let (response, generation) = driver.hyper_event(&mut gate, true, false, false, None);
        let HyperResponse::Consume {
            tap: HyperTap::OpenLeader(path),
        } = response
        else {
            panic!("the Hyper key should open its Caps Lock leader");
        };
        driver.open(Some(path), generation);
        assert_eq!(*lock(&activated), vec![vec!["caps".to_string()]]);

        input.menu(true);
        driver.hyper_event(&mut gate, true, true, false, None);
        assert_eq!(
            driver.hyper_event(&mut gate, true, false, false, None).0,
            HyperResponse::Consume {
                tap: HyperTap::None
            }
        );
        input.menu(false);

        driver.hyper_event(&mut gate, true, true, false, None);
        input.set_hyper(None);
        assert_eq!(
            driver.hyper_event(&mut gate, false, true, false, None).0,
            HyperResponse::Pass
        );
    }
}
